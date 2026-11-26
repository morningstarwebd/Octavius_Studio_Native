//! Story blueprint construction — port of `blueprint_generator.py`.
//! Split from `story.rs` to respect the 320-line module limit.

use std::collections::HashMap;

use crate::semantic::SegmentAnnotation;
use crate::types::{round4, AtomicSegment, SegmentKind};

use crate::story::Story;


/// Verified, quality-scored stories with their blueprints.
#[derive(Clone, Debug, PartialEq)]
pub struct Blueprint {
    pub id: String,
    pub story_id: String,
    pub story_name: String,
    pub segment_ids: Vec<String>,
    pub start: f64,
    pub end: f64,
    pub cut_timestamps: Vec<f64>,
    pub cut_confidence: f64,
    pub signature: String,
}

pub(crate) fn build_blueprint(
    story: &Story,
    segments: &HashMap<&str, &AtomicSegment>,
    annotations: &HashMap<&str, &SegmentAnnotation>,
) -> Option<Blueprint> {
    if story.segment_ids.is_empty() {
        return None;
    }
    let mut cut_timestamps = Vec::new();
    let mut previous_role: Option<SegmentKind> = None;
    let mut confidences = Vec::new();
    for id in &story.segment_ids {
        if let Some(segment) = segments.get(id.as_str()) {
            if let Some(annotation) = annotations.get(id.as_str()) {
                if previous_role.is_some_and(|role| role != annotation.story_role) {
                    cut_timestamps.push(round4(segment.start_s));
                }
                previous_role = Some(annotation.story_role);
            }
        }
        if let Some(annotation) = annotations.get(id.as_str()) {
            confidences.push(annotation.confidence_score);
        }
    }
    let first = segments.get(story.segment_ids.first()?.as_str())?;
    let last = segments.get(story.segment_ids.last()?.as_str())?;
    let cut_confidence = if confidences.is_empty() {
        0.5
    } else {
        round4(confidences.iter().sum::<f64>() / confidences.len() as f64)
    };
    Some(Blueprint {
        id: format!("bp_{}_{}_{}", story.id, story.version, story.segment_ids.len()),
        story_id: story.id.clone(),
        story_name: story.name.clone(),
        segment_ids: story.segment_ids.clone(),
        start: first.start_s,
        end: last.end_s,
        cut_timestamps,
        cut_confidence,
        signature: format!("{}:{}", story.id, story.segment_ids.join("|")),
    })
}

