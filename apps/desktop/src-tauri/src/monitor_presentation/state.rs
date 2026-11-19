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

    pub fn begin_waiting(&self, request_id: u64) {
        let mut s = self.state.lock();
        if matches!(*s, MonitorPresentation::NeverReceived) {
            *s = MonitorPresentation::FirstFramePending { request_id };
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
