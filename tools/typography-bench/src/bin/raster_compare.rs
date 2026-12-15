//! Phase 1I rasterization divergence isolation (isolated, NOT production code).
//! Same glyphs, same nominal positions: legacy integer-stamp simulation vs
//! Skia blob variants across fractional offsets. RMS isolates the cause.

use std::path::PathBuf;

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont};
use skia_safe::{Color4f, Data, Font, Paint, Point, Surface};

const W: u32 = 640;
const H: u32 = 160;
const PX: f32 = 72.0;

#[derive(Clone, Copy)]
struct G { gid: u16, x: f32, adv: f32 }

fn shape(font_bytes: &[u8], text: &str, xoff: f32) -> Vec<G> {
    let face = ttf_parser::Face::parse(font_bytes, 0).unwrap();
    let rb = rustybuzz::Face::from_slice(font_bytes, 0).unwrap();
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let glyphs = rustybuzz::shape(&rb, &[], buffer);
    let scale = PX / face.units_per_em() as f32;
    let mut pen = 40.0 + xoff;
    let mut out = Vec::new();
    for (info, pos) in glyphs.glyph_infos().iter().zip(glyphs.glyph_positions().iter()) {
        let adv = pos.x_advance as f32 * scale;
        out.push(G { gid: info.glyph_id as u16, x: pen + pos.x_offset as f32 * scale, adv });
        pen += adv;
    }
    out
}

fn legacy_stamp(font_bytes: &[u8], runs: &[G]) -> Vec<u8> {
    let font = FontRef::try_from_slice(font_bytes).unwrap();
    let scale = PxScale::from(PX);
    let scaled = font.as_scaled(scale);
    let _ = scaled;
    let baseline = H as f32 * 0.62;
    let mut buf = vec![0u8; (W * H * 4) as usize];
    for g in runs {
        let glyph = ab_glyph::GlyphId(g.gid).with_scale_and_position(scale, ab_glyph::point(0.0, 0.0));
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let bounds = outline.px_bounds();
        let ox = (g.x + bounds.min.x) as i32;
        let oy = (baseline + bounds.min.y) as i32;
        outline.draw(|x, y, cov| {
            let ax = ox + x as i32;
            let ay = oy + y as i32;
            if ax < 0 || ay < 0 || ax >= W as i32 || ay >= H as i32 { return; }
            let i = ((ay as u32 * W + ax as u32) * 4) as usize;
            let a = cov.clamp(0.0, 1.0);
            buf[i] = (255.0 * a + buf[i] as f32 * (1.0 - a)) as u8;
            buf[i + 1] = buf[i];
            buf[i + 2] = buf[i];
            buf[i + 3] = 255;
        });
    }
    buf
}

fn skia_blob_linear(font_bytes: &[u8], runs: &[G], subpixel: bool) -> Vec<u8> {
    let data = Data::new_copy(font_bytes);
    let mgr = skia_safe::FontMgr::new();
    let tf = mgr.new_from_data(data, 0).expect("typeface");
    let mut font = Font::from_typeface(&tf, PX);
    font.set_subpixel(subpixel);
    font.set_hinting(skia_safe::FontHinting::None);
    let baseline = H as f32 * 0.62;
    let mut builder = skia_safe::TextBlobBuilder::new();
    {
        let (glyphs, positions) = builder.alloc_run_pos(&font, runs.len(), None);
        for (i, g) in runs.iter().enumerate() {
            glyphs[i] = g.gid;
            positions[i] = Point::new(g.x, baseline);
        }
    }
    let blob = builder.make().expect("blob");
    let cs = skia_safe::ColorSpace::new_srgb_linear();
    let info = skia_safe::ImageInfo::new((W as i32, H as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, cs);
    let mut surface = Surface::new_raster(&info, None, None).expect("surface");
    {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &paint);
    }
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    let ok = surface.read_pixels(&info, &mut pixels, (W * 4) as usize, (0, 0));
    assert!(ok);
    pixels
}

fn skia_blob(font_bytes: &[u8], runs: &[G], subpixel: bool, round_points: bool) -> Vec<u8> {
    let data = Data::new_copy(font_bytes);
    let mgr = skia_safe::FontMgr::new();
    let tf = mgr.new_from_data(data, 0).expect("typeface");
    let mut font = Font::from_typeface(&tf, PX);
    font.set_subpixel(subpixel);
    font.set_hinting(skia_safe::FontHinting::None);
    let baseline = H as f32 * 0.62;
    let mut builder = skia_safe::TextBlobBuilder::new();
    {
        let (glyphs, positions) = builder.alloc_run_pos(&font, runs.len(), None);
        for (i, g) in runs.iter().enumerate() {
            glyphs[i] = g.gid;
            let (x, y) = if round_points { (g.x.round(), baseline.round()) } else { (g.x, baseline) };
            positions[i] = Point::new(x, y);
        }
    }
    let blob = builder.make().expect("blob");
    let mut surface = Surface::new_raster_n32_premul((W as i32, H as i32)).expect("surface");
    {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &paint);
    }
    let info = skia_safe::ImageInfo::new_n32_premul((W as i32, H as i32), None);
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    let ok = surface.read_pixels(&info, &mut pixels, (W * 4) as usize, (0, 0));
    assert!(ok);
    pixels
}

fn rms(a: &[u8], b: &[u8]) -> f64 {
    let mut sum = 0.0f64;
    for i in 0..(W * H) as usize {
        for k in 0..3 {
            let d = a[i * 4 + k] as f64 - b[i * 4 + k] as f64;
            sum += d * d;
        }
    }
    (sum / (W * H * 3) as f64).sqrt()
}

fn ink_count(buf: &[u8]) -> usize {
    buf.chunks_exact(4).filter(|p| p[0] > 30).count()
}

fn skia_pathfill(font_bytes: &[u8], runs: &[G]) -> Vec<u8> {
    let face = ttf_parser::Face::parse(font_bytes, 0).unwrap();
    let scale = PX / face.units_per_em() as f32;
    let baseline = H as f32 * 0.62;
    let mut surface = Surface::new_raster_n32_premul((W as i32, H as i32)).expect("surface");
    {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        for g in runs {
            if let Some(p) = glyph_path_skia(&face, g.gid, scale) {
                canvas.save();
                canvas.translate(Point::new(g.x, baseline));
                canvas.draw_path(&p, &paint);
                canvas.restore();
            }
        }
    }
    let info = skia_safe::ImageInfo::new_n32_premul((W as i32, H as i32), None);
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    let ok = surface.read_pixels(&info, &mut pixels, (W * 4) as usize, (0, 0));
    assert!(ok);
    pixels
}

fn glyph_path_skia(face: &ttf_parser::Face, gid: u16, scale: f32) -> Option<skia_safe::Path> {
    struct Sink { b: skia_safe::PathBuilder, scale: f32 }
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
    let mut sink = Sink { b: skia_safe::PathBuilder::new(), scale };
    face.outline_glyph(ttf_parser::GlyphId(gid), &mut sink)?;
    Some(sink.b.detach())
}

fn skia_blob_scaled(font_bytes: &[u8], runs: &[G], size_scale: f32, edging_alias: bool) -> Vec<u8> {
    let data = Data::new_copy(font_bytes);
    let mgr = skia_safe::FontMgr::new();
    let tf = mgr.new_from_data(data, 0).expect("typeface");
    let mut font = Font::from_typeface(&tf, PX * size_scale);
    font.set_subpixel(true);
    font.set_hinting(skia_safe::FontHinting::None);
    if edging_alias {
        font.set_edging(skia_safe::font::Edging::Alias);
    }
    let baseline = H as f32 * 0.62;
    let mut builder = skia_safe::TextBlobBuilder::new();
    {
        let (glyphs, positions) = builder.alloc_run_pos(&font, runs.len(), None);
        for (i, g) in runs.iter().enumerate() {
            glyphs[i] = g.gid;
            positions[i] = Point::new(g.x * size_scale, baseline);
        }
    }
    let blob = builder.make().expect("blob");
    let mut surface = Surface::new_raster_n32_premul((W as i32, H as i32)).expect("surface");
    {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &paint);
    }
    let info = skia_safe::ImageInfo::new_n32_premul((W as i32, H as i32), None);
    let mut pixels = vec![0u8; (W * H * 4) as usize];
    let ok = surface.read_pixels(&info, &mut pixels, (W * 4) as usize, (0, 0));
    assert!(ok);
    pixels
}

fn histogram(buf: &[u8]) -> [usize; 5] {
    let mut h = [0usize; 5];
    for p in buf.chunks_exact(4) {
        let v = p[0] as usize;
        let bucket = match v { 0 => 0, 1..=32 => 1, 33..=96 => 2, 97..=191 => 3, 192..=254 => 4, _ => 4 };
        if v > 0 { h[bucket] += 1; }
    }
    h
}

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../..");
    let font_bytes = std::fs::read(root.join("apps/editor-ui/public/fonts/Inter-Bold.ttf")).unwrap();
    let text = "Parity";
    for xoff in [0.0f32, 0.25, 0.5, 0.75] {
        let runs = shape(&font_bytes, text, xoff);
        let legacy = legacy_stamp(&font_bytes, &runs);
        let sub = skia_blob(&font_bytes, &runs, true, false);
        let nosub = skia_blob(&font_bytes, &runs, false, false);
        let rounded = skia_blob(&font_bytes, &runs, true, true);
        let bbox = |buf: &[u8]| -> (u32, u32, u32, u32) {
            let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
            for i in 0..(W * H) as usize {
                if buf[i * 4] > 30 {
                    let x = (i as u32) % W;
                    let y = (i as u32) / W;
                    x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y);
                }
            }
            (x0, y0, x1, y1)
        };
        let lin = skia_blob_linear(&font_bytes, &runs, true);
        let pathfill = skia_pathfill(&font_bytes, &runs);
        let alias = skia_blob_scaled(&font_bytes, &runs, 1.0, true);
        let scaled90 = skia_blob_scaled(&font_bytes, &runs, 0.9, false);
        println!("hist legacy={:?} blob={:?} pathfill={:?} alias={:?} scaled90={:?}", histogram(&legacy), histogram(&sub), histogram(&pathfill), histogram(&alias), histogram(&scaled90));
        println!("pathfill_rms={:.2} pathfill_ink={} alias_rms={:.2} alias_ink={} scaled90_rms={:.2} scaled90_ink={}", rms(&legacy, &pathfill), ink_count(&pathfill), rms(&legacy, &alias), ink_count(&alias), rms(&legacy, &scaled90), ink_count(&scaled90));
        println!(
            "xoff={xoff:.2} legacy_ink={} subpixel_rms={:.2} nosub_rms={:.2} rounded_rms={:.2} linear_rms={:.2} sub_ink={} lin_ink={} legacy_bbox={:?} sub_bbox={:?} lin_bbox={:?}",
            ink_count(&legacy),
            rms(&legacy, &sub),
            rms(&legacy, &nosub),
            rms(&legacy, &rounded),
            rms(&legacy, &lin),
            ink_count(&sub),
            ink_count(&lin),
            bbox(&legacy),
            bbox(&sub),
            bbox(&lin)
        );
    }
}
