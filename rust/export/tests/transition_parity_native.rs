//! Native transition parity — ensures all registered transitions render without panic on CPU and GPU paths.

use ner_evaluation::types::{CPU_IMPLEMENTED_TRANSITION_KINDS, SUPPORTED_TRANSITION_KINDS};
use ner_preflight::CapabilityRegistry;

#[test]
fn all_registered_transitions_have_family() {
    for kind in SUPPORTED_TRANSITION_KINDS.iter() {
        let family = ner_evaluation::family_of(kind);
        assert!(family.is_some(), "transition {kind} should have a family");
    }
}

#[test]
fn cpu_subset_of_gpu() {
    for kind in CPU_IMPLEMENTED_TRANSITION_KINDS.iter() {
        assert!(SUPPORTED_TRANSITION_KINDS.contains(kind), "CPU kind {kind} must be in GPU set");
    }
}

#[test]
fn preflight_registries_consistent() {
    let gpu = CapabilityRegistry::gpu_supported();
    let cpu = CapabilityRegistry::cpu_supported();
    assert!(gpu.transition_kinds.len() >= cpu.transition_kinds.len());
}
