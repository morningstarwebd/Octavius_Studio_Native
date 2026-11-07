//! Shared rational timebase persistence and validation tests (§4 C3, §5.4, Task 4.4).

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{SequenceTimebase, TimebaseError};
use octavius_vcs::schema::core_schema::CORE_PROPERTIES;
use octavius_vcs::schema::property::ValueType;
use octavius_vcs::VcsEngine;
use tempfile::tempdir;

#[test]
fn test_exact_rational_timebase_round_trips_without_f64_distortion() {
    let rates = vec![
        SequenceTimebase { num: 24000, den: 1001 },
        SequenceTimebase { num: 30000, den: 1001 },
        SequenceTimebase { num: 60000, den: 1001 },
        SequenceTimebase { num: 24, den: 1 },
        SequenceTimebase { num: 120, den: 1 },
    ];

    for rate in rates {
        let json = serde_json::to_string(&rate).unwrap();
        let decoded: SequenceTimebase = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.num, rate.num);
        assert_eq!(decoded.den, rate.den);
    }
}

#[test]
fn test_sequence_timebase_accessor_contract_and_preset_derivation() {
    let mut project = create_test_project("proj_tb_test");
    let root_id = project.root_sequence_id.clone();
    let seq = project.sequences.get_mut(&root_id).unwrap();

    // 1. Explicit rational timebase
    seq.timebase = Some(SequenceTimebase { num: 24000, den: 1001 });
    let tb = seq.timebase().unwrap();
    assert_eq!(tb.num, 24000);
    assert_eq!(tb.den, 1001);

    // 2. Preset derivation under literal rule (§C3 rule 4)
    seq.timebase = None;
    seq.fps = 23.976;
    let derived_23976 = seq.timebase().unwrap();
    assert_eq!(derived_23976.num, 24000);
    assert_eq!(derived_23976.den, 1001);

    seq.fps = 24.0;
    let derived_24 = seq.timebase().unwrap();
    assert_eq!(derived_24.num, 24);
    assert_eq!(derived_24.den, 1);

    seq.fps = 29.97;
    let derived_2997 = seq.timebase().unwrap();
    assert_eq!(derived_2997.num, 30000);
    assert_eq!(derived_2997.den, 1001);

    seq.fps = 60.0;
    let derived_60 = seq.timebase().unwrap();
    assert_eq!(derived_60.num, 60);
    assert_eq!(derived_60.den, 1);

    // 3. Arbitrary non-preset fps fails with LegacyAmbiguousRate
    seq.fps = 13.37;
    let err_ambig = seq.timebase();
    assert_eq!(err_ambig, Err(TimebaseError::LegacyAmbiguousRate));

    // 4. Zero denominator fails with ZeroDenominator
    seq.timebase = Some(SequenceTimebase { num: 24, den: 0 });
    let err_zero = seq.timebase();
    assert_eq!(err_zero, Err(TimebaseError::ZeroDenominator));

    // 5. Zero numerator fails with ZeroNumerator
    seq.timebase = Some(SequenceTimebase { num: 0, den: 24 });
    let err_num_zero = seq.timebase();
    assert_eq!(err_num_zero, Err(TimebaseError::ZeroNumerator));
}

#[test]
fn test_sequence_timebase_validation_and_canonicalization() {
    // Zero checks
    assert_eq!(SequenceTimebase::new(0, 24), Err(TimebaseError::ZeroNumerator));
    assert_eq!(SequenceTimebase::new(24, 0), Err(TimebaseError::ZeroDenominator));
    assert_eq!(SequenceTimebase::canonical(0, 1), Err(TimebaseError::ZeroNumerator));
    assert_eq!(SequenceTimebase::canonical(1, 0), Err(TimebaseError::ZeroDenominator));

    // Canonical reduction via GCD
    let norm1 = SequenceTimebase::canonical(48, 2).unwrap();
    assert_eq!(norm1, SequenceTimebase { num: 24, den: 1 });

    let norm2 = SequenceTimebase::canonical(48000, 2002).unwrap();
    assert_eq!(norm2, SequenceTimebase { num: 24000, den: 1001 });

    let norm3 = SequenceTimebase::canonical(60, 2).unwrap();
    assert_eq!(norm3, SequenceTimebase { num: 30, den: 1 });
}

#[test]
fn test_checked_i128_time_conversions_and_overflow() {
    let rate = octavius_core::time::FrameRate::FPS_23_976;

    // Frame 0 is tick 0
    let t0 = rate.checked_tick_of(0).unwrap();
    assert_eq!(t0.0, 0);
    assert_eq!(rate.checked_frame_at(t0).unwrap(), 0);

    // Exact cycle: 24000 frames is exactly 1001 seconds
    let t_cycle = rate.checked_tick_of(24000).unwrap();
    let expected_ticks = 1001i64 * octavius_core::time::TICKS_PER_SECOND;
    assert_eq!(t_cycle.0, expected_ticks);
    assert_eq!(rate.checked_frame_at(t_cycle).unwrap(), 24000);

    // Large frame index (10,000,000 frames ~ 115 hours) computes without loss
    let large_f = 10_000_000i64;
    let t_large = rate.checked_tick_of(large_f).unwrap();
    assert_eq!(rate.checked_frame_at(t_large).unwrap(), large_f);

    // Overflow check: extreme frame index produces typed TemporalOverflow error
    let extreme_f = i64::MAX;
    let err_overflow = rate.checked_tick_of(extreme_f);
    assert_eq!(err_overflow, Err(TimebaseError::TemporalOverflow));

    // Negative frame semantics and Euclidean division consistency
    let neg_f = -24000i64;
    let t_neg = rate.checked_tick_of(neg_f).unwrap();
    assert_eq!(t_neg.0, -expected_ticks);
    assert_eq!(rate.checked_frame_at(t_neg).unwrap(), neg_f);

    // Sub-frame truncation/rounding (Euclidean floor division)
    let t_sub = octavius_core::time::Tick(t_cycle.0 + 500); // 500 ticks past exact frame boundary
    assert_eq!(rate.checked_frame_at(t_sub).unwrap(), 24000); // stays within frame 24000
}

#[test]
fn test_sequence_timebase_schema_registration() {
    let num_prop = CORE_PROPERTIES
        .iter()
        .find(|p| p.path == "sequence.timebase.num")
        .expect("sequence.timebase.num must be registered in core schema");

    assert_eq!(num_prop.value_type, ValueType::Integer);
    assert_eq!(num_prop.since_schema, 2);

    let den_prop = CORE_PROPERTIES
        .iter()
        .find(|p| p.path == "sequence.timebase.den")
        .expect("sequence.timebase.den must be registered in core schema");

    assert_eq!(den_prop.value_type, ValueType::Integer);
    assert_eq!(den_prop.since_schema, 2);
}

#[test]
fn test_vcs_snapshot_and_hydration_preserves_exact_timebase() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_vcs_tb").unwrap();
    let mut project = create_test_project("proj_vcs_tb");
    let root_id = project.root_sequence_id.clone();

    // Set 23.976 NTSC broadcast rate as exact rational
    project.sequences.get_mut(&root_id).unwrap().timebase =
        Some(SequenceTimebase { num: 24000, den: 1001 });

    let save = engine.save_version(&project, Some("Exact timebase commit".into()), None, None).unwrap();

    let commit = engine.repo.read_commit(&save.commit_id).unwrap();
    let snapshot = engine.repo.read_snapshot(&commit.snapshot_id).unwrap();
    let hydrated_project = snapshot.decode_project().unwrap();

    let hydrated_seq = hydrated_project.sequences.get(&root_id).unwrap();
    assert_eq!(
        hydrated_seq.timebase,
        Some(SequenceTimebase { num: 24000, den: 1001 })
    );

    let exact_rate = hydrated_seq.timebase().unwrap();
    assert_eq!(exact_rate.num, 24000);
    assert_eq!(exact_rate.den, 1001);
}
