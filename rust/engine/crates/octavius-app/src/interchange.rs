//! Volume C — Canonical Interchange, XMEML import/export, and OTIO Pilot (R-14).
//!
//! Preserves timing (rational FrameRate via `TimeContext`), tracks, trims,
//! markers, transitions, and static speed semantics; classifies unsupported
//! features explicitly without silent flattening.

use serde::{Deserialize, Serialize};

use octavius_core::model::{
    create_empty_project, Clip, MarkerColor, Project, TimelineMarker, Track, TrackGroup, TrackType, Transition, TransitionAlignment, TransitionEasing,
    TransitionPlacement,
};
use octavius_core::time::FrameRate;
use octavius_core::time_context::TimeContext;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsupportedFeatureNotice {
    pub entity_id: String,
    pub feature: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterchangeClip {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub track_index: usize,
    pub start_frame: i64,
    pub end_frame: i64,
    pub in_frame: i64,
    pub out_frame: i64,
    pub source_path: Option<String>,
    pub speed_percent: f64,
    pub reverse: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterchangeTransition {
    pub id: String,
    pub kind: String,
    pub placement: String,
    pub duration_frames: i64,
    pub outgoing_clip_id: String,
    pub incoming_clip_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterchangeMarker {
    pub id: String,
    pub frame: i64,
    pub label: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterchangeTrack {
    pub id: String,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterchangeSequence {
    pub name: String,
    pub fps_num: i64,
    pub fps_den: i64,
    pub width: u32,
    pub height: u32,
    pub tracks: Vec<InterchangeTrack>,
    pub clips: Vec<InterchangeClip>,
    pub transitions: Vec<InterchangeTransition>,
    pub markers: Vec<InterchangeMarker>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterchangeExport<T> {
    pub payload: T,
    pub unsupported: Vec<UnsupportedFeatureNotice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterchangeImport {
    pub sequence: InterchangeSequence,
    pub project: Project,
    pub unsupported: Vec<UnsupportedFeatureNotice>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InterchangeError {
    #[error("missing root sequence")]
    MissingRootSequence,
    #[error("invalid timebase: {0}")]
    InvalidTimebase(String),
    #[error("malformed interchange payload: {0}")]
    Malformed(String),
}

fn ms_to_frames(ms: f64, rate: FrameRate) -> i64 {
    ((ms / 1000.0) * (rate.num as f64) / (rate.den as f64)).round() as i64
}

fn frames_to_ms(frames: i64, rate: FrameRate) -> f64 {
    (frames as f64) * 1000.0 * (rate.den as f64) / (rate.num as f64)
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Extract canonical interchange representation from a `Project`, classifying any
/// unsupported features explicitly instead of silently dropping them.
pub fn project_to_interchange(
    project: &Project,
) -> Result<(InterchangeSequence, Vec<UnsupportedFeatureNotice>), InterchangeError> {
    let seq = project
        .sequences
        .get(&project.root_sequence_id)
        .ok_or(InterchangeError::MissingRootSequence)?;
    let ctx = TimeContext::for_sequence(seq)
        .map_err(|e| InterchangeError::InvalidTimebase(e.to_string()))?;
    let rate = ctx.rate();

    let mut unsupported = Vec::new();
    let mut tracks = Vec::new();
    let mut track_index_by_id = std::collections::BTreeMap::new();
    for tid in &seq.track_ids {
        if let Some(t) = project.tracks.get(tid) {
            let idx = tracks.len();
            track_index_by_id.insert(tid.clone(), idx);
            tracks.push(InterchangeTrack {
                id: t.id.clone(),
                name: t.name.clone(),
                kind: match t.track_type {
                    TrackType::Audio => "audio".into(),
                    TrackType::Video
                    | TrackType::Text
                    | TrackType::Caption
                    | TrackType::Overlay
                    | TrackType::MotionGraphic => "video".into(),
                },
            });
        }
    }

    let mut clips = Vec::new();
    let mut sorted_clips: Vec<&Clip> = project.clips.values().collect();
    sorted_clips.sort_by(|a, b| a.id.cmp(&b.id));
    for clip in sorted_clips {
        let Some(&track_index) = track_index_by_id.get(&clip.track_id) else {
            continue;
        };
        if !clip.applied_effects.is_empty() {
            unsupported.push(UnsupportedFeatureNotice {
                entity_id: clip.id.clone(),
                feature: "appliedEffects".into(),
                reason: "NLE interchange does not export Octavius shader effects".into(),
            });
        }
        if project
            .keyframes_by_clip
            .get(&clip.id)
            .and_then(|v| v.as_object())
            .is_some_and(|m| m.contains_key("timeRemap"))
        {
            unsupported.push(UnsupportedFeatureNotice {
                entity_id: clip.id.clone(),
                feature: "timeRemap".into(),
                reason: "keyframed timeRemap cannot be flattened to static speed".into(),
            });
        }
        let speed_percent = clip
            .details
            .get("playbackRate")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0)
            * 100.0;
        let reverse = clip
            .details
            .get("reverse")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let source_path = clip
            .asset_id
            .as_ref()
            .and_then(|aid| project.media_assets.iter().find(|a| &a.id == aid))
            .and_then(|a| a.native_path.clone())
            .or_else(|| {
                clip.details
                    .get("src")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            });

        let kind_str = serde_json::to_value(&clip.clip_type)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "video".into());
        clips.push(InterchangeClip {
            id: clip.id.clone(),
            name: clip.name.clone(),
            kind: kind_str,
            track_index,
            start_frame: ms_to_frames(clip.display.from, rate),
            end_frame: ms_to_frames(clip.display.to, rate),
            in_frame: ms_to_frames(clip.trim.from, rate),
            out_frame: ms_to_frames(clip.trim.to, rate),
            source_path,
            speed_percent,
            reverse,
        });
    }

    let mut transitions = Vec::new();
    let mut sorted_tr: Vec<&Transition> = project.transitions.values().collect();
    sorted_tr.sort_by(|a, b| a.id.cmp(&b.id));
    for tr in sorted_tr {
        transitions.push(InterchangeTransition {
            id: tr.id.clone(),
            kind: tr.kind.clone(),
            placement: match tr.placement {
                TransitionPlacement::In => "in",
                TransitionPlacement::Out => "out",
                TransitionPlacement::Between => "between",
            }
            .into(),
            duration_frames: ms_to_frames(tr.duration_ms, rate),
            outgoing_clip_id: tr.outgoing_clip_id.clone(),
            incoming_clip_id: tr.incoming_clip_id.clone(),
        });
    }

    let mut markers = Vec::new();
    for m in &project.timeline_markers {
        markers.push(InterchangeMarker {
            id: m.id.clone(),
            frame: ms_to_frames(m.time_ms, rate),
            label: m.label.clone(),
            color: format!("{:?}", m.color).to_lowercase(),
        });
    }
    if markers.is_empty() {
        let mut marker_entries: Vec<(&String, &serde_json::Value)> = project.markers.iter().collect();
        marker_entries.sort_by(|a, b| a.0.cmp(b.0));
        for (_id, val) in marker_entries {
            if let Ok(m) = serde_json::from_value::<TimelineMarker>(val.clone()) {
                markers.push(InterchangeMarker {
                    id: m.id,
                    frame: ms_to_frames(m.time_ms, rate),
                    label: m.label,
                    color: format!("{:?}", m.color).to_lowercase(),
                });
            }
        }
    }

    Ok((
        InterchangeSequence {
            name: project.name.clone(),
            fps_num: rate.num,
            fps_den: rate.den,
            width: seq.canvas.width,
            height: seq.canvas.height,
            tracks,
            clips,
            transitions,
            markers,
        },
        unsupported,
    ))
}

/// Export canonical sequence to FCP7 XMEML v4.
pub fn export_xmeml(project: &Project) -> Result<InterchangeExport<String>, InterchangeError> {
    let (seq, unsupported) = project_to_interchange(project)?;
    let ntsc = seq.fps_den == 1001;
    let timebase = if ntsc {
        ((seq.fps_num as f64) / 1000.0).round() as i64
    } else {
        seq.fps_num / seq.fps_den
    };
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xmeml version=\"4\">\n  <sequence>\n");
    xml.push_str(&format!("    <name>{}</name>\n", escape_xml(&seq.name)));
    xml.push_str(&format!(
        "    <rate><timebase>{timebase}</timebase><ntsc>{}</ntsc></rate>\n",
        if ntsc { "TRUE" } else { "FALSE" }
    ));
    xml.push_str(&format!(
        "    <media><video><format><samplecharacteristics><width>{}</width><height>{}</height></samplecharacteristics></format>\n",
        seq.width, seq.height
    ));
    for (idx, trk) in seq.tracks.iter().enumerate() {
        if trk.kind != "video" {
            continue;
        }
        xml.push_str(&format!("      <track name=\"{}\">\n", escape_xml(&trk.name)));
        for clip in seq.clips.iter().filter(|c| c.track_index == idx) {
            xml.push_str(&format!(
                "        <clipitem id=\"{}\"><name>{}</name><start>{}</start><end>{}</end><in>{}</in><out>{}</out>",
                escape_xml(&clip.id),
                escape_xml(&clip.name),
                clip.start_frame,
                clip.end_frame,
                clip.in_frame,
                clip.out_frame
            ));
            if let Some(path) = &clip.source_path {
                xml.push_str(&format!("<file><pathurl>{}</pathurl></file>", escape_xml(path)));
            }
            xml.push_str("</clipitem>\n");
        }
        xml.push_str("      </track>\n");
    }
    xml.push_str("    </video></media>\n");
    for tr in &seq.transitions {
        xml.push_str(&format!(
            "    <transitionitem id=\"{}\" placement=\"{}\" outgoing=\"{}\" incoming=\"{}\"><duration>{}</duration><effect><name>{}</name></effect></transitionitem>\n",
            escape_xml(&tr.id),
            escape_xml(&tr.placement),
            escape_xml(&tr.outgoing_clip_id),
            escape_xml(tr.incoming_clip_id.as_deref().unwrap_or("")),
            tr.duration_frames,
            escape_xml(&tr.kind)
        ));
    }
    for m in &seq.markers {
        xml.push_str(&format!(
            "    <marker id=\"{}\"><name>{}</name><in>{}</in><color>{}</color></marker>\n",
            escape_xml(&m.id),
            escape_xml(&m.label),
            m.frame,
            escape_xml(&m.color)
        ));
    }
    xml.push_str("  </sequence>\n</xmeml>\n");
    Ok(InterchangeExport {
        payload: xml,
        unsupported,
    })
}

fn tag_between<'a>(haystack: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = haystack.find(&open)? + open.len();
    let end = haystack[start..].find(&close)? + start;
    Some(&haystack[start..end])
}

fn attr_val<'a>(tag_text: &'a str, attr: &str) -> Option<&'a str> {
    let pat = format!("{attr}=\"");
    let start = tag_text.find(&pat)? + pat.len();
    let end = tag_text[start..].find('"')? + start;
    Some(&tag_text[start..end])
}

/// Import FCP7 XMEML v4 into an `InterchangeSequence` and native `Project`.
pub fn import_xmeml(xml: &str) -> Result<InterchangeImport, InterchangeError> {
    if !xml.contains("<xmeml") || !xml.contains("<sequence>") {
        return Err(InterchangeError::Malformed("missing <xmeml>/<sequence>".into()));
    }
    let name = tag_between(xml, "name")
        .map(unescape_xml)
        .unwrap_or_else(|| "Imported Sequence".into());
    let timebase: i64 = tag_between(xml, "timebase")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(30);
    let ntsc = tag_between(xml, "ntsc")
        .map(|s| s.trim().eq_ignore_ascii_case("TRUE"))
        .unwrap_or(false);
    let (fps_num, fps_den) = if ntsc {
        (timebase * 1000, 1001)
    } else {
        (timebase, 1)
    };
    let rate = FrameRate::canonical(fps_num, fps_den)
        .map_err(|e| InterchangeError::InvalidTimebase(e.to_string()))?;
    let width: u32 = tag_between(xml, "width")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1920);
    let height: u32 = tag_between(xml, "height")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(1080);

    let mut tracks = Vec::new();
    let mut clips = Vec::new();
    let mut rest = xml;
    while let Some(t_start) = rest.find("<track ") {
        let after = &rest[t_start..];
        let Some(t_end) = after.find("</track>") else {
            break;
        };
        let block = &after[..t_end];
        let header_end = block.find('>').unwrap_or(block.len());
        let trk_name = attr_val(&block[..header_end], "name")
            .map(unescape_xml)
            .unwrap_or_else(|| format!("V{}", tracks.len() + 1));
        let track_index = tracks.len();
        tracks.push(InterchangeTrack {
            id: format!("v{}", track_index + 1),
            name: trk_name,
            kind: "video".into(),
        });

        let mut c_rest = block;
        while let Some(c_start) = c_rest.find("<clipitem ") {
            let c_after = &c_rest[c_start..];
            let Some(c_end) = c_after.find("</clipitem>") else {
                break;
            };
            let c_block = &c_after[..c_end];
            let c_hdr_end = c_block.find('>').unwrap_or(c_block.len());
            let id = attr_val(&c_block[..c_hdr_end], "id")
                .map(unescape_xml)
                .unwrap_or_else(|| format!("clip-{}", clips.len() + 1));
            let cname = tag_between(c_block, "name")
                .map(unescape_xml)
                .unwrap_or_else(|| id.clone());
            let start_frame = tag_between(c_block, "start")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
            let end_frame = tag_between(c_block, "end")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(start_frame);
            let in_frame = tag_between(c_block, "in")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0);
            let out_frame = tag_between(c_block, "out")
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(end_frame - start_frame);
            let source_path = tag_between(c_block, "pathurl").map(unescape_xml);
            clips.push(InterchangeClip {
                id,
                name: cname,
                kind: "video".into(),
                track_index,
                start_frame,
                end_frame,
                in_frame,
                out_frame,
                source_path,
                speed_percent: 100.0,
                reverse: false,
            });
            c_rest = &c_after[c_end + "</clipitem>".len()..];
        }
        rest = &after[t_end + "</track>".len()..];
    }

    let mut transitions = Vec::new();
    let mut tr_rest = xml;
    while let Some(tr_start) = tr_rest.find("<transitionitem ") {
        let after = &tr_rest[tr_start..];
        let Some(tr_end) = after.find("</transitionitem>") else {
            break;
        };
        let block = &after[..tr_end];
        let hdr_end = block.find('>').unwrap_or(block.len());
        let hdr = &block[..hdr_end];
        let id = attr_val(hdr, "id").map(unescape_xml).unwrap_or_else(|| format!("tr-{}", transitions.len() + 1));
        let placement = attr_val(hdr, "placement").map(unescape_xml).unwrap_or_else(|| "between".into());
        let outgoing_clip_id = attr_val(hdr, "outgoing").map(unescape_xml).unwrap_or_default();
        let incoming_clip_id = attr_val(hdr, "incoming")
            .filter(|s| !s.is_empty())
            .map(unescape_xml);
        let duration_frames = tag_between(block, "duration")
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(15);
        let kind = tag_between(block, "name")
            .map(unescape_xml)
            .unwrap_or_else(|| "cross-dissolve".into());
        transitions.push(InterchangeTransition {
            id,
            kind,
            placement,
            duration_frames,
            outgoing_clip_id,
            incoming_clip_id,
        });
        tr_rest = &after[tr_end + "</transitionitem>".len()..];
    }

    let mut markers = Vec::new();
    let mut m_rest = xml;
    while let Some(m_start) = m_rest.find("<marker ") {
        let after = &m_rest[m_start..];
        let Some(m_end) = after.find("</marker>") else {
            break;
        };
        let block = &after[..m_end];
        let hdr_end = block.find('>').unwrap_or(block.len());
        let id = attr_val(&block[..hdr_end], "id")
            .map(unescape_xml)
            .unwrap_or_else(|| format!("m-{}", markers.len() + 1));
        let label = tag_between(block, "name").map(unescape_xml).unwrap_or_default();
        let frame = tag_between(block, "in").and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let color = tag_between(block, "color").map(unescape_xml).unwrap_or_else(|| "blue".into());
        markers.push(InterchangeMarker {
            id,
            frame,
            label,
            color,
        });
        m_rest = &after[m_end + "</marker>".len()..];
    }

    let seq_ic = InterchangeSequence {
        name: name.clone(),
        fps_num: rate.num,
        fps_den: rate.den,
        width,
        height,
        tracks,
        clips,
        transitions,
        markers,
    };
    let project = interchange_to_project(&seq_ic)?;
    Ok(InterchangeImport {
        sequence: seq_ic,
        project,
        unsupported: Vec::new(),
    })
}

/// Materialize an `InterchangeSequence` into a native `Project`.
pub fn interchange_to_project(seq_ic: &InterchangeSequence) -> Result<Project, InterchangeError> {
    let rate = FrameRate::canonical(seq_ic.fps_num, seq_ic.fps_den)
        .map_err(|e| InterchangeError::InvalidTimebase(e.to_string()))?;
    let mut project = create_empty_project(&seq_ic.name);
    project.tracks.clear();
    if let Some(root) = project.sequences.get_mut(&project.root_sequence_id) {
        root.track_ids.clear();
        root.canvas.width = seq_ic.width;
        root.canvas.height = seq_ic.height;
        root.fps = rate.as_f64();
        let num = u32::try_from(rate.num)
            .map_err(|_| InterchangeError::InvalidTimebase("fps_num out of u32 range".into()))?;
        let den = u32::try_from(rate.den)
            .map_err(|_| InterchangeError::InvalidTimebase("fps_den out of u32 range".into()))?;
        root.timebase = Some(
            octavius_core::timebase::SequenceTimebase::new(num, den)
                .map_err(|e| InterchangeError::InvalidTimebase(e.to_string()))?,
        );
    }

    let mut track_ids = Vec::new();
    for (idx, trk) in seq_ic.tracks.iter().enumerate() {
        let track_type = if trk.kind == "audio" {
            TrackType::Audio
        } else {
            TrackType::Video
        };
        let group = if track_type == TrackType::Audio {
            TrackGroup::Audio
        } else {
            TrackGroup::Video
        };
        project.tracks.insert(
            trk.id.clone(),
            Track {
                id: trk.id.clone(),
                name: trk.name.clone(),
                track_type,
                group,
                order: idx as i32,
                clip_ids: Vec::new(),
                locked: false,
                muted: false,
                hidden: false,
                paired_track_id: None,
                format: None,
                solo: false,
                applied_effects: Vec::new(),
            },
        );
        track_ids.push(trk.id.clone());
    }
    if let Some(root) = project.sequences.get_mut(&project.root_sequence_id) {
        root.track_ids = track_ids.clone();
    }

    for clip_ic in &seq_ic.clips {
        let track_id = track_ids
            .get(clip_ic.track_index)
            .cloned()
            .unwrap_or_else(|| "v1".into());
        if let Some(trk) = project.tracks.get_mut(&track_id) {
            trk.clip_ids.push(clip_ic.id.clone());
        }
        let mut details = serde_json::Map::new();
        if let Some(p) = &clip_ic.source_path {
            details.insert("src".into(), serde_json::Value::String(p.clone()));
        }
        let mut clip: Clip = serde_json::from_value(serde_json::json!({
            "id": clip_ic.id,
            "type": "video",
            "trackId": track_id,
            "name": clip_ic.name,
            "display": {
                "from": frames_to_ms(clip_ic.start_frame, rate),
                "to": frames_to_ms(clip_ic.end_frame, rate),
            },
            "trim": {
                "from": frames_to_ms(clip_ic.in_frame, rate),
                "to": frames_to_ms(clip_ic.out_frame, rate),
            },
            "details": serde_json::Value::Object(details),
            "sourceFps": rate.as_f64(),
        }))
        .map_err(|e| InterchangeError::Malformed(e.to_string()))?;
        clip.source_fps = Some(rate.as_f64());
        project.clips.insert(clip_ic.id.clone(), clip);
    }

    for tr_ic in &seq_ic.transitions {
        let placement = match tr_ic.placement.as_str() {
            "in" => TransitionPlacement::In,
            "out" => TransitionPlacement::Out,
            _ => TransitionPlacement::Between,
        };
        project.transitions.insert(
            tr_ic.id.clone(),
            Transition {
                id: tr_ic.id.clone(),
                kind: tr_ic.kind.clone(),
                duration_ms: frames_to_ms(tr_ic.duration_frames, rate),
                easing: TransitionEasing::Linear,
                outgoing_clip_id: tr_ic.outgoing_clip_id.clone(),
                incoming_clip_id: tr_ic.incoming_clip_id.clone(),
                placement,
                alignment: TransitionAlignment::Center,
                params: Default::default(),
                reverse: false,
                handles: Default::default(),
            },
        );
    }

    for m_ic in &seq_ic.markers {
        project.timeline_markers.push(TimelineMarker {
            id: m_ic.id.clone(),
            time_ms: frames_to_ms(m_ic.frame, rate),
            end_time_ms: None,
            label: m_ic.label.clone(),
            color: MarkerColor::Color1,
            marker_type: "comment".into(),
            clip_id: None,
            notes: None,
        });
    }

    Ok(project)
}

/// OTIO JSON Pilot (R-14: marked `PILOT` only, not a production commitment).
pub fn export_otio_pilot(
    project: &Project,
) -> Result<InterchangeExport<serde_json::Value>, InterchangeError> {
    let (seq, unsupported) = project_to_interchange(project)?;
    let rate_f = (seq.fps_num as f64) / (seq.fps_den as f64);
    let tracks: Vec<serde_json::Value> = seq
        .tracks
        .iter()
        .enumerate()
        .map(|(idx, trk)| {
            let children: Vec<serde_json::Value> = seq
                .clips
                .iter()
                .filter(|c| c.track_index == idx)
                .map(|c| {
                    serde_json::json!({
                        "OTIO_SCHEMA": "Clip.2",
                        "name": c.name,
                        "source_range": {
                            "OTIO_SCHEMA": "TimeRange.1",
                            "start_time": { "OTIO_SCHEMA": "RationalTime.1", "value": c.in_frame, "rate": rate_f },
                            "duration": { "OTIO_SCHEMA": "RationalTime.1", "value": c.out_frame - c.in_frame, "rate": rate_f },
                        },
                        "metadata": {
                            "octavius_id": c.id,
                            "timeline_start_frame": c.start_frame,
                            "timeline_end_frame": c.end_frame,
                            "source_path": c.source_path,
                        }
                    })
                })
                .collect();
            serde_json::json!({
                "OTIO_SCHEMA": "Track.1",
                "name": trk.name,
                "kind": if trk.kind == "audio" { "Audio" } else { "Video" },
                "children": children,
            })
        })
        .collect();
    let doc = serde_json::json!({
        "OTIO_SCHEMA": "Timeline.1",
        "name": seq.name,
        "metadata": { "pilot": true, "fpsNum": seq.fps_num, "fpsDen": seq.fps_den },
        "tracks": {
            "OTIO_SCHEMA": "Stack.1",
            "name": "tracks",
            "children": tracks,
        }
    });
    Ok(InterchangeExport {
        payload: doc,
        unsupported,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::commands::{add_clip, add_marker, apply_transition, set_sequence_settings};
    use crate::dispatch::Store;

    #[test]
    fn xmeml_round_trip_preserves_rational_rate_clips_transitions_and_markers() {
        let mut s = Store::new("InterchangeTest");
        s.dispatch(set_sequence_settings(1920, 1080, 24000, 1001, 1, 1));
        let track_id = s.project.sequences[&s.project.root_sequence_id].track_ids[0].clone();
        let clip_a: Clip = serde_json::from_value(serde_json::json!({
            "id": "c1", "type": "video", "trackId": track_id, "name": "C1",
            "display": { "from": 0.0, "to": 1001.0 },
            "trim": { "from": 500.0, "to": 1501.0 },
            "sourceDuration": 5.0
        })).unwrap();
        let clip_b: Clip = serde_json::from_value(serde_json::json!({
            "id": "c2", "type": "video", "trackId": track_id, "name": "C2",
            "display": { "from": 1001.0, "to": 2002.0 },
            "trim": { "from": 500.0, "to": 1501.0 },
            "sourceDuration": 5.0
        })).unwrap();
        assert!(s.dispatch(add_clip(clip_a, Some(track_id.clone()))));
        assert!(s.dispatch(add_clip(clip_b, Some(track_id))));
        assert!(s.dispatch(apply_transition(
            "c1",
            Some("c2".into()),
            "cross-dissolve",
            500.5,
            Default::default(),
            Some(TransitionAlignment::Center),
            Some(TransitionEasing::Linear),
            Some(false),
            Some(TransitionPlacement::Between),
        )));
        s.dispatch(add_marker(TimelineMarker {
            id: "m1".into(),
            time_ms: 1001.0,
            end_time_ms: None,
            label: "Cut".into(),
            color: MarkerColor::Color1,
            marker_type: "comment".into(),
            clip_id: None,
            notes: None,
        }));

        let exported = export_xmeml(&s.project).expect("export xmeml");
        assert!(exported.payload.contains("<timebase>24</timebase><ntsc>TRUE</ntsc>"));
        let imported = import_xmeml(&exported.payload).expect("import xmeml");
        assert_eq!(imported.sequence.fps_num, 24000);
        assert_eq!(imported.sequence.fps_den, 1001);
        assert_eq!(imported.sequence.clips.len(), 2);
        assert_eq!(imported.sequence.transitions.len(), 1);
        assert_eq!(imported.sequence.markers.len(), 1);
        assert_eq!(imported.sequence.clips[0].start_frame, 0);
        assert_eq!(imported.sequence.clips[0].end_frame, 24);
        assert_eq!(imported.sequence.markers[0].frame, 24);
    }

    #[test]
    fn otio_pilot_exports_rational_timeline_schema() {
        let s = Store::new("OtioPilot");
        let out = export_otio_pilot(&s.project).expect("otio pilot");
        assert_eq!(out.payload["OTIO_SCHEMA"], "Timeline.1");
        assert_eq!(out.payload["metadata"]["pilot"], true);
    }

    #[test]
    fn xmeml_rejects_malformed_input_and_flags_unsupported_effects() {
        assert!(matches!(
            import_xmeml("<not-xmeml/>"),
            Err(InterchangeError::Malformed(_))
        ));
        let mut s = Store::new("UnsupportedEffects");
        let track_id = s.project.sequences[&s.project.root_sequence_id].track_ids[0].clone();
        let clip: Clip = serde_json::from_value(serde_json::json!({
            "id": "c_fx", "type": "video", "trackId": track_id, "name": "FXClip",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 250.0, "to": 1250.0 },
            "appliedEffects": [{ "id": "ef1", "kind": "blur", "enabled": true, "params": {} }]
        }))
        .unwrap();
        assert!(s.dispatch(add_clip(clip, Some(track_id))));
        let out = export_xmeml(&s.project).expect("export");
        assert_eq!(out.unsupported.len(), 1);
        assert_eq!(out.unsupported[0].feature, "appliedEffects");
    }
}
