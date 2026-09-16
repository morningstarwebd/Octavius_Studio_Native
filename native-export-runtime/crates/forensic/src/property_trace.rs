//! Always-on compact property trace for the Text/Caption export pipeline.
//!
//! Sub-recorder of the forensic crate, per the native text/caption export plan
//! (§10). Unlike the opt-in capture machinery (deep rows, glyph metrics, RGBA),
//! this trace records ONLY compact per-stage *statuses* for every Text/Caption
//! property, so the steady-state cost is a small mutex-protected map per job.
//!
//! Pipeline stages are fixed and ordered:
//! `Snapshot < Evaluator < RenderGraph < Renderer < Raster < Composite`.
//!
//! `first_divergence` = the first property where an earlier stage resolved
//! (`Resolved`/`Defaulted`/`Inherited`/`PresetResolved`/`Animated`/`Executed`)
//! and a later stage reports `Missing`/`Unsupported`/`Skipped`. That identifies
//! the exact canonical property + stage at which the Preview value stopped
//! flowing through native GPU export.
//!
//! Everything here is intentionally generic — the recorder knows nothing about
//! text/captions, canonical schemas, or renderer internals. Callers derive
//! property keys from the feature-registry (`canonicalWord.*`, `layout.*`).

use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

/// Resolution / execution status at one pipeline stage.
///
/// `Ord` is semantic: "worse" statuses sort higher, so an upsert of the same
/// stage keeps the strongest evidence (`Missing`/`Unsupported`/`Skipped` win
/// over resolved/executed statuses across frames).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TraceStatus {
    /// Value resolved from an explicit snapshot/editor field.
    Resolved,
    /// Value fell back to the Preview default (resolved default, not a hardcode).
    Defaulted,
    /// Value inherited from a parent / per-word override map.
    Inherited,
    /// Value came from a preset/template application.
    PresetResolved,
    /// Value is animated at evaluation time.
    Animated,
    /// Primitive executed at raster/composite time.
    Executed,
    /// Primitive executed but with a known low-fidelity approximation: it
    /// *renders* (so it is not `Missing`), but it visually diverges from the
    /// Preview. This is the explicit "renders but wrong" classification the
    /// coverage audit uses to distinguish fidelity debt from missing support.
    /// It is deliberately NOT a failure (see `is_failed`).
    Degraded,
    /// Primitive intentionally not run for this property/word.
    Skipped,
    /// Present in `details` but not registered in the feature registry.
    Unsupported,
    /// Not resolvable anywhere in the pipeline.
    Missing,
}

impl TraceStatus {
    /// Uppercase display name used in the artifact (`"RESOLVED"`, ...).
    pub fn display(&self) -> &'static str {
        match self {
            TraceStatus::Resolved => "RESOLVED",
            TraceStatus::Defaulted => "DEFAULTED",
            TraceStatus::Inherited => "INHERITED",
            TraceStatus::PresetResolved => "PRESET_RESOLVED",
            TraceStatus::Animated => "ANIMATED",
            TraceStatus::Executed => "EXECUTED",
            TraceStatus::Degraded => "DEGRADED",
            TraceStatus::Skipped => "SKIPPED",
            TraceStatus::Unsupported => "UNSUPPORTED",
            TraceStatus::Missing => "MISSING",
        }
    }

    /// `Missing`/`Unsupported`/`Skipped` are the divergence triggers.
    pub fn is_failed(&self) -> bool {
        matches!(
            self,
            TraceStatus::Missing | TraceStatus::Unsupported | TraceStatus::Skipped
        )
    }
}

/// Fixed pipeline stage ordering: `Snapshot < Evaluator < RenderGraph <
/// Renderer < Raster < Composite`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TraceStage {
    Snapshot,
    Evaluator,
    RenderGraph,
    Renderer,
    Raster,
    Composite,
}

impl TraceStage {
    pub fn display(&self) -> &'static str {
        match self {
            TraceStage::Snapshot => "Snapshot",
            TraceStage::Evaluator => "Evaluator",
            TraceStage::RenderGraph => "RenderGraph",
            TraceStage::Renderer => "Renderer",
            TraceStage::Raster => "Raster",
            TraceStage::Composite => "Composite",
        }
    }
}

/// Per-clip trace state (bounded: statuses + the last detail per property).
#[derive(Debug, Default)]
struct ClipTrace {
    /// canonical property path → (stage, status) with one entry per stage.
    properties: BTreeMap<String, Vec<(TraceStage, TraceStatus)>>,
    /// last-recorded detail string per property (bounded by property count).
    details: BTreeMap<String, String>,
    /// Which editor keys feed this canonical path (derived from the registry).
    sources: BTreeMap<String, String>,
    /// clip kind: "text" | "caption".
    kind: String,
}

#[derive(Debug, Default)]
struct TraceStore {
    job_id: String,
    clips: BTreeMap<String, ClipTrace>,
}

static STORE: OnceLock<Mutex<Option<TraceStore>>> = OnceLock::new();

fn store() -> &'static Mutex<Option<TraceStore>> {
    STORE.get_or_init(|| Mutex::new(None))
}

/// Start a fresh per-job trace. Resets any previously recorded job.
/// Everything is a no-op (cheap atomic read) until this is called.
pub fn begin_job(job_id: &str) {
    let mut guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    *guard = Some(TraceStore {
        job_id: job_id.to_string(),
        clips: BTreeMap::new(),
    });
}

/// True once a job trace is active (runtime jobs only; unit paths no-op).
pub fn is_active() -> bool {
    let guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    guard.is_some()
}

/// Record one (stage, status) observation for a canonical property path of a
/// clip. Repeated observations of the same stage keep the *worst* status (the
/// strongest evidence across frames). Before `begin_job` this is a no-op.
pub fn record(stage: TraceStage, clip_id: &str, property: &str, status: TraceStatus, detail: &str) {
    let mut guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let Some(store) = guard.as_mut() else {
        return;
    };
    let clip = store.clips.entry(clip_id.to_string()).or_default();
    let entries = clip.properties.entry(property.to_string()).or_default();
    if let Some((_, existing)) = entries.iter_mut().find(|(s, _)| *s == stage) {
        // Worst wins: e.g. a later frame showing Skipped must not be masked by
        // an earlier Executed frame.
        if status > *existing {
            *existing = status;
        }
    } else {
        entries.push((stage, status));
        entries.sort_by_key(|(s, _)| *s);
    }
    clip.details
        .insert(property.to_string(), detail.to_string());
}

/// Record a `Renderer`-stage `Degraded` status: the primitive executed but with
/// a known low-fidelity approximation (the export renders *something*, but it
/// diverges from the Preview). Used by the coverage audit's fidelity table so
/// `DEGRADED` is reported distinctly from `MISSING`.
pub fn mark_degraded(clip_id: &str, property: &str, reason: &str) {
    record(
        TraceStage::Renderer,
        clip_id,
        property,
        TraceStatus::Degraded,
        reason,
    );
}

/// Read the recorded status for one (property, stage). Used by the audit to
/// decide whether a known low-fidelity target actually executed before marking
/// it `Degraded` (a feature that never rendered cannot be "degraded").
pub fn status_at(clip_id: &str, property: &str, stage: TraceStage) -> Option<TraceStatus> {
    let guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let store = guard.as_ref()?;
    let clip = store.clips.get(clip_id)?;
    clip.properties
        .get(property)?
        .iter()
        .find(|(s, _)| *s == stage)
        .map(|(_, st)| *st)
}

/// Record the set of editor keys that source a canonical path.
pub fn set_source(clip_id: &str, property: &str, source_keys: &[&str]) {
    let mut guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let Some(store) = guard.as_mut() else {
        return;
    };
    let clip = store.clips.entry(clip_id.to_string()).or_default();
    if !source_keys.is_empty() {
        clip.sources
            .insert(property.to_string(), source_keys.join(", "));
    }
}

/// Record the clip kind ("text" | "caption") for the artifact.
pub fn set_clip_kind(clip_id: &str, kind: &str) {
    let mut guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let Some(store) = guard.as_mut() else {
        return;
    };
    let clip = store.clips.entry(clip_id.to_string()).or_default();
    if clip.kind.is_empty() {
        clip.kind = kind.to_string();
    }
}

/// Canonical property paths recorded so far for a clip (ordered by key).
pub fn recorded_properties(clip_id: &str) -> Vec<String> {
    let guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let Some(store) = guard.as_ref() else {
        return Vec::new();
    };
    store
        .clips
        .get(clip_id)
        .map(|c| c.properties.keys().cloned().collect())
        .unwrap_or_default()
}

/// Divergence of ONE property: the earliest stage where the property turned
/// failed after an earlier stage resolved it (or `None`).
fn property_divergence(entries: &[(TraceStage, TraceStatus)]) -> Option<TraceStage> {
    let mut saw_ok = false;
    for (stage, status) in entries {
        if saw_ok && status.is_failed() {
            return Some(*stage);
        }
        if !status.is_failed() {
            saw_ok = true;
        }
    }
    None
}

/// `first_divergence` for a clip: the canonical property whose divergence
/// happens at the earliest stage (ties broken by property name) — or `None`
/// when every traced property flowed through every stage.
pub fn first_divergence(clip_id: &str) -> Option<(String, TraceStage)> {
    let guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let Some(store) = guard.as_ref() else {
        return None;
    };
    let clip = store.clips.get(clip_id)?;
    let mut best: Option<(TraceStage, &str)> = None;
    for (property, entries) in &clip.properties {
        if let Some(stage) = property_divergence(entries) {
            match best {
                None => best = Some((stage, property.as_str())),
                Some((best_stage, best_prop)) => {
                    if stage < best_stage || (stage == best_stage && property.as_str() < best_prop)
                    {
                        best = Some((stage, property.as_str()));
                    }
                }
            }
        }
    }
    best.map(|(stage, prop)| (prop.to_string(), stage))
}
/// Whether the *given* property diverged for the clip (used for per-property
/// `firstDivergence` in the artifact).
pub fn property_first_divergence(clip_id: &str, property: &str) -> Option<TraceStage> {
    let guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let Some(store) = guard.as_ref() else {
        return None;
    };
    let clip = store.clips.get(clip_id)?;
    clip.properties
        .get(property)
        .and_then(|entries| property_divergence(entries))
}

/// Drain the per-job artifact payload and reset the recorder.
///
/// Shape (documented in the export plan §10):
/// ```json
/// {
///   "schemaVersion": 1, "jobId": "...",
///   "clips": [{ "clipId": "...", "type": "caption",
///     "properties": [{ "property": "canonicalWord.border",
///       "source": "boxBorderWidth, boxBorderColor",
///       "stages": { "Snapshot":"RESOLVED", ... }, "firstDivergence": null }],
///     "firstDivergence": null }]
/// }
/// ```
pub fn drain_json() -> serde_json::Value {
    let mut guard = match store().lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let Some(store) = guard.take() else {
        return serde_json::Value::Null;
    };

    let mut clips_out = Vec::new();
    let mut top_fidelity = Vec::new();
    for (clip_id, clip) in &store.clips {
        let mut properties_out = Vec::new();
        let mut clip_fidelity = Vec::new();
        for (property, entries) in &clip.properties {
            let mut stages = serde_json::Map::new();
            for (stage, status) in entries {
                stages.insert(
                    stage.display().to_string(),
                    serde_json::Value::String(status.display().to_string()),
                );
            }
            if entries.iter().any(|(_, s)| *s == TraceStatus::Degraded) {
                if let Some(detail) = clip.details.get(property) {
                    clip_fidelity.push(serde_json::json!({
                        "property": property,
                        "reason": detail,
                    }));
                }
            }
            let per_prop_div = property_divergence(entries);
            properties_out.push(serde_json::json!({
                "property": property,
                "source": clip.sources.get(property).cloned().unwrap_or_default(),
                "stages": serde_json::Value::Object(stages),
                "firstDivergence": per_prop_div.map(|s| s.display()).unwrap_or("none"),
            }));
        }
        top_fidelity.extend(clip_fidelity.iter().cloned());
        let clip_div = {
            let mut best: Option<TraceStage> = None;
            let mut best_prop: Option<&str> = None;
            for (p, entries) in &clip.properties {
                if let Some(s) = property_divergence(entries) {
                    match best {
                        None => {
                            best = Some(s);
                            best_prop = Some(p.as_str());
                        }
                        Some(bs) => {
                            if s < bs || (s == bs && best_prop.map_or(true, |bp| p.as_str() < bp)) {
                                best = Some(s);
                                best_prop = Some(p.as_str());
                            }
                        }
                    }
                }
            }
            best.zip(best_prop).map(|(s, p)| {
                serde_json::json!({
                    "property": p,
                    "stage": s.display(),
                })
            })
        };
        clips_out.push(serde_json::json!({
            "clipId": clip_id,
            "type": if clip.kind.is_empty() { "text".to_string() } else { clip.kind.clone() },
            "properties": properties_out,
            "fidelityIssues": clip_fidelity,
            "firstDivergence": clip_div,
        }));
    }

    serde_json::json!({
        "schemaVersion": 1,
        "jobId": store.job_id,
        "clips": clips_out,
        "fidelityIssues": top_fidelity,
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Tests share the process-global store; serialize them so one test's
    /// `begin_job`/`drain_json` cannot stomp another's assertions.
    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn reset() {
        let mut guard = store().lock().unwrap();
        *guard = None;
    }

    #[test]
    fn stage_ordering_is_fixed() {
        let _g = TEST_LOCK.lock().unwrap();
        assert!(TraceStage::Snapshot < TraceStage::Evaluator);
        assert!(TraceStage::Evaluator < TraceStage::RenderGraph);
        assert!(TraceStage::RenderGraph < TraceStage::Renderer);
        assert!(TraceStage::Renderer < TraceStage::Raster);
        assert!(TraceStage::Raster < TraceStage::Composite);
    }

    #[test]
    fn failed_statuses_dominate_on_upsert() {
        let _g = TEST_LOCK.lock().unwrap();
        reset();
        begin_job("j1");
        record(
            TraceStage::Renderer,
            "c1",
            "canonicalWord.border",
            TraceStatus::Executed,
            "drawn",
        );
        record(
            TraceStage::Renderer,
            "c1",
            "canonicalWord.border",
            TraceStatus::Skipped,
            "no border",
        );
        let guard = store().lock().unwrap();
        let entries = guard.as_ref().unwrap().clips["c1"]
            .properties
            .get("canonicalWord.border")
            .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1, TraceStatus::Skipped);
    }

    #[test]
    fn first_divergence_finds_earliest_failed_stage() {
        let _g = TEST_LOCK.lock().unwrap();
        reset();
        begin_job("j1");
        // Property A diverges at Raster.
        record(
            TraceStage::Snapshot,
            "c1",
            "canonicalWord.blur",
            TraceStatus::Resolved,
            "5",
        );
        record(
            TraceStage::Evaluator,
            "c1",
            "canonicalWord.blur",
            TraceStatus::Resolved,
            "5",
        );
        record(
            TraceStage::RenderGraph,
            "c1",
            "canonicalWord.blur",
            TraceStatus::Resolved,
            "5",
        );
        record(
            TraceStage::Raster,
            "c1",
            "canonicalWord.blur",
            TraceStatus::Skipped,
            "blur not executed",
        );
        // Property B diverges earlier at RenderGraph.
        record(
            TraceStage::Snapshot,
            "c1",
            "canonicalWord.glow",
            TraceStatus::Resolved,
            "yes",
        );
        record(
            TraceStage::Evaluator,
            "c1",
            "canonicalWord.glow",
            TraceStatus::Resolved,
            "yes",
        );
        record(
            TraceStage::RenderGraph,
            "c1",
            "canonicalWord.glow",
            TraceStatus::Missing,
            "disappeared",
        );

        let (prop, stage) = first_divergence("c1").expect("a divergence exists");
        assert_eq!(prop, "canonicalWord.glow");
        assert_eq!(stage, TraceStage::RenderGraph);
    }

    #[test]
    fn healthy_pipeline_has_no_divergence() {
        let _g = TEST_LOCK.lock().unwrap();
        reset();
        begin_job("j1");
        for stage in [
            TraceStage::Snapshot,
            TraceStage::Evaluator,
            TraceStage::RenderGraph,
            TraceStage::Renderer,
            TraceStage::Raster,
            TraceStage::Composite,
        ] {
            record(
                stage,
                "c1",
                "canonicalWord.padding",
                TraceStatus::Executed,
                "ok",
            );
        }
        assert!(first_divergence("c1").is_none());
    }

    #[test]
    fn drain_json_shape_is_documented() {
        let _g = TEST_LOCK.lock().unwrap();
        reset();
        begin_job("job-42");
        set_clip_kind("clip-7", "caption");
        set_source(
            "clip-7",
            "canonicalWord.border",
            &["boxBorderWidth", "boxBorderColor"],
        );
        record(
            TraceStage::Snapshot,
            "clip-7",
            "canonicalWord.border",
            TraceStatus::Resolved,
            "2px",
        );
        record(
            TraceStage::Evaluator,
            "clip-7",
            "canonicalWord.border",
            TraceStatus::Resolved,
            "2px",
        );
        record(
            TraceStage::RenderGraph,
            "clip-7",
            "canonicalWord.border",
            TraceStatus::Resolved,
            "2px",
        );
        record(
            TraceStage::Renderer,
            "clip-7",
            "canonicalWord.border",
            TraceStatus::Executed,
            "drawn",
        );
        record(
            TraceStage::Raster,
            "clip-7",
            "canonicalWord.border",
            TraceStatus::Executed,
            "rasterized",
        );
        record(
            TraceStage::Composite,
            "clip-7",
            "canonicalWord.border",
            TraceStatus::Executed,
            "composited",
        );

        let json = drain_json();
        assert_eq!(json["jobId"], "job-42");
        assert_eq!(json["schemaVersion"], 1);
        let clips = json["clips"].as_array().unwrap();
        assert_eq!(clips.len(), 1);
        let clip = &clips[0];
        assert_eq!(clip["clipId"], "clip-7");
        assert_eq!(clip["type"], "caption");
        let props = clip["properties"].as_array().unwrap();
        assert_eq!(props.len(), 1);
        let prop = &props[0];
        assert_eq!(prop["property"], "canonicalWord.border");
        assert_eq!(prop["source"], "boxBorderWidth, boxBorderColor");
        assert_eq!(prop["stages"]["Snapshot"], "RESOLVED");
        assert_eq!(prop["stages"]["Renderer"], "EXECUTED");
        assert_eq!(prop["firstDivergence"], "none");
        assert!(clip["firstDivergence"].is_null());

        // Drained: subsequent access returns Null and records no-op.
        assert!(drain_json().is_null());
        record(
            TraceStage::Snapshot,
            "clip-7",
            "canonicalWord.border",
            TraceStatus::Resolved,
            "x",
        );
        assert!(first_divergence("clip-7").is_none());
    }
}
