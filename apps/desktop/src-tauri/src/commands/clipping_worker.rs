//! Offline clipping worker: audio extraction, local Whisper transcription,
//! pipeline analysis, rendering and durable persistence. Runs on a dedicated
//! thread; no HTTP server, no Python and no network at inference.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use octavius_captions::{
    run_pipeline, CaptionOptions, EngineBundle, Intensity, Language, PipelineConfig, Profile,
    ScoringMode,
};
use octavius_clipping::{
    finalize, render_all, run as run_pipeline_stages, ClippingError, Phase, PipelineInput,
    TimedSentence, TimedWord,
};
use tauri::{AppHandle, Emitter, Manager};

use super::clipping::{set_store, update_job};
use super::clipping_dto::ClippingProgress;
use crate::AppState;

pub(crate) const PROGRESS_EVENT: &str = "octavius://clipping-progress";

#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
    app: &AppHandle,
    state: &AppState,
    job_id: &str,
    clip_id: &str,
    source: &Path,
    source_name: &str,
    duration_ms: f64,
    ffmpeg: &Path,
    root: &Path,
    language: &str,
    cancel: &AtomicBool,
) -> std::result::Result<usize, ClippingError> {
    let lang = Language::parse(language).unwrap_or(Language::En);
    let profile = Profile::Lite;
    let tmp = std::env::temp_dir().join(format!("octavius-clipping-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp).map_err(|e| ClippingError::MediaIo(e.to_string()))?;
    let wav = tmp.join("audio.wav");

    let result = (|| -> std::result::Result<usize, ClippingError> {
        let status = {
            use std::os::windows::process::CommandExt;
            let mut cmd = std::process::Command::new(ffmpeg);
            cmd.creation_flags(0x0800_0000);
            cmd.arg("-hide_banner").arg("-loglevel").arg("error").arg("-y")
                .arg("-i").arg(source).arg("-vn")
                .arg("-c:a").arg("pcm_s16le").arg("-ar").arg("16000").arg("-ac").arg("1")
                .arg(&wav)
                .status()
                .map_err(|e| ClippingError::MediaIo(format!("ffmpeg spawn failed: {e}")))?
        };
        if !status.success() {
            return Err(ClippingError::MediaIo("audio conversion failed".to_string()));
        }

        let engines = EngineBundle::installed(profile, &root.join("models"), lang)
            .map_err(|e| ClippingError::ModelMissing(e.to_string()))?;
        let mut cfg = PipelineConfig::default();
        cfg.values.sentence_max_words = 8;
        cfg.values.sentence_max_words_strict = 8;
        let options = CaptionOptions {
            target_lang: lang,
            intensity: Intensity::Medium,
            profile,
            source_lang_override: None,
            data_dir: Some(root.join("models")),
            scoring_mode: ScoringMode::KeywordOnly,
        };
        let job = job_id.to_string();
        let worker_app = app.clone();
        let captions = run_pipeline(&wav, &options, &engines, &cfg, |event| {
            let _ = worker_app.emit(PROGRESS_EVENT, ClippingProgress {
                job_id: job.clone(),
                phase: Phase::Transcribing.as_str().to_string(),
                stage: event.stage,
                percent: (20 + event.percent.clamp(0, 100) / 5) as u32,
                completed: 0,
                total: 0,
            });
        }, || cancel.load(Ordering::SeqCst))
        .map_err(|e| {
            if cancel.load(Ordering::SeqCst) {
                ClippingError::Cancelled
            } else {
                ClippingError::MediaIo(e.to_string())
            }
        })?;
        if cancel.load(Ordering::SeqCst) {
            return Err(ClippingError::Cancelled);
        }

        let sentences: Vec<TimedSentence> = captions
            .segments
            .into_iter()
            .map(|segment| TimedSentence {
                text: segment.text,
                start_s: segment.start,
                end_s: segment.end,
                words: segment.words.into_iter().map(|word| TimedWord {
                    word: word.word,
                    start_s: word.start,
                    end_s: word.end,
                    score: word.score,
                }).collect(),
            })
            .collect();
        let input = PipelineInput {
            clip_id: clip_id.to_string(),
            asset_fingerprint: octavius_media::media_hash::sha256_of_file(source)
                .map_err(|e| ClippingError::MediaIo(format!("{e:#}")))?,
            source_name: source_name.to_string(),
            sentences,
            audio_duration_s: (duration_ms / 1000.0).max(0.0),
        };

        let job = job_id.to_string();
        let worker_app = app.clone();
        let state_for_progress = app.state::<AppState>();
        let outcome = run_pipeline_stages(input, &job, |event| {
            let mut queue = state_for_progress.clipping.lock();
            update_job(&mut queue, &job, &event);
            drop(queue);
            let _ = worker_app.emit(PROGRESS_EVENT, ClippingProgress {
                job_id: job.clone(),
                phase: event.phase.as_str().to_string(),
                stage: event.stage,
                percent: event.percent,
                completed: event.completed,
                total: event.total,
            });
        }, &|| cancel.load(Ordering::SeqCst))?;

        // Stage into a job-private directory and publish with job-unique file
        // names. A cancel/failure can never partially overwrite media that a
        // previously imported set still references.
        let final_dir = root.join("sets").join(clip_id);
        let job_tag: String = job_id
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' })
            .collect();
        let staged_dir = final_dir.join(format!(".staging-{job_tag}"));
        let job = job_id.to_string();
        let worker_app = app.clone();
        let publish = (|| -> std::result::Result<Vec<String>, ClippingError> {
            let outputs = render_all(
                ffmpeg,
                source,
                &staged_dir,
                &outcome.clip_set.candidates,
                &format!("{job_tag}_"),
                &|| cancel.load(Ordering::SeqCst),
                |done, total| {
                    let _ = worker_app.emit(PROGRESS_EVENT, ClippingProgress {
                        job_id: job.clone(),
                        phase: Phase::Rendering.as_str().to_string(),
                        stage: format!("Rendering clip {done}/{total}"),
                        percent: 90 + ((done as f64 / total.max(1) as f64) * 9.0) as u32,
                        completed: done as u32,
                        total: total as u32,
                    });
                },
            )?;
            std::fs::create_dir_all(&final_dir)
                .map_err(|e| ClippingError::Persistence(e.to_string()))?;
            let mut names = Vec::with_capacity(outputs.len());
            for output in outputs {
                let name = output
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or_else(|| ClippingError::MediaIo("invalid rendered file name".to_string()))?
                    .to_string();
                let target = final_dir.join(&name);
                if target.exists() {
                    return Err(ClippingError::Persistence(format!(
                        "rendered file already exists: {name}"
                    )));
                }
                std::fs::rename(&output, &target)
                    .map_err(|e| ClippingError::Persistence(e.to_string()))?;
                names.push(name);
            }
            Ok(names)
        })();
        let _ = std::fs::remove_dir_all(&staged_dir);
        let output_names = publish?;
        let set = finalize(outcome, output_names)?;
        let store = set_store(app);
        store.save(&set)?;
        let _ = state;
        Ok(set.candidates.len())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}
