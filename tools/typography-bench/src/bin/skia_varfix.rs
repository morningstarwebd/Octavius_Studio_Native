//! Phase 0F variable-font correctness bench (isolated, NOT production code).
//! Compares Skia path paint (gvar instance-correct) vs TextBlob default
//! instance vs TextBlob with clone_with_arguments wght=700 typeface.

use std::path::PathBuf;
use std::time::Instant;

use skia_safe::{Color4f, EncodedImageFormat, Font, Paint, PathBuilder, Point, Surface};

const CW: i32 = 1920;
const CH: i32 = 1080;

#[derive(Clone, Copy)]
struct RunGlyph { gid: u16, x: f32, y: f32 }

fn shape_runs(font_bytes: &[u8], text: &str, px: f32, wght: Option<f32>) -> Vec<RunGlyph> {
    let face = ttf_parser::Face::parse(font_bytes, 0).expect("ttf face");
    let mut rb_face = rustybuzz::Face::from_slice(font_bytes, 0).expect("rb face");
    if let Some(w) = wght { rb_face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), w); }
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
    runs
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
            self.b.cubic_to(Point::new(x1 * self.scale, -y1 * self.scale), Point::new(x2 * self.scale, -y2 * self.scale), Point::new(x3 * self.scale, -y3 * self.scale));
        }
        fn close(&mut self) { self.b.close(); }
    }
    let mut sink = Sink { b: PathBuilder::new(), scale };
    face.outline_glyph(ttf_parser::GlyphId(gid), &mut sink)?;
    Some(sink.b.detach())
}

fn white() -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    p
}

fn paths_image(face: &ttf_parser::Face, runs: &[RunGlyph], px: f32) -> skia_safe::Image {
    let scale = px / face.units_per_em() as f32;
    let mut surface = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
    {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        let paint = white();
        for g in runs {
            if let Some(p) = glyph_path(face, g.gid, scale) {
                canvas.save();
                canvas.translate(Point::new(g.x, g.y));
                canvas.draw_path(&p, &paint);
                canvas.restore();
            }
        }
    }
    surface.image_snapshot()
}

fn blob_image(font: &Font, runs: &[RunGlyph]) -> skia_safe::Image {
    let mut builder = skia_safe::TextBlobBuilder::new();
    {
        let (glyphs, positions) = builder.alloc_run_pos(font, runs.len(), None);
        for (i, g) in runs.iter().enumerate() {
            glyphs[i] = g.gid;
            positions[i] = Point::new(g.x, g.y);
        }
    }
    let blob = builder.make().expect("blob");
    let mut surface = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
    {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &white());
    }
    surface.image_snapshot()
}

fn png_bytes(img: &skia_safe::Image) -> Vec<u8> {
    img.encode_to_data(EncodedImageFormat::PNG).map(|d| d.as_bytes().to_vec()).unwrap_or_default()
}

fn diff_png(a: &[u8], b: &[u8]) -> (f64, f64) {
    let ia = image::load_from_memory(a).unwrap().to_rgba8();
    let ib = image::load_from_memory(b).unwrap().to_rgba8();
    let ra = ia.as_raw();
    let rb = ib.as_raw();
    let (mut sum, mut sig) = (0.0f64, 0u64);
    let n = (CW * CH) as usize;
    for i in 0..n {
        let mut maxd = 0i32;
        for k in 0..3 {
            let d = ra[i * 4 + k] as i32 - rb[i * 4 + k] as i32;
            sum += (d * d) as f64;
            maxd = maxd.max(d.abs());
        }
        if maxd > 4 { sig += 1; }
    }
    ((sum / (n * 3) as f64).sqrt(), sig as f64 / n as f64 * 100.0)
}

fn time_p<F: FnMut() -> Vec<u8>>(mut f: F, n: usize) -> (f64, f64, f64) {
    let mut ms = Vec::with_capacity(n);
    for _ in 0..n {
        let s = Instant::now();
        std::hint::black_box(f());
        ms.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (ms.iter().sum::<f64>() / n as f64, ms[n / 2], ms[(n as f64 * 0.95) as usize])
}

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out_dir = manifest.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let dev_path = manifest.join("fonts/NotoSansDevanagari-Variable.ttf");
    let dev = std::fs::read(&dev_path).unwrap();
    let text = "हिंदी क्षत्रिय";
    let px = 96.0f32;
    let runs = shape_runs(&dev, text, px, Some(700.0));

    // P1: path paint with gvar instance applied (reference truth).
    let mut face700 = ttf_parser::Face::parse(&dev, 0).unwrap();
    face700.set_variation(ttf_parser::Tag::from_bytes(b"wght"), 700.0);
    let img_paths = paths_image(&face700, &runs, px);
    let png_paths = png_bytes(&img_paths);
    std::fs::write(out_dir.join("varfix_P1_paths_w700.png"), &png_paths).unwrap();

    // Typefaces via FontMgr.
    let data = skia_safe::Data::from_filename(&dev_path).expect("font data");
    let mgr = skia_safe::FontMgr::new();
    let tf_default = mgr.new_from_data(data.clone(), 0).expect("default typeface");

    // P2: blob default instance (0E defect).
    let font_default = Font::from_typeface(&tf_default, px);
    let img_blob_default = blob_image(&font_default, &runs);
    let png_blob_default = png_bytes(&img_blob_default);
    std::fs::write(out_dir.join("varfix_P2_blob_default.png"), &png_blob_default).unwrap();
    let (rms2, sig2) = diff_png(&png_paths, &png_blob_default);

    // P3: blob with variation-cloned typeface at wght=700.
    let coords = [skia_safe::font_arguments::variation_position::Coordinate {
        axis: skia_safe::font_arguments::variation_position::Coordinate::wght,
        value: 700.0,
    }];
    let position = skia_safe::font_arguments::VariationPosition { coordinates: &coords };
    let args = skia_safe::FontArguments::new().set_variation_design_position(position);
    let tf700 = tf_default.clone_with_arguments(&args).expect("wght700 typeface clone");
    let font700 = Font::from_typeface(&tf700, px);
    let img_blob700 = blob_image(&font700, &runs);
    let png_blob700 = png_bytes(&img_blob700);
    std::fs::write(out_dir.join("varfix_P3_blob_w700.png"), &png_blob700).unwrap();
    let (rms3, sig3) = diff_png(&png_paths, &png_blob700);

    println!("P2 blob-default vs P1 paths: rms={rms2:.2} sig%={sig2:.3}");
    println!("P3 blob-w700 vs P1 paths: rms={rms3:.2} sig%={sig3:.3}");

    let (m1, p1_50, p1_95) = time_p(|| { let _img = paths_image(&face700, &runs, px); vec![0u8; 1] }, 50);
    let (m2, p2_50, p2_95) = time_p(|| { let _img = blob_image(&font_default, &runs); vec![0u8; 1] }, 50);
    let (m3, p3_50, p3_95) = time_p(|| { let _img = blob_image(&font700, &runs); vec![0u8; 1] }, 50);
    println!("P1 paths mean={m1:.2} p50={p1_50:.2} p95={p1_95:.2}");
    println!("P2 blob mean={m2:.2} p50={p2_50:.2} p95={p2_95:.2}");
    println!("P3 blob700 mean={m3:.2} p50={p3_50:.2} p95={p3_95:.2}");

    let report = format!(
        "{{\n  \"P2_blob_default_vs_paths\": {{\"rms\": {rms2:.2}, \"sigPercent\": {sig2:.3}}},\n  \"P3_blob_w700_vs_paths\": {{\"rms\": {rms3:.2}, \"sigPercent\": {sig3:.3}}},\n  \"P1_paths\": {{\"ms\": {m1:.2}, \"p50\": {p1_50:.2}, \"p95\": {p1_95:.2}}},\n  \"P2_blob\": {{\"ms\": {m2:.2}, \"p50\": {p2_50:.2}, \"p95\": {p2_95:.2}}},\n  \"P3_blob700\": {{\"ms\": {m3:.2}, \"p50\": {p3_50:.2}, \"p95\": {p3_95:.2}}}\n}}\n"
    );
    std::fs::write(out_dir.join("results_varfix.json"), report).unwrap();
    println!("wrote results_varfix.json");
}
