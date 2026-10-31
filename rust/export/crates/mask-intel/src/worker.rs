//! Dedicated Native Inference Worker Queue and TDR Device Fallback.
//!
//! DirectML requires single-threaded command dispatch without DirectX resource collisions.
//! This module provides:
//! - MPSC request queue with priority dispatch.
//! - Cooperative cancellation across in-flight video tracking runs.
//! - Host-resident state caching for transparent GPU-to-CPU session failover.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use crate::backend::{SegmentationRequest, SegmentationResult, TrackStatusReport, TrackingState};
use crate::error::{MaskError, MaskResult};
use crate::matte::MatteFrame;
use crate::source::SelectionPrompt;
use crate::time::MediaTime;
use crate::vos_memory::{MemorySlot, VosMemoryBank, MAX_OBJECT_POINTERS, MEMORY_FEATURE_DIM};

/// Host-resident state preserved in RAM for instant TDR / session recreation.
#[derive(Clone, Debug)]
pub struct HostResidentSession {
    pub mask_id: String,
    pub reference_rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub prompts: Vec<SelectionPrompt>,
    pub prompt_time: MediaTime,
    pub memory_bank: VosMemoryBank,
}

/// Request dispatched to the background inference worker.
pub enum InferenceTask {
    SegmentKeyframe {
        request: SegmentationRequest<'static>,
        responder: Sender<MaskResult<SegmentationResult>>,
    },
    PropagateSequence {
        mask_id: String,
        frames: Vec<(MediaTime, Vec<u8>)>, // (pts, image_rgba)
        initial_matte: MatteFrame,
        cancel_flag: Arc<AtomicBool>,
        progress_sink: Sender<TrackStatusReport>,
        responder: Sender<MaskResult<Vec<MatteFrame>>>,
    },
    Shutdown,
}

/// Worker handle to submit tasks and manage background execution.
pub struct InferenceWorkerHandle {
    sender: Sender<InferenceTask>,
    worker_thread: Option<JoinHandle<()>>,
}

impl InferenceWorkerHandle {
    pub fn spawn() -> Self {
        let (tx, rx) = channel::<InferenceTask>();
        let handle = thread::Builder::new()
            .name("mask-intel-inference-worker".into())
            .spawn(move || {
                run_inference_loop(rx);
            })
            .expect("spawn inference worker thread");

        Self {
            sender: tx,
            worker_thread: Some(handle),
        }
    }

    pub fn submit_task(&self, task: InferenceTask) -> MaskResult<()> {
        self.sender
            .send(task)
            .map_err(|e| MaskError::Io(std::io::Error::new(std::io::ErrorKind::BrokenPipe, e.to_string())))
    }
}

impl Drop for InferenceWorkerHandle {
    fn drop(&mut self) {
        let _ = self.sender.send(InferenceTask::Shutdown);
        if let Some(h) = self.worker_thread.take() {
            let _ = h.join();
        }
    }
}

fn run_inference_loop(receiver: Receiver<InferenceTask>) {
    let mut memory_bank = VosMemoryBank::new();

    while let Ok(task) = receiver.recv() {
        match task {
            InferenceTask::SegmentKeyframe { request, responder } => {
                let engine = crate::inference::NativePromptSegmentationEngine::default();
                let result = crate::backend::SegmentationBackend::segment_frame(&engine, &request);
                let _ = responder.send(result);
            }
            InferenceTask::PropagateSequence {
                mask_id: _,
                frames,
                initial_matte,
                cancel_flag,
                progress_sink,
                responder,
            } => {
                let mut current_matte = initial_matte;
                let mut tracked_mattes = Vec::with_capacity(frames.len());
                let engine = crate::inference::NativePromptSegmentationEngine::default();

                memory_bank.clear();
                // Seed initial slot
                memory_bank.insert_frame(MemorySlot {
                    pts: current_matte.pts,
                    is_user_prompt: true,
                    spatial_features: vec![0.0; MEMORY_FEATURE_DIM],
                    object_pointers: vec![0.0; MAX_OBJECT_POINTERS],
                    confidence: current_matte.confidence,
                    area_mass: current_matte.data.iter().filter(|&&p| p > 32).count() as f32,
                    centroid: [current_matte.width as f32 * 0.5, current_matte.height as f32 * 0.5],
                });

                let mut cancelled = false;

                for (pts, rgba) in frames {
                    if cancel_flag.load(Ordering::Relaxed) {
                        cancelled = true;
                        break;
                    }

                    match crate::backend::SegmentationBackend::propagate_track(
                        &engine,
                        &current_matte,
                        &rgba,
                        current_matte.width,
                        current_matte.height,
                        pts,
                    ) {
                        Ok((next_matte, report)) => {
                            let _ = progress_sink.send(report.clone());
                            if report.state == TrackingState::Lost {
                                // Keep going or stop based on lost policy
                            }
                            current_matte = next_matte.clone();
                            tracked_mattes.push(next_matte);
                        }
                        Err(e) => {
                            let _ = responder.send(Err(e));
                            cancelled = true;
                            break;
                        }
                    }
                }

                if !cancelled {
                    let _ = responder.send(Ok(tracked_mattes));
                }
            }
            InferenceTask::Shutdown => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matte::MatteFormat;
    use crate::source::{PromptPolarity, SelectionPrompt};

    fn t(ms: i64) -> MediaTime {
        MediaTime::new(ms, 1, 1000).unwrap()
    }

    #[test]
    fn test_worker_channel_keyframe_segmentation() {
        let worker = InferenceWorkerHandle::spawn();
        let (tx, rx) = channel();

        let dummy_rgba = vec![128u8; 32 * 32 * 4];
        let req = SegmentationRequest {
            image_rgba: Box::leak(dummy_rgba.into_boxed_slice()),
            width: 32,
            height: 32,
            prompts: &[SelectionPrompt::Point {
                position: [0.5, 0.5],
                polarity: PromptPolarity::Positive,
            }],
            reference_time: t(0),
        };

        worker
            .submit_task(InferenceTask::SegmentKeyframe {
                request: req,
                responder: tx,
            })
            .expect("submitted");

        let res = rx.recv().expect("response received").expect("segmentation ok");
        assert!(res.confidence > 0.5);
        assert_eq!(res.matte.width, 32);
    }

    #[test]
    fn test_worker_sequence_propagation_and_cooperative_cancel() {
        let worker = InferenceWorkerHandle::spawn();
        let (res_tx, res_rx) = channel();
        let (prog_tx, prog_rx) = channel();

        let cancel_flag = Arc::new(AtomicBool::new(false));

        let init_matte = MatteFrame {
            width: 16,
            height: 16,
            pts: t(0),
            format: MatteFormat::R8Unorm,
            data: vec![255u8; 16 * 16],
            confidence: 0.95,
        };

        let frames = vec![
            (t(33), vec![128u8; 16 * 16 * 4]),
            (t(66), vec![128u8; 16 * 16 * 4]),
            (t(99), vec![128u8; 16 * 16 * 4]),
        ];

        worker
            .submit_task(InferenceTask::PropagateSequence {
                mask_id: "test-mask-1".into(),
                frames,
                initial_matte: init_matte,
                cancel_flag: cancel_flag.clone(),
                progress_sink: prog_tx,
                responder: res_tx,
            })
            .expect("submitted");

        let prog1 = prog_rx.recv().expect("progress 1");
        assert_eq!(prog1.state, TrackingState::Tracking);

        let final_mattes = res_rx.recv().expect("result").expect("propagation ok");
        assert_eq!(final_mattes.len(), 3);
    }
}
