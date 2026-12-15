//! Phase 0E Skia integration qualification bench (isolated, NOT production code).
//! A: rustybuzz runs -> Skia paths vs Skia TextBlob (external shaping proof).
//! B: cached vs uncached glyph paths. D: gradient/glow/shadow/4K/animated.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use skia_safe::{Color4f, EncodedImageFormat, Font, ImageFilter, Paint, PaintStyle, PathBuilder, Point, Shader, Surface, TileMode};

const CW: i32 = 1920;
const CH: i32 = 1080;

#[derive(Clone, Copy)]
struct RunGlyph { gid: u16, x: f32, y: f32, adv: f32, xoff: f32, yoff: f32, cluster: u32 }

fn shape_dump(font_bytes: &[u8], text: &str, px: f32, wght: Option<f32>) -> (Vec<RunGlyph>, f32) {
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
            adv: pos.x_advance as f32 * scale,
            xoff: pos.x_offset as f32 * scale,
            yoff: pos.y_offset as f32 * scale,
            cluster: info.cluster as u32,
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
            self.b.cubic_to(Point::new(x1 * self.scale, -y1 * self.scale), Point::new(x2 * self.scale, -y2 * self.scale), Point::new(x3 * self.scale, -y3 * self.scale));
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

fn paint_paths(canvas: &skia_safe::Canvas, face: &ttf_parser::Face, runs: &[RunGlyph], px: f32, fill: &Paint, mut cache: Option<&mut HashMap<(u16, u32), skia_safe::Path>>) -> (usize, usize) {
    let scale = px / face.units_per_em() as f32;
    let mut hits = 0usize;
    let mut misses = 0usize;
    for g in runs {
        let path = match &mut cache {
            Some(c) => {
                let key = (g.gid, px.to_bits());
                if let Some(p) = c.get(&key) { hits += 1; p.clone() } else {
                    misses += 1;
                    let p = glyph_path(face, g.gid, scale).unwrap_or_else(|| skia_safe::Path::new());
                    c.insert(key, p.clone());
                    p
                }
            }
            None => { misses += 1; glyph_path(face, g.gid, scale).unwrap_or_else(|| skia_safe::Path::new()) }
        };
        canvas.save();
        canvas.translate(Point::new(g.x, g.y));
        canvas.draw_path(&path, fill);
        canvas.restore();
    }
    (hits, misses)
}

fn stats(mut ms: Vec<f64>) -> (f64, f64, f64) {
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    (mean, ms[ms.len() / 2], ms[(ms.len() as f64 * 0.95) as usize])
}

fn time_p<F: FnMut() -> Vec<u8>>(mut f: F, n: usize) -> (f64, f64, f64) {
    let mut samples = Vec::with_capacity(n);
    for _ in 0..n {
        let s = Instant::now();
        std::hint::black_box(f());
        samples.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    stats(samples)
}

fn save_img(img: &skia_safe::Image, path: &std::path::Path) {
    if let Some(d) = img.encode_to_data(EncodedImageFormat::PNG) {
        let _ = std::fs::write(path, d.as_bytes());
    }
}

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out_dir = manifest.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let root = manifest.join("../..");
    let inter = std::fs::read(root.join("apps/editor-ui/public/fonts/Inter-Regular.ttf")).unwrap();
    let dev = std::fs::read(manifest.join("fonts/NotoSansDevanagari-Variable.ttf")).unwrap();
    let mut report = String::from("{\n  \"workstreamA\": [\n");

    // ---- A1: dump shaped runs (IDs, advances, offsets, clusters) ----
    for (id, bytes, text, px, wght) in [
        ("TYPO-F01", &inter, "The quick brown fox", 64.0f32, None),
        ("TYPO-F09-400", &dev, "हिंदी क्षत्रिय", 96.0f32, Some(400.0f32)),
        ("TYPO-F09-700", &dev, "हिंदी क्षत्रिय", 96.0f32, Some(700.0f32)),
    ] {
        let (runs, _) = shape_dump(bytes, text, px, wght);
        let detail: Vec<String> = runs.iter().map(|g| format!("{{\"gid\":{},\"adv\":{:.2},\"xoff\":{:.2},\"yoff\":{:.2},\"cluster\":{}}}", g.gid, g.adv, g.xoff, g.yoff, g.cluster)).collect();
        println!("{id} runs={} [{}]", runs.len(), detail.join(","));
        report.push_str(&format!("    {{\"id\":\"{id}\",\"runs\":[{}]}},\n", detail.join(",")));
    }

    // ---- A2: TextBlob from external runs vs path paint (F09 wght 700 shaping, default font instance) ----
    {
        let (runs, _) = shape_dump(&dev, "हिंदी क्षत्रिय", 96.0, Some(700.0));
        let data = skia_safe::Data::from_filename(manifest.join("fonts/NotoSansDevanagari-Variable.ttf")).expect("font data");
        let mgr = skia_safe::FontMgr::new();
        let typeface = mgr.new_from_data(data, 0).expect("typeface");
        let mut font = Font::from_typeface(&typeface, 96.0);
        font.set_subpixel(true);
        let mut builder = skia_safe::TextBlobBuilder::new();
        {
            let (glyphs, positions) = builder.alloc_run_pos(&font, runs.len(), None);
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
            let paint = white_paint();
            canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &paint);
        }
        save_img(&surface.image_snapshot(), &out_dir.join("qual_A2_blob_F09_1080p.png"));
        let (mean, p50, p95) = time_p(|| {
            let mut s = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
            let canvas = s.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &white_paint());
            let _img = s.image_snapshot();
            vec![0u8; 1]
        }, 100);
        println!("A2 blob F09 mean={mean:.2} p50={p50:.2} p95={p95:.2}");
        report.push_str(&format!("    {{\"id\":\"A2-blob-F09\",\"ms\":{mean:.2},\"p50\":{p50:.2},\"p95\":{p95:.2}}},\n"));
    }

    // ---- B: path caching, repeated + animated ----
    {
        let face = ttf_parser::Face::parse(&inter, 0).unwrap();
        let (runs, _) = shape_dump(&inter, "The quick brown fox", 64.0, None);
        let (uncached_mean, _, _) = time_p(|| {
            let mut s = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
            let canvas = s.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            paint_paths(canvas, &face, &runs, 64.0, &white_paint(), None);
            let _img = s.image_snapshot();
            vec![0u8; 1]
        }, 100);
        let mut cache: HashMap<(u16, u32), skia_safe::Path> = HashMap::new();
        let mut total_hits = 0usize;
        let mut total_misses = 0usize;
        let (cached_mean, c50, c95) = time_p(|| {
            let mut s = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
            let canvas = s.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            let (h, m) = paint_paths(canvas, &face, &runs, 64.0, &white_paint(), Some(&mut cache));
            total_hits += h;
            total_misses += m;
            let _img = s.image_snapshot();
            vec![0u8; 1]
        }, 100);
        let points: usize = cache.values().map(|p| p.count_points()).sum();
        println!("B cache uncached_ms={uncached_mean:.2} cached_ms={cached_mean:.2} p50={c50:.2} p95={c95:.2} hits={total_hits} misses={total_misses} entries={} points={points}", cache.len());
        report.push_str(&format!("    {{\"id\":\"B-cache-F01\",\"uncachedMs\":{uncached_mean:.2},\"cachedMs\":{cached_mean:.2},\"cachedP50\":{c50:.2},\"cachedP95\":{c95:.2},\"hits\":{total_hits},\"misses\":{total_misses},\"entries\":{},\"points\":{points}}},\n", cache.len()));
        // Animated: 60 frames highlight rotation, cached paths reused.
        let words = ["Power", "WORDS", "styled"];
        let word_runs: Vec<Vec<RunGlyph>> = words.iter().map(|w| shape_dump(&inter, w, 80.0, None).0).collect();
        let face_b = ttf_parser::Face::parse(&inter, 0).unwrap();
        let mut cache2: HashMap<(u16, u32), skia_safe::Path> = HashMap::new();
        let start = Instant::now();
        for frame in 0..60 {
            let active = (frame / 10) % 3;
            let mut s = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
            let canvas = s.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            let mut pen = 0.0f32;
            for (wi, wruns) in word_runs.iter().enumerate() {
                let mut p = Paint::default();
                p.set_anti_alias(true);
                if wi == active { p.set_color4f(Color4f::new(1.0, 0.88, 0.4, 1.0), None); } else { p.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None); }
                let shifted: Vec<RunGlyph> = wruns.iter().map(|g| RunGlyph { x: g.x + pen, ..*g }).collect();
                paint_paths(canvas, &face_b, &shifted, 80.0, &p, Some(&mut cache2));
                let adv: f32 = shifted.iter().map(|g| g.x).fold(0.0f32, f32::max) - 48.0 - pen + 36.0;
                pen += adv;
            }
            std::hint::black_box(s.image_snapshot());
        }
        let per_frame = start.elapsed().as_secs_f64() * 1000.0 / 60.0;
        println!("B animated cached per_frame_ms={per_frame:.2} entries={}", cache2.len());
        report.push_str(&format!("    {{\"id\":\"B-animated-cached\",\"perFrameMs\":{per_frame:.2},\"entries\":{}}},\n", cache2.len()));
    }

    // ---- D: glow via blur filter + shadow offset (F07) ----
    {
        let (runs, _) = shape_dump(&inter, "Glow shadow stroke", 88.0, None);
        let face = ttf_parser::Face::parse(&inter, 0).unwrap();
        let render = |face: &ttf_parser::Face, runs: &[RunGlyph]| -> skia_safe::Image {
            let mut s = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
            let canvas = s.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            // glow: three widening alpha stroke passes (blur-filter API needs input chain; noted limitation)
            for (w, a) in [(24.0f32, 0.10f32), (16.0, 0.18), (8.0, 0.30)] {
                let mut glow = Paint::default();
                glow.set_anti_alias(true);
                glow.set_color4f(Color4f::new(1.0, 0.85, 0.2, a), None);
                glow.set_style(PaintStyle::Stroke);
                glow.set_stroke_width(w);
                paint_paths(canvas, face, runs, 88.0, &glow, None);
            }
            // shadow: black copy offset +3,+3
            let mut sh = Paint::default();
            sh.set_anti_alias(true);
            sh.set_color4f(Color4f::new(0.0, 0.0, 0.0, 0.8), None);
            let shifted: Vec<RunGlyph> = runs.iter().map(|g| RunGlyph { x: g.x + 3.0, y: g.y + 3.0, ..*g }).collect();
            paint_paths(canvas, face, &shifted, 88.0, &sh, None);
            // fill
            paint_paths(canvas, face, runs, 88.0, &white_paint(), None);
            s.image_snapshot()
        };
        let _ = &face;
        let img = render(&face, &runs);
        save_img(&img, &out_dir.join("qual_D_F07_glow_1080p.png"));
        let runs_c = runs.clone();
        let face_c = ttf_parser::Face::parse(&inter, 0).unwrap();
        let (mean, p50, p95) = time_p(move || { let _i = render(&face_c, &runs_c); vec![0u8; 1] }, 50);
        println!("D F07 glow+shadow mean={mean:.2} p50={p50:.2} p95={p95:.2}");
        report.push_str(&format!("    {{\"id\":\"D-F07-glow\",\"ms\":{mean:.2},\"p50\":{p50:.2},\"p95\":{p95:.2}}},\n"));
    }

    // ---- D: 4K F09 path paint ----
    {
        let (runs0, _) = shape_dump(&dev, "हिंदी क्षत्रिय", 96.0, Some(700.0));
        let mut face = ttf_parser::Face::parse(&dev, 0).unwrap();
        face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), 700.0);
        let scale = 96.0 / face.units_per_em() as f32;
        let runs: Vec<RunGlyph> = runs0.iter().map(|g| RunGlyph { x: g.x * 2.0, y: g.y * 2.0 + 540.0, ..*g }).collect();
        let (mean, p50, p95) = time_p(|| {
            let mut s = Surface::new_raster_n32_premul((3840, 2160)).expect("surface");
            let canvas = s.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            for g in &runs {
                if let Some(p) = glyph_path(&face, g.gid, scale * 2.0) {
                    canvas.save();
                    canvas.translate(Point::new(g.x, g.y));
                    canvas.draw_path(&p, &white_paint());
                    canvas.restore();
                }
            }
            let _img = s.image_snapshot();
            vec![0u8; 1]
        }, 30);
        println!("D F09 4K mean={mean:.2} p50={p50:.2} p95={p95:.2}");
        report.push_str(&format!("    {{\"id\":\"D-F09-4K\",\"ms\":{mean:.2},\"p50\":{p50:.2},\"p95\":{p95:.2}}}\n"));
    }

    report.push_str("  ]\n}\n");
    std::fs::write(out_dir.join("results_qual.json"), report).unwrap();
    println!("wrote results_qual.json");
}
