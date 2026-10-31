use ner_evaluation::{Mask, MaskShape};
use ner_mask_intel::CombineMode;

fn rect(x: f64, width: f64, combine: CombineMode) -> Mask {
    Mask {
        mask_type: MaskShape::Rectangle,
        x,
        y: 0.5,
        width,
        height: 1.0,
        combine,
        ..Default::default()
    }
}

#[test]
fn default_combine_preserves_legacy_union() {
    let a = rect(0.25, 0.5, CombineMode::Lighten);
    let b = rect(0.75, 0.5, CombineMode::Lighten);
    // Left half only in `a`, right half only in `b`: union keeps both.
    assert_eq!(
        Mask::combined_coverage(&[a.clone(), b.clone()], 0.25, 0.5, 100.0, 100.0),
        1.0
    );
    assert_eq!(
        Mask::combined_coverage(&[a, b], 0.75, 0.5, 100.0, 100.0),
        1.0
    );
}

#[test]
fn subtract_removes_from_accumulated_coverage() {
    // Full-frame base, then subtract the right half.
    let base = rect(0.5, 1.0, CombineMode::Lighten);
    let hole = rect(0.75, 0.5, CombineMode::Subtract);
    let cov_left = Mask::combined_coverage(&[base.clone(), hole.clone()], 0.25, 0.5, 100.0, 100.0);
    let cov_right = Mask::combined_coverage(&[base, hole], 0.75, 0.5, 100.0, 100.0);
    assert_eq!(cov_left, 1.0, "unsubtracted half stays fully covered");
    assert_eq!(cov_right, 0.0, "subtracted half is removed");
}

#[test]
fn intersect_first_mask_starts_from_full_frame() {
    // A lone Intersect mask must reproduce its own coverage (start = 1.0),
    // not collapse to zero.
    let only = rect(0.25, 0.5, CombineMode::Intersect);
    assert_eq!(
        Mask::combined_coverage(&[only.clone()], 0.25, 0.5, 100.0, 100.0),
        1.0
    );
    assert_eq!(
        Mask::combined_coverage(&[only], 0.75, 0.5, 100.0, 100.0),
        0.0
    );
}

#[test]
fn parse_reads_combine_and_legacy_union_alias() {
    use ner_mask_intel::CombineMode as C;
    assert_eq!(C::from_wire("union"), Some(C::Lighten));
    assert_eq!(C::from_wire("xor"), Some(C::Difference));
    assert_eq!(C::from_wire("subtract"), Some(C::Subtract));
    assert_eq!(C::from_wire("bogus"), None);
}
