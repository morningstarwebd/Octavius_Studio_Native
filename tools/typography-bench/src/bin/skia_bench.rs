//! Phase 0B Skia paint-backend bench (isolated, NOT production code).
//! Same rustybuzz-shaped runs and ttf-parser outlines as the tiny-skia bench.

use std::path::PathBuf;
use std::time::Instant;

use skia_safe::{Color4f, EncodedImageFormat, Paint, PaintStyle, PathBuilder, Point, Shader, Surface, TileMode};

const SAMPLES: usize = 100;
const CW: i32 = 1920;
const CH: i32 = 1080;

#[derive(Clone, Copy)]
struct RunGlyph { gid: u16, x: f32, y: f32 }

fn shape_runs(font_bytes: &[u8], text: &str, px: f32, wght: Option<f32>) -> (Vec<RunGlyph>, f32) {
    let face = ttf_parser::Face::parse(font_bytes, 0).expect("ttf face");
    let mut rb_face = rustybuzz::Face::from_slice(font_bytes, 0).expect("rb face");
    if let Some(w) = wght {
        rb_face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), w);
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

fn glyph_path(face: &ttf_parser::Face, gid: u16, scale: f32) -> Option<skia_safe::Path> {
    struct Sink { b: PathBuilder, scale: f32 }
    impl ttf_parser::OutlineBuilder for Sink {
        fn move_to(&mut self, x: f32, y: f32) { self.b.move_to(Point::new(x * self.scale, -y * self.scale)); }
        fn line_to(&mut self, x: f32, y: f32) { self.b.line_to(Point::new(x * self.scale, -y * self.scale)); }
        fn quad_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) {
            self.b.quad_to(Point::new(x1 * self.scale, -y1 * self.scale), Point::new(x2 * self.scale, -y2 * self.scale));
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32) {
            self.b.cubic_to(
                Point::new(x1 * self.scale, -y1 * self.scale),
                Point::new(x2 * self.scale, -y2 * self.scale),
                Point::new(x3 * self.scale, -y3 * self.scale),
            );
        }
        fn close(&mut self) { self.b.close(); }
    }
    let mut sink = Sink { b: PathBuilder::new(), scale };
    face.outline_glyph(ttf_parser::GlyphId(gid), &mut sink)?;
    Some(sink.b.detach())
}

fn white_paint() -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    p
}

fn paint_runs(canvas: &skia_safe::Canvas, face: &ttf_parser::Face, runs: &[RunGlyph], px: f32, stroke: Option<f32>, fill: &Paint) {
    let scale = px / face.units_per_em() as f32;
    if let Some(w) = stroke {
        let mut sp = Paint::default();
        sp.set_anti_alias(true);
        sp.set_color4f(Color4f::new(0.0, 0.0, 0.0, 1.0), None);
        sp.set_style(PaintStyle::Stroke);
        sp.set_stroke_width(w);
        for g in runs {
            if let Some(p) = glyph_path(face, g.gid, scale) {
                canvas.save();
                canvas.translate(Point::new(g.x, g.y));
                canvas.draw_path(&p, &sp);
                canvas.restore();
            }
        }
    }
    for g in runs {
        if let Some(p) = glyph_path(face, g.gid, scale) {
            canvas.save();
            canvas.translate(Point::new(g.x, g.y));
            canvas.draw_path(&p, fill);
            canvas.restore();
        }
    }
}

fn render_skia(font_bytes: &[u8], text: &str, px: f32, wght: Option<f32>) -> (Vec<u8>, usize) {
    let mut face = ttf_parser::Face::parse(font_bytes, 0).unwrap();
    if let Some(w) = wght { face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), w); }
    let (runs, _) = shape_runs(font_bytes, text, px, wght);
    let mut surface = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
    {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        let paint = white_paint();
        paint_runs(canvas, &face, &runs, px, None, &paint);
    }
    let img = surface.image_snapshot();
    let data = img.encode_to_data(EncodedImageFormat::PNG);
    (data.map(|d| d.as_bytes().to_vec()).unwrap_or_default(), runs.len())
}

fn stats(mut ms: Vec<f64>) -> (f64, f64, f64) {
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    (mean, ms[ms.len() / 2], ms[(ms.len() as f64 * 0.95) as usize])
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

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out_dir = manifest.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let root = manifest.join("../..");
    let inter = std::fs::read(root.join("apps/editor-ui/public/fonts/Inter-Regular.ttf")).unwrap();
    let inter_bold = std::fs::read(root.join("apps/editor-ui/public/fonts/Inter-Bold.ttf")).unwrap();
    let dev = std::fs::read(manifest.join("fonts/NotoSansDevanagari-Variable.ttf")).unwrap();
    let mut report = String::from("{\n  \"fixtures\": [\n");

    let cases: Vec<(&str, &[u8], &str, f32, Option<f32>)> = vec![
        ("TYPO-F01", &inter, "The quick brown fox", 64.0, None),
        ("TYPO-F03", &inter_bold, "IMPACT TITLE", 96.0, None),
        ("TYPO-F09", &dev, "हिंदी क्षत्रिय", 96.0, Some(700.0)),
    ];
    for (id, bytes, text, px, wght) in &cases {
        let (png, ng) = render_skia(bytes, text, *px, *wght);
        std::fs::write(out_dir.join(format!("skia_{id}_1080p.png")), &png).unwrap();
        let (runs_pre, _) = shape_runs(bytes, text, *px, *wght);
        let mut face2 = ttf_parser::Face::parse(bytes, 0).unwrap();
        if let Some(w) = *wght { face2.set_variation(ttf_parser::Tag::from_bytes(b"wght"), w); }
        let (mean, p50, p95) = time_p(|| {
            let mut surface = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
            {
                let canvas = surface.canvas();
                canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
                let paint = white_paint();
                paint_runs(canvas, &face2, &runs_pre, *px, None, &paint);
            }
            let _img = surface.image_snapshot();
            vec![0u8; 1]
        });
        println!("{id} skia glyphs={ng} png_bytes={} mean={mean:.2} p50={p50:.2} p95={p95:.2}", png.len());
        report.push_str(&format!("    {{\"id\":\"{id}\",\"glyphs\":{ng},\"skiaMs\":{mean:.2},\"skiaP50\":{p50:.2},\"skiaP95\":{p95:.2}}},\n"));
    }

    // Gradient fixture via Skia shader.
    {
        let face = ttf_parser::Face::parse(&inter_bold, 0).unwrap();
        let (runs, _) = shape_runs(&inter_bold, "Three stop gradient", 96.0, None);
        let make = |face: &ttf_parser::Face, runs: &[RunGlyph]| -> skia_safe::Image {
            let mut surface = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
            {
                let canvas = surface.canvas();
                canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                let colors = [
                    Color4f::new(1.0, 0.31, 0.31, 1.0),
                    Color4f::new(1.0, 0.86, 0.31, 1.0),
                    Color4f::new(0.31, 0.47, 1.0, 1.0),
                ];
                let shader = Shader::linear_gradient(
                    (Point::new(48.0, 0.0), Point::new(1200.0, 0.0)),
                    colors.as_slice(),
                    Some(&[0.0f32, 0.5, 1.0][..]),
                    TileMode::Clamp,
                    None,
                    None,
                );
                paint.set_shader(shader);
                paint_runs(canvas, face, runs, 96.0, None, &paint);
            }
            surface.image_snapshot()
        };
        let img = make(&face, &runs);
        let png = img.encode_to_data(EncodedImageFormat::PNG).map(|d| d.as_bytes().to_vec()).unwrap_or_default();
        std::fs::write(out_dir.join("skia_TYPO-F06_gradient_1080p.png"), &png).unwrap();
        let runs_c = runs.clone();
        let (mean, p50, p95) = time_p(move || { let _img = make(&face, &runs_c); vec![0u8; 1] });
        println!("TYPO-F06 skia gradient mean={mean:.2} p50={p50:.2} p95={p95:.2}");
        report.push_str(&format!("    {{\"id\":\"TYPO-F06\",\"skiaMs\":{mean:.2},\"skiaP50\":{p50:.2},\"skiaP95\":{p95:.2}}},\n"));
    }

    // Paragraph smoke test: Skia-native shaping for Devanagari.
    {
        let mut collection = skia_safe::textlayout::FontCollection::new();
        collection.set_default_font_manager(skia_safe::FontMgr::default(), None);
        collection.enable_font_fallback();
        let para_style = skia_safe::textlayout::ParagraphStyle::new();
        let mut builder = skia_safe::textlayout::ParagraphBuilder::new(&para_style, collection);
        let mut text_style = skia_safe::textlayout::TextStyle::new();
        text_style.set_font_families(&["Noto Sans Devanagari"]);
        text_style.set_font_size(96.0);
        text_style.set_foreground_paint(&white_paint());
        builder.push_style(&text_style);
        builder.add_text("हिंदी क्षत्रिय");
        let mut paragraph = builder.build();
        paragraph.layout(1400.0);
        let mut surface = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
        {
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            paragraph.paint(canvas, Point::new(48.0, 500.0));
        }
        let png = surface.image_snapshot().encode_to_data(EncodedImageFormat::PNG).map(|d| d.as_bytes().to_vec()).unwrap_or_default();
        std::fs::write(out_dir.join("skia_TYPO-F09_paragraph_1080p.png"), &png).unwrap();
        println!("TYPO-F09 paragraph png_bytes={}", png.len());
    }

    report.push_str("  ]\n}\n");
    std::fs::write(out_dir.join("results_skia.json"), report).unwrap();
    println!("wrote results_skia.json");
}
