//! Bit-depth preservation probe for the real `StreamingVideoProvider`.
//!
//! Format acceptance is not format correctness: a 10-bit file that opens is
//! not evidence that the 10 bits survived. This probe decodes the same file
//! twice through the production provider:
//!
//!   - the legacy 8-bit transport (`get_frame`, RGBA8 by contract), and
//!   - the precision-aware path (`get_canonical_frame`), which for >8-bit
//!     sources uses the provider's persistent 16-bit canonical session.
//!
//! It then counts distinct sample values per channel. A lossless 10-bit ramp
//! has ~1024 distinct luma levels; if the pipeline silently reduced it to
//! 8 bits, at most 256 can remain. That is the oracle - no threshold is
//! adjusted to make a result pass.
//!
//! Usage:
//!   cargo run -p ner-decoder --example bitdepth_probe -- \
//!       --media <file> [--expect-min-levels N] [--out DIR] [--run-id ID] \
//!       [--commit SHA]
//!
//! Exit code 1 when the canonical path yields fewer distinct levels than
//! `--expect-min-levels` (default 1) or a decode fails.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use ner_decoder::{CanonicalFrame, FrameProvider, PixelFormat, StreamingVideoProvider};

fn count_levels(frame: &CanonicalFrame) -> (usize, usize, u32) {
    let fmt = frame.descriptor.format;
    let bpc = fmt.bits_per_component();
    let bpp = fmt.bytes_per_pixel() as usize;
    let bgra = matches!(fmt, PixelFormat::Bgra8);
    let (ri, gi, bi) = if bgra {
        (2usize, 1usize, 0usize)
    } else {
        (0usize, 1usize, 2usize)
    };
    let mut greens: HashSet<u32> = HashSet::new();
    let mut triples: HashSet<(u32, u32, u32)> = HashSet::new();
    let stride = frame.descriptor.stride as usize;
    let w = frame.width() as usize;
    let h = frame.height() as usize;
    for y in 0..h {
        let row = y * stride;
        for x in 0..w {
            let p = row + x * bpp;
            if bpc == 8 {
                let (r, g, b) = (
                    frame.data[p + ri] as u32,
                    frame.data[p + gi] as u32,
                    frame.data[p + bi] as u32,
                );
                greens.insert(g);
                triples.insert((r, g, b));
            } else {
                let rd = |i: usize| {
                    u16::from_le_bytes([frame.data[p + i * 2], frame.data[p + i * 2 + 1]]) as u32
                };
                let (r, g, b) = (rd(ri), rd(gi), rd(bi));
                greens.insert(g);
                triples.insert((r, g, b));
            }
        }
    }
    (greens.len(), triples.len(), bpc)
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let mut media: Option<PathBuf> = None;
    let mut expect_min: usize = 1;
    let mut out: Option<PathBuf> = None;
    let mut run_id = String::from("BITDEPTH-01");
    let mut commit = String::from("unknown");
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--media" => {
                i += 1;
                media = argv.get(i).map(PathBuf::from);
            }
            "--expect-min-levels" => {
                i += 1;
                expect_min = argv.get(i).and_then(|v| v.parse().ok()).unwrap_or(1);
            }
            "--out" => {
                i += 1;
                out = argv.get(i).map(PathBuf::from);
            }
            "--run-id" => {
                i += 1;
                run_id = argv.get(i).cloned().unwrap_or_default();
            }
            "--commit" => {
                i += 1;
                commit = argv.get(i).cloned().unwrap_or_default();
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }
    let Some(media) = media else {
        eprintln!("--media is required");
        std::process::exit(2);
    };

    let provider = match StreamingVideoProvider::open_blocking_with_timeout(
        &media,
        Duration::from_secs(30),
    ) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("open failed: {e}");
            std::process::exit(1);
        }
    };
    let duration = provider.duration_ms();
    let times = [0.0f64, (duration / 2.0).max(0.0), (duration - 1.0).max(0.0)];

    println!("=== bitdepth_probe (real StreamingVideoProvider) ===");
    println!(
        "run_id={run_id} media={} dims={}x{} fps={:.3} dur={duration:.1}ms expect_min_levels={expect_min}",
        media.display(),
        provider.dimensions().0,
        provider.dimensions().1,
        provider.fps()
    );

    let mut records = Vec::new();
    let mut worst_levels = usize::MAX;
    let mut errors = 0usize;
    for t in times {
        let canon = provider.get_canonical_frame(t);
        let legacy = provider.get_frame(t);
        match (canon, legacy) {
            (Ok(c), Ok(l)) => {
                let (green, triples, bpc) = count_levels(&c);
                let (lgreen, ltriples, lbpc) = count_levels(&{
                    // Wrap the legacy RGBA8 frame in a descriptor for counting.
                    CanonicalFrame::new(
                        ner_decoder::FrameDescriptor::tight(
                            l.width,
                            l.height,
                            PixelFormat::Rgba8,
                            ner_decoder::AlphaMode::Straight,
                            ner_decoder::ColorInfo::SRGB_FULL,
                        )
                        .expect("legacy descriptor"),
                        l.data.clone(),
                    )
                    .expect("legacy canonical wrapper")
                });
                worst_levels = worst_levels.min(green);
                println!(
                    "t={t:.1}ms canonical: format={:?} bpc={bpc} distinct_green={green} distinct_rgb={triples} source_color={:?}",
                    c.descriptor.format, c.descriptor.source_color
                );
                println!(
                    "t={t:.1}ms legacy8   : format=Rgba8 bpc={lbpc} distinct_green={lgreen} distinct_rgb={ltriples}"
                );
                records.push(serde_json::json!({
                    "time_ms": t,
                    "canonical": { "format": format!("{:?}", c.descriptor.format), "bits_per_component": bpc, "distinct_green": green, "distinct_rgb": triples, "source_color": format!("{:?}", c.descriptor.source_color) },
                    "legacy8": { "distinct_green": lgreen, "distinct_rgb": ltriples },
                }));
            }
            (e, _) => {
                errors += 1;
                println!("t={t:.1}ms canonical decode FAILED: {e:?}");
            }
        }
    }

    let outcome = if errors > 0 || worst_levels < expect_min {
        "FAIL"
    } else {
        "PASS"
    };
    println!(
        "worst_canonical_distinct_green={worst_levels} errors={errors} outcome: {outcome}"
    );

    if let Some(out) = &out {
        let dir = out.join(&run_id);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            eprintln!("cannot create evidence dir {}: {e}", dir.display());
            std::process::exit(1);
        }
        let summary = serde_json::json!({
            "run_id": run_id,
            "dimension": "media-bit-depth",
            "media": media.display().to_string(),
            "media_bytes": std::fs::metadata(&media).map(|m| m.len()).unwrap_or(0),
            "commit": commit,
            "expect_min_levels": expect_min,
            "worst_canonical_distinct_green": worst_levels,
            "errors": errors,
            "records": records,
            "outcome": outcome,
        });
        let path = dir.join("summary.json");
        if let Err(e) = std::fs::write(&path, serde_json::to_string_pretty(&summary).unwrap_or_default()) {
            eprintln!("cannot write {}: {e}", path.display());
            std::process::exit(1);
        }
        println!("evidence: {}", dir.display());
    }

    if outcome == "PASS" {
        std::process::exit(0);
    } else {
        std::process::exit(1);
    }
}
