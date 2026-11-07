//! External proof (audio-effect migration, Milestone 1): the native
//! [`AudioSession`] never rebuilds the whole-project audio mix.
//!
//! WHY THIS IS A SEPARATE TEST BINARY
//! ----------------------------------
//! A counter the session itself increments cannot certify that the session did
//! NOT do something — that is tautological. So the proof is taken from OUTSIDE
//! the session: [`ner_protocol::perf`]'s `resources().audio_mixes`, a
//! process-global counter that is incremented in exactly one place,
//! `ner_audio::AudioMixer::render_audio` (the whole-timeline renderer), which
//! the session provably never calls after `create`.
//!
//! `perf` counters are per-PROCESS and global, and other lib tests legitimately
//! call `render_audio` (`octavius_playback::audio_chain::render_project_audio`,
//! `audio_sink::CpalSink::load`). A before/after comparison inside the shared
//! lib test binary would therefore race. This file is its own integration test
//! binary, so in this process only this test runs and the comparison is exact.

use octavius_core::model::{AppliedEffect, Project};
use octavius_playback::audio_chain::{
    project_with_audio_clip, synthesize_sine, temp_assets, write_wav,
};
use octavius_playback::audio_export::project_to_audio_snapshot;
use octavius_playback::audio_session::{AudioSession, SESSION_CHANNELS, SESSION_RATE};
use serde_json::json;
use std::path::PathBuf;

/// The whole-project audio-mix counter. Incremented ONLY by
/// `ner_audio::AudioMixer::render_audio`.
fn audio_mixes() -> u64 {
    ner_protocol::perf::perf().resources().audio_mixes
}

/// A 500 ms stereo sine on `a1`/`c1` with a single `amplify-gain` effect.
fn one_clip_project(prefix: &str) -> (PathBuf, Project) {
    let dir = temp_assets(prefix);
    let samples = synthesize_sine(500.0, 48_000, 440.0, 660.0, 0.5);
    write_wav(&dir.join("beep.wav"), &samples, 48_000, 2).unwrap();
    let mut project = project_with_audio_clip(
        &dir,
        "beep.wav",
        500.0,
        json!({ "src": "beep.wav", "volume": 100.0 }),
    );
    let clip = project.clips.get_mut("c1").unwrap();
    clip.applied_effects = vec![AppliedEffect {
        id: "ef1".into(),
        kind: "amplify-gain".into(),
        params: json!({ "gainDb": 0.0, "channelLink": true }),
        enabled: true,
    }];
    clip.effect_ids = vec!["ef1".into()];
    (dir, project)
}

#[test]
fn session_never_increments_the_external_whole_project_mix_counter() {
    // --- Sanity: the observed counter IS the whole-project renderer count. ---
    let (dir, project) = one_clip_project("session-counter-sanity");
    let snapshot = project_to_audio_snapshot(&project);
    let before = audio_mixes();
    let _ = ner_audio::AudioMixer::new(SESSION_RATE, SESSION_CHANNELS)
        .render_audio(&snapshot, &dir)
        .expect("sanity render_audio must succeed");
    assert_eq!(
        before + 1,
        audio_mixes(),
        "render_audio (whole-project) must increment audio_mixes — otherwise the proof below is meaningless"
    );

    // --- The proof: create + seek + live param change never touch it. ---
    let (dir, project) = one_clip_project("session-counter-proof");
    let baseline = audio_mixes();

    let mut session = AudioSession::create(&project, &dir).expect("session create");
    assert_eq!(
        1,
        session.clip_count(),
        "fixture must yield one audible clip"
    );
    assert!(session.is_active(), "fixture session must be active");
    assert_eq!(
        baseline,
        audio_mixes(),
        "`AudioSession::create` must decode+rack per clip, NOT call render_audio"
    );

    // Seek is a cursor move only.
    session.seek_ms(250.0);
    assert_eq!(
        baseline,
        audio_mixes(),
        "`seek_ms` must reposition the cursor, not rebuild the mix"
    );

    // A live parameter change re-renders exactly the touched clip.
    session
        .set_effect_param("c1", "ef1", "gainDb", 6.0)
        .expect("live param change");
    assert_eq!(
        baseline,
        audio_mixes(),
        "`set_effect_param` must re-render ONE clip, never the whole project"
    );

    // A live AUTOMATION (keyframe) change must stay per-clip too. Tracks use the
    // canonical editor object shape that real projects carry.
    let tracks: std::collections::HashMap<String, serde_json::Value> = [(
        "effect.ef1.gainDb".to_string(),
        json!({
            "property": "effect.ef1.gainDb",
            "keyframes": [
                {"id": "k0", "time": 0.0, "value": 0.0, "interpolation": "linear"},
                {"id": "k1", "time": 500.0, "value": 6.0, "interpolation": "linear"}
            ],
            "defaultValue": 0.0
        }),
    )]
    .into_iter()
    .collect();
    session
        .set_clip_keyframes("c1", &tracks)
        .expect("live automation change");
    assert_eq!(
        baseline,
        audio_mixes(),
        "`set_clip_keyframes` must re-render ONE clip, never the whole project"
    );
}
