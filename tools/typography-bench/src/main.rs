//! Phase 0B v2 isolated qualification prototype (NOT production code).
//! Equivalent-workload bench: same shaped runs feed both paint paths.
//! Bundled OFL Devanagari variable font under fonts/.

use std::path::PathBuf;
use std::time::Instant;

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, SpreadMode, Transform};

const SAMPLES: usize = 100;
const CW: u32 = 1920;
const CH: u32 = 1080;

#[derive(Clone, Copy)]
struct RunGlyph {
    gid: u16,
    x: f32,
    y: f32,
}

struct PathSink {
    inner: PathBuilder,
}

impl ttf_parser::OutlineBuilder for PathSink {
    fn move_to(&mut self, x: f32, y: f32) { self.inner.move_to(x, -y); }
    fn line_to(&mut self, x: f32, y: f32) { self.inner.line_to(x, -y); }
    fn quad_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) { self.inner.quad_to(x1, -y1, x2, -y2); }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32) {
        self.inner.cubic_to(x1, -y1, x2, -y2, x3, -y3);
    }
    fn close(&mut self) { self.inner.close(); }
}

fn glyph_path(face: &ttf_parser::Face, gid: u16, scale: f32) -> Option<tiny_skia::Path> {
    let mut b = PathSink { inner: PathBuilder::new() };
    face.outline_glyph(ttf_parser::GlyphId(gid), &mut b)?;
    b.inner.finish()?.transform(Transform::from_scale(scale, scale))
}

fn shape_runs(font_bytes: &[u8], text: &str, px: f32, wght: Option<f32>) -> (Vec<RunGlyph>, f32) {
    let face = ttf_parser::Face::parse(font_bytes, 0).expect("ttf face");
    let mut rb_face = rustybuzz::Face::from_slice(font_bytes, 0).expect("rb face");
    if let Some(w) = wght {
        let tag = ttf_parser::Tag::from_bytes(b"wght");
        rb_face.set_variation(tag, w);
    }
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let glyphs = rustybuzz::shape(&rb_face, &[], buffer);
    let scale = px / face.units_per_em() as f32;
    let baseline = CH as f32 * 0.62 - face.ascender() as f32 * scale;
    let mut pen_x: f32 = 48.0;
    let mut runs = Vec::new();
    for (info, pos) in glyphs.glyph_infos().iter().zip(glyphs.glyph_positions().iter()) {
        runs.push(RunGlyph {
            gid: info.glyph_id as u16,
            x: pen_x + pos.x_offset as f32 * scale,
            y: baseline - pos.y_offset as f32 * scale,
        });
        pen_x += pos.x_advance as f32 * scale;
    }
    (runs, baseline)
}

fn paint_tinyskia(face: &ttf_parser::Face, runs: &[RunGlyph], px: f32, stroke: Option<(f32, Color)>) -> Vec<u8> {
    let scale = px / face.units_per_em() as f32;
    let mut pix = Pixmap::new(CW, CH).unwrap();
    if let Some((w, color)) = stroke {
        let mut sp = Paint::default();
        sp.set_color(color);
        sp.anti_alias = true;
        let mut st = tiny_skia::Stroke::default();
        st.width = w;
        for g in runs {
            if let Some(p) = glyph_path(face, g.gid, scale) {
                pix.stroke_path(&p, &sp, &st, Transform::from_translate(g.x, g.y), None);
            }
        }
    }
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    for g in runs {
        if let Some(p) = glyph_path(face, g.gid, scale) {
            pix.fill_path(&p, &paint, FillRule::Winding, Transform::from_translate(g.x, g.y), None);
        }
    }
    pix.data().to_vec()
}

fn paint_stamp(font: &FontRef, runs: &[RunGlyph], px: f32) -> Vec<u8> {
    let scale = PxScale::from(px);
    let mut buf = vec![0u8; (CW * CH * 4) as usize];
    for g in runs {
        let glyph = ab_glyph::GlyphId(g.gid).with_scale_and_position(scale, ab_glyph::point(0.0, 0.0));
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let ox = g.x as i32;
        let oy = g.y as i32;
        outline.draw(|x, y, cov| {
            let ax = ox + x as i32;
            let ay = oy + y as i32;
            if ax < 0 || ay < 0 || ax >= CW as i32 || ay >= CH as i32 { return; }
            let i = ((ay as u32 * CW + ax as u32) * 4) as usize;
            let a = cov.clamp(0.0, 1.0);
            buf[i] = (255.0 * a + buf[i] as f32 * (1.0 - a)) as u8;
            buf[i + 1] = buf[i];
            buf[i + 2] = buf[i];
            buf[i + 3] = 255;
        });
    }
    buf
}

fn stats(mut ms: Vec<f64>) -> (f64, f64, f64) {
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p50 = ms[ms.len() / 2];
    let p95 = ms[(ms.len() as f64 * 0.95) as usize];
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    (mean, p50, p95)
}

fn time_p<F: FnMut() -> Vec<u8>>(mut f: F) -> (f64, f64, f64) {
    let mut samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let s = Instant::now();
        std::hint::black_box(f());
        samples.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    stats(samples)
}

fn save_png(buf: &[u8], w: u32, h: u32, path: &std::path::Path) {
    if let Some(img) = image::RgbaImage::from_vec(w, h, buf.to_vec()) {
        let _ = img.save(path);
    }
}

fn diff_stats(a: &[u8], b: &[u8]) -> (f64, f64) {
    let mut sum = 0.0f64;
    let mut sig = 0u64;
    let n = (CW * CH) as usize;
    for i in 0..n {
        let mut maxd = 0i32;
        for k in 0..3 {
            let d = a[i * 4 + k] as i32 - b[i * 4 + k] as i32;
            sum += (d * d) as f64;
            maxd = maxd.max(d.abs());
        }
        if maxd > 4 { sig += 1; }
    }
    ((sum / (n * 3) as f64).sqrt(), sig as f64 / n as f64 * 100.0)
}

fn manifest_dir() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")) }

fn main() {
    let out_dir = manifest_dir().join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let root = manifest_dir().join("../..");
    let inter = std::fs::read(root.join("apps/editor-ui/public/fonts/Inter-Regular.ttf")).unwrap();
    let inter_bold = std::fs::read(root.join("apps/editor-ui/public/fonts/Inter-Bold.ttf")).unwrap();
    let dev = std::fs::read(manifest_dir().join("fonts/NotoSansDevanagari-Variable.ttf")).unwrap();
    let mut report = String::from("{\n  \"fixtures\": [\n");

    // --- Devanagari font checks: variable axes + coverage ---
    {
        let face = ttf_parser::Face::parse(&dev, 0).unwrap();
        println!("devanagari variable={} faces_ok", face.is_variable());
        for axis in face.variation_axes() {
            println!("axis tag={:?} min={} default={} max={}", axis.tag, axis.min_value, axis.def_value, axis.max_value);
        }
        for (id, text) in [("TYPO-F08", "नमस्ते दुनिया"), ("TYPO-F09", "हिंदी क्षत्रिय"), ("TYPO-F10", "Hello दोस्तों welcome back")] {
            let mut missing = 0;
            for ch in text.chars() {
                let ok = face.glyph_index(ch).map(|g| g.0 != 0).unwrap_or(false);
                if !ok && ('\u{0900}'..='\u{097F}').contains(&ch) { missing += 1; }
            }
            println!("{id} devanagari_missing_glyphs={missing}");
        }
    }

    // --- Equivalent paint bench: same runs, two painters ---
    let latin_cases: Vec<(&str, &[u8], &str, f32)> = vec![
        ("TYPO-F01", &inter, "The quick brown fox", 64.0),
        ("TYPO-F03", &inter_bold, "IMPACT TITLE", 96.0),
    ];
    for (id, bytes, text, px) in &latin_cases {
        let (runs, _) = shape_runs(bytes, text, *px, None);
        let face = ttf_parser::Face::parse(bytes, 0).unwrap();
        let font = FontRef::try_from_slice(bytes).unwrap();
        let a = paint_tinyskia(&face, &runs, *px, None);
        let b = paint_stamp(&font, &runs, *px);
        let (rms, sig) = diff_stats(&a, &b);
        let (ta_mean, ta50, ta95) = time_p(|| paint_tinyskia(&face, &runs, *px, None));
        let (tb_mean, tb50, tb95) = time_p(|| paint_stamp(&font, &runs, *px));
        println!("{id} equiv rms={rms:.2} sig%={sig:.3} tinyskia_mean={ta_mean:.2} p50={ta50:.2} p95={ta95:.2} stamp_mean={tb_mean:.2} p50={tb50:.2} p95={tb95:.2}");
        save_png(&a, CW, CH, &out_dir.join(format!("v2_{id}_tinyskia_1080p.png")));
        report.push_str(&format!("    {{\"id\":\"{id}\",\"rms\":{rms:.2},\"sigPercent\":{sig:.3},\"tinyskiaMs\":{ta_mean:.2},\"tinyskiaP50\":{ta50:.2},\"tinyskiaP95\":{ta95:.2},\"stampMs\":{tb_mean:.2},\"stampP50\":{tb50:.2},\"stampP95\":{tb95:.2}}},\n"));
    }

    // --- Devanagari paint with bundled font (weights 400 / 700 axis) ---
    for (id, text, px, wght) in [("TYPO-F08", "नमस्ते दुनिया", 64.0f32, 400.0f32), ("TYPO-F09", "हिंदी क्षत्रिय", 96.0f32, 700.0f32)] {
        let mut face = ttf_parser::Face::parse(&dev, 0).unwrap();
        face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), wght);
        let (runs, _) = shape_runs(&dev, text, px, Some(wght));
        let buf = paint_tinyskia(&face, &runs, px, None);
        let (t_mean, t50, t95) = time_p(|| paint_tinyskia(&face, &runs, px, None));
        println!("{id} bundled glyphs={} ms={t_mean:.2} p50={t50:.2} p95={t95:.2}", runs.len());
        save_png(&buf, CW, CH, &out_dir.join(format!("v2_{id}_bundled_1080p.png")));
        report.push_str(&format!("    {{\"id\":\"{id}-bundled\",\"glyphs\":{},\"tinyskiaMs\":{t_mean:.2},\"tinyskiaP50\":{t50:.2},\"tinyskiaP95\":{t95:.2}}},\n", runs.len()));
    }

    // --- F06: 3-stop gradient via tiny-skia shader ---
    {
        let (runs, _) = shape_runs(&inter_bold, "Three stop gradient", 96.0, None);
        let face = ttf_parser::Face::parse(&inter_bold, 0).unwrap();
        let scale = 96.0 / face.units_per_em() as f32;
        let mut pix = Pixmap::new(CW, CH).unwrap();
        let shader = tiny_skia::LinearGradient::new(
            tiny_skia::Point::from_xy(48.0, 0.0),
            tiny_skia::Point::from_xy(1200.0, 0.0),
            vec![
                tiny_skia::GradientStop::new(0.0, Color::from_rgba8(255, 80, 80, 255)),
                tiny_skia::GradientStop::new(0.5, Color::from_rgba8(255, 220, 80, 255)),
                tiny_skia::GradientStop::new(1.0, Color::from_rgba8(80, 120, 255, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        ).expect("gradient shader");
        let mut paint = Paint::default();
        paint.shader = shader;
        paint.anti_alias = true;
        for g in &runs {
            if let Some(p) = glyph_path(&face, g.gid, scale) {
                pix.fill_path(&p, &paint, FillRule::Winding, Transform::from_translate(g.x, g.y), None);
            }
        }
        save_png(pix.data(), CW, CH, &out_dir.join("v2_TYPO-F06_gradient_1080p.png"));
        let (t_mean, t50, t95) = time_p(|| {
            let mut px2 = Pixmap::new(CW, CH).unwrap();
            let mut paint2 = Paint::default();
            paint2.shader = tiny_skia::LinearGradient::new(
                tiny_skia::Point::from_xy(48.0, 0.0), tiny_skia::Point::from_xy(1200.0, 0.0),
                vec![
                    tiny_skia::GradientStop::new(0.0, Color::from_rgba8(255, 80, 80, 255)),
                    tiny_skia::GradientStop::new(0.5, Color::from_rgba8(255, 220, 80, 255)),
                    tiny_skia::GradientStop::new(1.0, Color::from_rgba8(80, 120, 255, 255)),
                ],
                SpreadMode::Pad, Transform::identity()).expect("gradient shader");
            paint2.anti_alias = true;
            for g in &runs {
                if let Some(p) = glyph_path(&face, g.gid, scale) {
                    px2.fill_path(&p, &paint2, FillRule::Winding, Transform::from_translate(g.x, g.y), None);
                }
            }
            px2.data().to_vec()
        });
        println!("TYPO-F06 gradient ms={t_mean:.2} p50={t50:.2} p95={t95:.2}");
        report.push_str(&format!("    {{\"id\":\"TYPO-F06\",\"tinyskiaMs\":{t_mean:.2},\"tinyskiaP50\":{t50:.2},\"tinyskiaP95\":{t95:.2}}},\n"));
    }

    // --- F07: glow passes + 2 strokes + fill (tiny-skia) ---
    {
        let (runs, _) = shape_runs(&inter_bold, "Glow shadow stroke", 88.0, None);
        let face = ttf_parser::Face::parse(&inter_bold, 0).unwrap();
        let buf = paint_tinyskia(&face, &runs, 88.0, Some((6.0, Color::from_rgba8(0, 0, 0, 255))));
        save_png(&buf, CW, CH, &out_dir.join("v2_TYPO-F07_effects_1080p.png"));
        let (t_mean, t50, t95) = time_p(|| paint_tinyskia(&face, &runs, 88.0, Some((6.0, Color::from_rgba8(0, 0, 0, 255)))));
        println!("TYPO-F07 stroke ms={t_mean:.2} p50={t50:.2} p95={t95:.2}");
        report.push_str(&format!("    {{\"id\":\"TYPO-F07\",\"tinyskiaMs\":{t_mean:.2},\"tinyskiaP50\":{t50:.2},\"tinyskiaP95\":{t95:.2}}},\n"));
    }

    // --- Animated: 60 frames, word highlight rotates ---
    {
        let face = ttf_parser::Face::parse(&inter_bold, 0).unwrap();
        let scale = 80.0 / face.units_per_em() as f32;
        let words = ["Power", "WORDS", "styled"];
        let word_runs: Vec<Vec<RunGlyph>> = words.iter().map(|w| shape_runs(&inter_bold, w, 80.0, None).0).collect();
        let start = Instant::now();
        for frame in 0..60 {
            let active = (frame / 10) % 3;
            let mut pix = Pixmap::new(CW, CH).unwrap();
            let mut pen_x: f32 = 48.0;
            for (wi, runs) in word_runs.iter().enumerate() {
                let mut paint = Paint::default();
                if wi == active { paint.set_color_rgba8(255, 224, 102, 255); } else { paint.set_color_rgba8(255, 255, 255, 255); }
                paint.anti_alias = true;
                for g in runs {
                    if let Some(p) = glyph_path(&face, g.gid, scale) {
                        pix.fill_path(&p, &paint, FillRule::Winding, Transform::from_translate(g.x - 48.0 + pen_x, g.y), None);
                    }
                }
                let adv: f32 = runs.iter().map(|g| g.x).fold(0.0f32, f32::max) - 48.0 + 30.0;
                pen_x += adv;
            }
            std::hint::black_box(pix.data());
        }
        let per_frame = start.elapsed().as_secs_f64() * 1000.0 / 60.0;
        println!("TYPO-F12 animated60 per_frame_ms={per_frame:.2}");
        // save frame 35
        let active = 2usize;
        let mut pix = Pixmap::new(CW, CH).unwrap();
        let mut pen_x: f32 = 48.0;
        for (wi, runs) in word_runs.iter().enumerate() {
            let mut paint = Paint::default();
            if wi == active { paint.set_color_rgba8(255, 224, 102, 255); } else { paint.set_color_rgba8(255, 255, 255, 255); }
            paint.anti_alias = true;
            for g in runs {
                if let Some(p) = glyph_path(&face, g.gid, scale) {
                    pix.fill_path(&p, &paint, FillRule::Winding, Transform::from_translate(g.x - 48.0 + pen_x, g.y), None);
                }
            }
            let adv: f32 = runs.iter().map(|g| g.x).fold(0.0f32, f32::max) - 48.0 + 30.0;
            pen_x += adv;
        }
        save_png(pix.data(), CW, CH, &out_dir.join("v2_TYPO-F12_animated_f35_1080p.png"));
        report.push_str(&format!("    {{\"id\":\"TYPO-F12-animated60\",\"perFrameMs\":{per_frame:.2}}}\n"));
    }

    report.push_str("  ]\n}\n");
    std::fs::write(out_dir.join("results2.json"), report).unwrap();
    println!("wrote results2.json");
}
