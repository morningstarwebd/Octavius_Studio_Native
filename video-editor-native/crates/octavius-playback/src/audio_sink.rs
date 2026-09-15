//! Native audio sink — replaces WebAudio scheduling.
//!
//! TS sources replaced at the edge (plan §2): `audio/automation/schedule-webaudio.ts`,
//! `audio/preview-mixer.ts`. DSP math/measure/loudness (ner-audio) is reused,
//! never reimplemented.

/// Native audio output contract (cpal/wasapi backend in N10).
pub trait AudioSink {
    fn play(&mut self);
    fn pause(&mut self);
    fn set_volume(&mut self, volume_0_1: f32);
}

/// No-op sink for headless/tests.
#[derive(Debug, Default)]
pub struct NullSink {
    pub volume: f32,
}

impl AudioSink for NullSink {
    fn play(&mut self) {}
    fn pause(&mut self) {}
    fn set_volume(&mut self, volume_0_1: f32) {
        self.volume = volume_0_1;
    }
}
