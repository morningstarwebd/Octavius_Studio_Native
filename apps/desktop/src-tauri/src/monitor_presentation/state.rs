//! Monitor presentation state: retained pixels are NOT current validity (v13 §5a).

use super::identity::{asset_valid, CompositionIdentity, CompositionStructureEntry};
use parking_lot::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub struct DisplayedImage {
    pub composition: CompositionIdentity,
    pub provider_key_diagnostic: Option<String>,
    /// Displayed composition STRUCTURE belongs to the expected composition.
    pub valid_for_current_asset: bool,
    /// Displayed frame matches the currently requested source position.
    /// Can be false while asset validity remains true (seek / advancing play).
    pub valid_for_current_request: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MonitorPresentation {
    NeverReceived,
    FirstFramePending { request_id: u64 },
    Displaying { image: DisplayedImage },
    /// Pixels remain visible but are not a valid preview of the current asset.
    Obsolete { image: DisplayedImage },
    Failed { reason: String, image: Option<DisplayedImage> },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PresentationStateCounters {
    pub obsolete_image_visible: u64,
    pub request_invalidated: u64,
    pub asset_invalidated: u64,
    pub first_frame_accepted: u64,
    pub failed_with_retained_pixels: u64,
    pub buffering_transitions: u64,
}

pub struct MonitorState {
    state: Mutex<MonitorPresentation>,
    counters: Mutex<PresentationStateCounters>,
}

impl Default for MonitorState {
    fn default() -> Self {
        Self {
            state: Mutex::new(MonitorPresentation::NeverReceived),
            counters: Mutex::new(PresentationStateCounters::default()),
        }
    }
}

impl MonitorState {
    pub fn snapshot(&self) -> MonitorPresentation {
        self.state.lock().clone()
    }

    /// A domain change never makes retained pixels valid for the new request.
    pub fn on_domain_changed(&self) {
        let mut s = self.state.lock();
        let mut counters = self.counters.lock();
        match &*s {
            MonitorPresentation::Displaying { image } | MonitorPresentation::Obsolete { image } => {
                let mut obsolete = image.clone();
                obsolete.valid_for_current_asset = false;
                obsolete.valid_for_current_request = false;
                *s = MonitorPresentation::Obsolete { image: obsolete };
                counters.obsolete_image_visible += 1;
                counters.request_invalidated += 1;
            }
            MonitorPresentation::FirstFramePending { .. } => {
                *s = MonitorPresentation::NeverReceived;
            }
            MonitorPresentation::Failed { image: Some(image), .. } => {
                let mut obsolete = image.clone();
                obsolete.valid_for_current_asset = false;
                obsolete.valid_for_current_request = false;
                *s = MonitorPresentation::Obsolete { image: obsolete };
                counters.obsolete_image_visible += 1;
            }
            MonitorPresentation::Failed { image: None, .. } => {
                *s = MonitorPresentation::NeverReceived;
            }
            MonitorPresentation::NeverReceived => {}
        }
    }

    pub fn begin_waiting(&self, request_id: u64) {
        let mut s = self.state.lock();
        if matches!(*s, MonitorPresentation::NeverReceived) {
            *s = MonitorPresentation::FirstFramePending { request_id };
            self.counters.lock().buffering_transitions += 1;
        }
    }

    /// True ONLY while waiting for initial pixels (`NeverReceived` or
    /// `FirstFramePending`). Never treats `Failed` as awaiting pixels.
    pub fn is_awaiting_pixels(&self) -> bool {
        matches!(
            *self.state.lock(),
            MonitorPresentation::NeverReceived | MonitorPresentation::FirstFramePending { .. }
        )
    }

    /// Distinguish `never-received`, `first-frame-pending`, `displaying`,
    /// `displaying-stale`, `buffering` (`Obsolete`), and `failed`.
    pub fn presentation_label(&self) -> &'static str {
        match &*self.state.lock() {
            MonitorPresentation::NeverReceived => "never-received",
            MonitorPresentation::FirstFramePending { .. } => "first-frame-pending",
            MonitorPresentation::Displaying { image } if image.valid_for_current_request => {
                "displaying"
            }
            MonitorPresentation::Displaying { .. } => "displaying-stale",
            MonitorPresentation::Obsolete { .. } => "buffering",
            MonitorPresentation::Failed { .. } => "failed",
        }
    }

    /// Temporary underrun/buffering: transition `NeverReceived` to
    /// `FirstFramePending`, or mark an active `Displaying` frame stale while
    /// preserving its pixels. Never clears a `Failed` state.
    pub fn on_buffering(&self, request_id: u64) {
        let mut s = self.state.lock();
        let mut counters = self.counters.lock();
        match &mut *s {
            MonitorPresentation::NeverReceived => {
                *s = MonitorPresentation::FirstFramePending { request_id };
                counters.buffering_transitions += 1;
            }
            MonitorPresentation::Displaying { image } if image.valid_for_current_request => {
                image.valid_for_current_request = false;
                counters.request_invalidated += 1;
                counters.buffering_transitions += 1;
            }
            _ => {}
        }
    }

    /// Called whenever the expected composition changes. Structure change
    /// (new asset / clip transition / relink / relevant revision) marks the
    /// retained image Obsolete without clearing its pixels.
    pub fn on_expected_structure(&self, expected_structure: &[CompositionStructureEntry]) {
        let mut s = self.state.lock();
        let mut counters = self.counters.lock();
        match &*s {
            MonitorPresentation::Displaying { image } | MonitorPresentation::Obsolete { image } => {
                let valid = asset_valid(&image.composition.structure, &super::identity::CompositionRequestIdentity {
                    kind: image.composition.kind,
                    context_id: image.composition.context_id,
                    generation: image.composition.generation,
                    revision: image.composition.revision,
                    structure: expected_structure.to_vec(),
                    requested_positions: Default::default(),
                    requested_project_timeline_us: 0,
                    sequence_at_decision: 0,
                });
                if valid {
                    if !matches!(*s, MonitorPresentation::Displaying { .. }) {
                        *s = MonitorPresentation::Displaying { image: image.clone() };
                    }
                } else {
                    let mut obsolete = image.clone();
                    obsolete.valid_for_current_asset = false;
                    obsolete.valid_for_current_request = false;
                    if !obsolete.valid_for_current_asset || !matches!(*s, MonitorPresentation::Obsolete { .. }) {
                        counters.asset_invalidated += 1;
                        counters.obsolete_image_visible += 1;
                    }
                    *s = MonitorPresentation::Obsolete { image: obsolete };
                }
            }
            _ => {}
        }
    }

    /// A matching frame was accepted AND uploaded: restore full validity.
    pub fn on_frame_accepted(&self, composition: CompositionIdentity, matches_expected: bool) {
        let mut s = self.state.lock();
        let single = composition.structure.len() == 1;
        let image = DisplayedImage {
            provider_key_diagnostic: if single {
                composition.structure.first().map(|e| e.provider_key.clone())
            } else { None },
            composition,
            valid_for_current_asset: true,
            // A physically presented frame is not automatically a CURRENT-frame
            // match; that requires the two-layer identity contract.
            valid_for_current_request: matches_expected,
        };
        *s = MonitorPresentation::Displaying { image };
        self.counters.lock().first_frame_accepted += 1;
    }

    /// Seek within the same clip / advancing playback: pixels stay, but the
    /// image is no longer a current-frame match. Asset validity is unchanged.
    pub fn on_request_advanced(&self) {
        let mut s = self.state.lock();
        if let MonitorPresentation::Displaying { image } = &mut *s {
            if image.valid_for_current_request {
                image.valid_for_current_request = false;
                self.counters.lock().request_invalidated += 1;
            }
        }
    }

    /// Failed acquisition: keep valid pixels where safe, report the failure.
    pub fn on_failure(&self, reason: String) {
        let mut s = self.state.lock();
        let retained = match &*s {
            MonitorPresentation::Displaying { image } | MonitorPresentation::Obsolete { image } => Some(image.clone()),
            _ => None,
        };
        if retained.is_some() {
            self.counters.lock().failed_with_retained_pixels += 1;
        }
        *s = MonitorPresentation::Failed { reason, image: retained };
    }

    pub fn counters(&self) -> PresentationStateCounters {
        *self.counters.lock()
    }
}

#[cfg(test)]
mod phase3_state_tests {
    use super::*;

    #[test]
    fn failed_state_is_never_reported_as_awaiting_pixels() {
        let ms = MonitorState::default();
        assert!(ms.is_awaiting_pixels());
        assert_eq!(ms.presentation_label(), "never-received");

        ms.on_buffering(42);
        assert!(ms.is_awaiting_pixels());
        assert_eq!(ms.presentation_label(), "first-frame-pending");
        assert_eq!(ms.counters().buffering_transitions, 1);

        ms.on_failure("decode failed".into());
        assert!(!ms.is_awaiting_pixels());
        assert_eq!(ms.presentation_label(), "failed");
    }

    #[test]
    fn full_presentation_lifecycle_covers_pending_starvation_hold_seek_black_failure_and_upload() {
        use super::super::identity::{
            CompositionIdentity, CompositionStructureEntry, EvaluatedFramePosition,
        };
        use super::super::sidecar::{AckOutcome, PresentationSidecar};

        let ms = MonitorState::default();
        let entry_a = CompositionStructureEntry {
            clip_id: "clip-a".into(),
            provider_key: "clip-a.mp4".into(),
            trim_from_us: 0,
            trim_to_us: 10_000_000,
            source_mapping_id: "map-a".into(),
        };
        let entry_b = CompositionStructureEntry {
            clip_id: "clip-b".into(),
            provider_key: "clip-b.mp4".into(),
            trim_from_us: 0,
            trim_to_us: 10_000_000,
            source_mapping_id: "map-b".into(),
        };
        let comp_a = CompositionIdentity {
            kind: 1,
            context_id: 1,
            generation: 1,
            revision: 1,
            frame_index: 0,
            timestamp_us: 0,
            sequence: 10,
            structure: vec![entry_a],
            frame_position: EvaluatedFramePosition::default(),
        };

        // 1. First frame pending
        ms.on_buffering(1);
        assert_eq!(ms.presentation_label(), "first-frame-pending");
        assert!(ms.is_awaiting_pixels());

        // 2. Genuine black footage accepted -> Displaying (never treated as buffering)
        ms.on_frame_accepted(comp_a.clone(), true);
        assert_eq!(ms.presentation_label(), "displaying");
        assert!(!ms.is_awaiting_pixels());

        // 3. Temporary decoder starvation -> retains last good frame as displaying-stale
        ms.on_buffering(2);
        assert_eq!(ms.presentation_label(), "displaying-stale");
        assert!(matches!(
            ms.snapshot(),
            MonitorPresentation::Displaying { ref image } if image.valid_for_current_asset && !image.valid_for_current_request
        ));

        // 4. Seeking / asset change -> Obsolete (buffering) while retaining pixels
        ms.on_expected_structure(&[entry_b]);
        assert_eq!(ms.presentation_label(), "buffering");
        assert!(matches!(ms.snapshot(), MonitorPresentation::Obsolete { .. }));

        // 5. Permanent decoder failure -> Failed (not awaiting pixels)
        ms.on_failure("ffmpeg exited".into());
        assert_eq!(ms.presentation_label(), "failed");
        assert!(!ms.is_awaiting_pixels());

        // 6. GPU upload acknowledgement via PresentationSidecar
        let sidecar = PresentationSidecar::default();
        sidecar.register(1, 10, comp_a);
        assert_eq!(sidecar.acknowledge(1, 10), AckOutcome::Removed);
    }
}
