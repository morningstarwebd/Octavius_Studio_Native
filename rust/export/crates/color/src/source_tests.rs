use crate::source::*;
use crate::{ColorInfo, Matrix, Primaries, Range, Transfer};

fn source(
    range: Option<&str>,
    matrix: Option<&str>,
    transfer: Option<&str>,
    primaries: Option<&str>,
) -> SourceColorMetadata {
    SourceColorMetadata::from_raw_tags(range, matrix, transfer, primaries)
}

#[test]
fn supported_names_map_to_model_values() {
    let meta = source(
        Some("tv"),
        Some("bt709"),
        Some("bt709"),
        Some("bt709"),
    );
    assert_eq!(meta.range, Tagged::Known(Range::Limited));
    assert_eq!(meta.matrix, Tagged::Known(Matrix::Bt709));
    assert_eq!(meta.transfer, Tagged::Known(Transfer::Bt709));
    assert_eq!(meta.primaries, Tagged::Known(Primaries::Bt709));

    let meta = source(Some("pc"), Some("bt2020nc"), Some("smpte2084"), Some("bt2020"));
    assert_eq!(meta.range, Tagged::Known(Range::Full));
    assert_eq!(meta.matrix, Tagged::Known(Matrix::Bt2020Ncl));
    assert_eq!(meta.transfer, Tagged::Known(Transfer::Pq));
    assert_eq!(meta.primaries, Tagged::Known(Primaries::Bt2020));

    let meta = source(Some("tv"), Some("smpte170m"), Some("smpte170m"), Some("smpte170m"));
    assert_eq!(meta.matrix, Tagged::Known(Matrix::Bt601));
    assert_eq!(meta.transfer, Tagged::Known(Transfer::Bt709));
    assert_eq!(meta.primaries, Tagged::Known(Primaries::Bt601_525));

    let meta = source(Some("tv"), Some("bt470bg"), Some("arib-std-b67"), Some("bt470bg"));
    assert_eq!(meta.matrix, Tagged::Known(Matrix::Bt601));
    assert_eq!(meta.transfer, Tagged::Known(Transfer::Hlg));
    assert_eq!(meta.primaries, Tagged::Known(Primaries::Bt601_625));

    let meta = source(Some("tv"), Some("bt2020c"), Some("iec61966-2-1"), Some("smpte432"));
    assert_eq!(meta.matrix, Tagged::Known(Matrix::Bt2020Ncl));
    assert_eq!(meta.transfer, Tagged::Known(Transfer::Srgb));
    assert_eq!(meta.primaries, Tagged::Known(Primaries::P3D65));
}

#[test]
fn unknown_missing_and_unsupported_are_distinct() {
    let meta = source(Some("unknown"), None, Some("smpte428"), Some("film"));
    assert_eq!(meta.range, Tagged::Unspecified);
    assert_eq!(meta.matrix, Tagged::Missing);
    assert_eq!(meta.transfer, Tagged::Unsupported("smpte428".to_string()));
    assert_eq!(meta.primaries, Tagged::Unsupported("film".to_string()));
    // Raw strings preserved for audit, including `unknown`.
    assert_eq!(meta.raw.range.as_deref(), Some("unknown"));
    assert_eq!(meta.raw.matrix, None);
    assert_eq!(meta.raw.transfer.as_deref(), Some("smpte428"));
    assert_eq!(meta.raw.primaries.as_deref(), Some("film"));
    assert_eq!(
        meta.transfer.unsupported_name(),
        Some("smpte428")
    );
    assert!(!meta.all_missing());
}

#[test]
fn bt470bg_transfer_is_unsupported_not_silently_bt709() {
    let meta = source(Some("tv"), Some("bt470bg"), Some("bt470bg"), Some("bt470bg"));
    assert_eq!(meta.matrix, Tagged::Known(Matrix::Bt601));
    assert_eq!(meta.primaries, Tagged::Known(Primaries::Bt601_625));
    assert_eq!(meta.transfer, Tagged::Unsupported("bt470bg".to_string()));
}

#[test]
fn rec709_limited_source_converts_with_source_tags() {
    let meta = source(Some("tv"), Some("bt709"), Some("bt709"), Some("bt709"));
    let decoded = DecodedColorMetadata::backend_converted(meta, ConversionBackend::FfmpegSwscale);
    assert_eq!(decoded.source.range, Tagged::Known(Range::Limited));
    assert_eq!(decoded.conversion.backend, ConversionBackend::FfmpegSwscale);
    assert!(decoded.conversion.yuv_to_rgb);
    assert_eq!(decoded.conversion.matrix, ConversionChoice::SourceTag(Matrix::Bt709));
    assert_eq!(decoded.conversion.range, ConversionChoice::SourceTag(Range::Limited));
    assert!(!decoded.conversion.transfer_applied);
    assert!(!decoded.conversion.primaries_converted);
    assert_eq!(
        decoded.color,
        ColorInfo {
            matrix: Matrix::Bt709,
            transfer: Transfer::Bt709,
            primaries: Primaries::Bt709,
            range: Range::Full,
        }
    );
    assert!(decoded.assumptions.none());
}

#[test]
fn rec709_full_range_source_applies_full_range() {
    let meta = source(Some("pc"), Some("bt709"), Some("bt709"), Some("bt709"));
    let decoded = DecodedColorMetadata::backend_converted(meta, ConversionBackend::FfmpegSwscale);
    assert_eq!(decoded.conversion.range, ConversionChoice::SourceTag(Range::Full));
    assert_eq!(decoded.color.range, Range::Full);
    assert!(decoded.assumptions.none());
}

#[test]
fn bt601_source_is_preserved() {
    let meta = source(Some("tv"), Some("smpte170m"), Some("smpte170m"), Some("smpte170m"));
    let decoded = DecodedColorMetadata::backend_converted(meta, ConversionBackend::GStreamerConvert);
    assert_eq!(decoded.conversion.matrix, ConversionChoice::SourceTag(Matrix::Bt601));
    assert_eq!(decoded.conversion.range, ConversionChoice::SourceTag(Range::Limited));
    assert_eq!(decoded.color.primaries, Primaries::Bt601_525);
    assert_eq!(decoded.color.transfer, Transfer::Bt709);
    assert!(decoded.assumptions.none());
}

#[test]
fn bt2020_pq_source_keeps_pq_transfer_metadata() {
    let meta = source(Some("tv"), Some("bt2020nc"), Some("smpte2084"), Some("bt2020"));
    let decoded = DecodedColorMetadata::backend_converted(meta, ConversionBackend::FfmpegSwscale);
    assert_eq!(decoded.conversion.matrix, ConversionChoice::SourceTag(Matrix::Bt2020Ncl));
    assert_eq!(decoded.color.primaries, Primaries::Bt2020);
    assert_eq!(decoded.color.transfer, Transfer::Pq);
    assert_eq!(decoded.color.range, Range::Full);
    // No transfer conversion occurred: the pixels stay PQ-encoded.
    assert!(!decoded.conversion.transfer_applied);
    assert!(!decoded.conversion.primaries_converted);
    assert!(decoded.assumptions.none());
}

#[test]
fn hlg_transfer_metadata_is_preserved() {
    let meta = source(Some("tv"), Some("bt2020nc"), Some("arib-std-b67"), Some("bt2020"));
    let decoded = DecodedColorMetadata::backend_converted(meta, ConversionBackend::GStreamerConvert);
    assert_eq!(decoded.color.transfer, Transfer::Hlg);
    assert_eq!(decoded.color.primaries, Primaries::Bt2020);
    assert!(decoded.assumptions.none());
}

#[test]
fn missing_metadata_defaults_are_explicit_not_silent() {
    let decoded = DecodedColorMetadata::backend_converted(
        SourceColorMetadata::missing(),
        ConversionBackend::FfmpegSwscale,
    );
    assert_eq!(
        decoded.conversion.matrix,
        ConversionChoice::BackendDefault(Matrix::Bt601)
    );
    assert_eq!(
        decoded.conversion.range,
        ConversionChoice::BackendDefault(Range::Limited)
    );
    assert_eq!(decoded.color, ColorInfo::SRGB_FULL);
    assert!(decoded.assumptions.transfer_assumed_srgb);
    assert!(decoded.assumptions.primaries_assumed_rec709);
    assert!(decoded.assumptions.source_metadata_missing);
    assert!(!decoded.assumptions.none());
}

#[test]
fn unspecified_metadata_defaults_are_explicit_not_silent() {
    let meta = source(Some("unknown"), Some("unknown"), Some("unknown"), Some("unknown"));
    let decoded = DecodedColorMetadata::backend_converted(meta, ConversionBackend::GStreamerConvert);
    assert_eq!(
        decoded.conversion.matrix,
        ConversionChoice::BackendDefault(Matrix::Bt601)
    );
    assert_eq!(
        decoded.conversion.range,
        ConversionChoice::BackendDefault(Range::Limited)
    );
    assert_eq!(decoded.color, ColorInfo::SRGB_FULL);
    assert!(decoded.assumptions.transfer_assumed_srgb);
    assert!(decoded.assumptions.primaries_assumed_rec709);
    // The probe did report tags (as unknown), so this is not "no probe data".
    assert!(!decoded.assumptions.source_metadata_missing);
}

#[test]
fn unsupported_values_are_preserved_and_not_mapped_to_supported_ones() {
    let meta = source(
        Some("tv"),
        Some("smpte240m"),
        Some("smpte428"),
        Some("film"),
    );
    let decoded = DecodedColorMetadata::backend_converted(meta, ConversionBackend::FfmpegSwscale);
    assert_eq!(
        decoded.source.matrix,
        Tagged::Unsupported("smpte240m".to_string())
    );
    assert_eq!(
        decoded.source.transfer,
        Tagged::Unsupported("smpte428".to_string())
    );
    assert_eq!(
        decoded.source.primaries,
        Tagged::Unsupported("film".to_string())
    );
    // Range was supported and explicit.
    assert_eq!(decoded.conversion.range, ConversionChoice::SourceTag(Range::Limited));
    // The matrix fallback for an unsupported tag was not measured.
    assert_eq!(decoded.conversion.matrix, ConversionChoice::Unverified);
    // Unsupported transfer/primaries fall back with explicit flags.
    assert_eq!(decoded.color.transfer, Transfer::Srgb);
    assert_eq!(decoded.color.primaries, Primaries::Bt709);
    assert!(decoded.assumptions.transfer_assumed_srgb);
    assert!(decoded.assumptions.primaries_assumed_rec709);
    assert!(!decoded.assumptions.source_metadata_missing);
}

#[test]
fn transport_default_and_still_image_mark_assumptions() {
    for decoded in [
        DecodedColorMetadata::transport_default(),
        DecodedColorMetadata::still_image(),
    ] {
        assert_eq!(decoded.color, ColorInfo::SRGB_FULL);
        assert!(decoded.assumptions.transfer_assumed_srgb);
        assert!(decoded.assumptions.primaries_assumed_rec709);
        assert!(decoded.assumptions.source_metadata_missing);
        assert!(!decoded.assumptions.none());
        assert_eq!(decoded.conversion.matrix, ConversionChoice::Unverified);
        assert_eq!(decoded.conversion.range, ConversionChoice::Unverified);
    }
    assert_eq!(
        DecodedColorMetadata::still_image().conversion.backend,
        ConversionBackend::StillImage
    );
    assert_eq!(DecodedColorMetadata::default(), DecodedColorMetadata::transport_default());
}

#[test]
fn metadata_serializes_and_roundtrips() {
    let meta = source(Some("tv"), Some("bt2020nc"), Some("smpte2084"), Some("bt2020"));
    let decoded = DecodedColorMetadata::backend_converted(meta, ConversionBackend::FfmpegSwscale);
    let json = serde_json::to_string(&decoded).expect("serialize");
    let back: DecodedColorMetadata = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, decoded);
}
