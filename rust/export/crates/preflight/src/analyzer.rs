use ner_protocol::snapshot::ExportSnapshot;

use crate::capability::{
    BlendModeKind, Capability, CapabilityRegistry, CapabilityReport, EffectKind, FeatureSource,
    MaskType, TransitionKind, UnsupportedFeature,
};

/// Analyze every semantic requirement in the project against both backend
/// capability registries. Returns a backend-specific capability report.
///
/// The report captures:
/// - Which features each backend supports
/// - Which features each backend *cannot* handle (with source attribution)
/// - Whether either backend can fully satisfy the project requirements
pub fn analyze_project_requirements(
    snapshot: &ExportSnapshot,
    gpu_registry: &CapabilityRegistry,
    cpu_registry: &CapabilityRegistry,
) -> CapabilityReport {
    let mut requirements: Vec<(Capability, FeatureSource)> = Vec::new();
    let mut gpu_unsupported: Vec<UnsupportedFeature> = Vec::new();
    let mut cpu_unsupported: Vec<UnsupportedFeature> = Vec::new();

    // 1. Clip types — NOT capability-checked.
    //    The render graph remains the single execution contract, and executors
    //    are responsible for executing every node (GPU-native or CPU-rasterized
    //    internally). Capability analysis validates only features that have
    //    native implementations (effects, transitions, masks, blend modes).
    //    Clip types are excluded so text/caption presence never forces a CPU
    //    backends — the executor handles them via CPU rasterization + upload.

    for clip in &snapshot.clips {
        // 2. Effects on each clip
        for effect in &clip.applied_effects {
            if !effect.enabled {
                continue;
            }
            if let Some(effect_cap) =
                EffectKind::from_str(&effect.kind).map(|k| Capability::Effect(k))
            {
                let source = FeatureSource::Clip {
                    clip_id: clip.id.clone(),
                };
                requirements.push((effect_cap.clone(), source.clone()));

                if !gpu_registry.is_supported(&effect_cap) {
                    gpu_unsupported.push(UnsupportedFeature {
                        feature: effect_cap.clone(),
                        source: source.clone(),
                        reason: format!("Effect '{}' not supported on GPU", effect.kind),
                    });
                }
                if !cpu_registry.is_supported(&effect_cap) {
                    cpu_unsupported.push(UnsupportedFeature {
                        feature: effect_cap.clone(),
                        source: source.clone(),
                        reason: format!("Effect '{}' not supported on CPU", effect.kind),
                    });
                }
            } else {
                // Unknown effect — neither backend supports it
                let source = FeatureSource::Clip {
                    clip_id: clip.id.clone(),
                };
                let cap = Capability::Effect(EffectKind::Brightness); // placeholder for unknown
                gpu_unsupported.push(UnsupportedFeature {
                    feature: cap.clone(),
                    source: source.clone(),
                    reason: format!("Unknown effect '{}' not supported on GPU", effect.kind),
                });
                cpu_unsupported.push(UnsupportedFeature {
                    feature: cap,
                    source,
                    reason: format!("Unknown effect '{}' not supported on CPU", effect.kind),
                });
            }
        }

        // 3. Blend modes on each clip
        if let Some(blend_str) = clip.details.get("blendMode").and_then(|v| v.as_str()) {
            if let Some(blend_cap) =
                BlendModeKind::from_str(blend_str).map(|k| Capability::BlendMode(k))
            {
                let source = FeatureSource::Clip {
                    clip_id: clip.id.clone(),
                };
                requirements.push((blend_cap.clone(), source.clone()));

                if !gpu_registry.is_supported(&blend_cap) {
                    gpu_unsupported.push(UnsupportedFeature {
                        feature: blend_cap.clone(),
                        source: source.clone(),
                        reason: format!("Blend mode '{}' not supported on GPU", blend_str),
                    });
                }
                if !cpu_registry.is_supported(&blend_cap) {
                    cpu_unsupported.push(UnsupportedFeature {
                        feature: blend_cap.clone(),
                        source: source.clone(),
                        reason: format!("Blend mode '{}' not supported on CPU", blend_str),
                    });
                }
            } else {
                // Unknown blend mode — neither backend supports it
                let source = FeatureSource::Clip {
                    clip_id: clip.id.clone(),
                };
                let cap = Capability::BlendMode(BlendModeKind::Normal); // placeholder for unknown
                gpu_unsupported.push(UnsupportedFeature {
                    feature: cap.clone(),
                    source: source.clone(),
                    reason: format!("Unknown blend mode '{}' not supported on GPU", blend_str),
                });
                cpu_unsupported.push(UnsupportedFeature {
                    feature: cap,
                    source,
                    reason: format!("Unknown blend mode '{}' not supported on CPU", blend_str),
                });
            }
        }

        // 4. Masks on each clip
        if let Some(masks_obj) = clip.details.get("masks").and_then(|v| v.as_object()) {
            if let Some(mask_list) = masks_obj.get("masks").and_then(|v| v.as_array()) {
                for m in mask_list {
                    if let Some(mask_type_str) = m.get("type").and_then(|v| v.as_str()) {
                        if let Some(mask_cap) =
                            MaskType::from_str(mask_type_str).map(|k| Capability::Mask(k))
                        {
                            let source = FeatureSource::Clip {
                                clip_id: clip.id.clone(),
                            };
                            requirements.push((mask_cap.clone(), source.clone()));

                            if !gpu_registry.is_supported(&mask_cap) {
                                gpu_unsupported.push(UnsupportedFeature {
                                    feature: mask_cap.clone(),
                                    source: source.clone(),
                                    reason: format!(
                                        "Mask type '{}' not supported on GPU",
                                        mask_type_str
                                    ),
                                });
                            }
                            if !cpu_registry.is_supported(&mask_cap) {
                                cpu_unsupported.push(UnsupportedFeature {
                                    feature: mask_cap.clone(),
                                    source: source.clone(),
                                    reason: format!(
                                        "Mask type '{}' not supported on CPU",
                                        mask_type_str
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // 5. Transitions — recorded as requirements for backend selection.
    //    NOTE: transitions are NOT treated as "never blocking". The preflight
    //    gate blocks an unrenderable kind rather than silently substituting
    //    cross-dissolve (NO-FAKE-PARITY). What IS guaranteed is coverage:
    //    every kind in the TS registry — including the 15 categories the TS
    //    panel greys out, which TS keeps rendering for old projects — is
    //    present in the native SUPPORTED and VERIFIED lists, so a real
    //    project never hits that gate. The analyzer's job is only to record
    //    which kinds the project needs.
    for transition in &snapshot.transitions {
        if let Some(trans_cap) =
            TransitionKind::from_str(&transition.kind).map(|k| Capability::Transition(k))
        {
            let source = FeatureSource::Transition {
                transition_id: transition.id.clone(),
            };
            requirements.push((trans_cap.clone(), source.clone()));

            // A transition with a CPU kernel but NO WGSL shader must not be
            // sent to the GPU: the executor would bail on it. Marking it
            // GPU-unsupported here is what makes the export select the CPU
            // backend - and the CPU backend CAN render it, so the export is
            // not blocked.
            //
            // It is deliberately NOT added to `cpu_unsupported`: the CPU has
            // the kernel.
            if !gpu_registry.is_supported(&trans_cap) && cpu_registry.is_supported(&trans_cap) {
                gpu_unsupported.push(UnsupportedFeature {
                    feature: trans_cap,
                    source,
                    reason: format!(
                        "Transition '{}' has a CPU kernel but no GPU shader; the \
                         export runs on the CPU backend",
                        transition.kind
                    ),
                });
            }
        }
    }

    // 6. Global grading — neither backend supports it
    if snapshot.global_grading.enabled {
        let source = FeatureSource::Project;

        gpu_unsupported.push(UnsupportedFeature {
            feature: Capability::Effect(EffectKind::LumetriColor),
            source: source.clone(),
            reason: format!("Global grading not supported on GPU"),
        });
        cpu_unsupported.push(UnsupportedFeature {
            feature: Capability::Effect(EffectKind::LumetriColor),
            source: source.clone(),
            reason: format!("Global grading not supported on CPU"),
        });
    }

    // Build reasons
    let gpu_reasons: Vec<String> = gpu_unsupported
        .iter()
        .map(|u| format!("[{}] {}", u.feature.name(), u.reason))
        .collect();

    let cpu_reasons: Vec<String> = cpu_unsupported
        .iter()
        .map(|u| format!("[{}] {}", u.feature.name(), u.reason))
        .collect();

    CapabilityReport {
        gpu_supported: gpu_unsupported.is_empty(),
        cpu_supported: cpu_unsupported.is_empty(),
        gpu_unsupported,
        cpu_unsupported,
        requirements,
        gpu_reasons,
        cpu_reasons,
    }
}
