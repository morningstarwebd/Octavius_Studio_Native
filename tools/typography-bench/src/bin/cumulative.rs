//! Phase 1K cumulative coverage isolation (isolated, NOT production code).
//! Compares legacy integer-stamp simulation vs Skia blob per glyph count,
//! coverage-value mapping, and isolated-vs-in-word glyph masks.

use std::path::PathBuf;

use ab_glyph::{Font as _, FontRef, PxScale, ScaleFont};
use skia_safe::{Color4f, Data, Font, Paint, Point, Surface};

const W: u32 = 800;
const H: u32 = 160;
const PX: f32 = 72.0;
const BASELINE: f32 = H as f32 * 0.62;

#[derive(Clone, Copy)]
struct G { gid: u16, x: f32, adv: f32 }

fn shape(font_bytes: &[u8], text: &str) -> Vec<G> {
    let face = ttf_parser::Face::parse(font_bytes, 0).unwrap();
    let rb = rustybuzz::Face::from_slice(font_bytes, 0).unwrap();
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let glyphs = rustybuzz::shape(&rb, &[], buffer);
    let scale = PX / face.units_per_em() as f32;
    let mut pen = 40.0f32;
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
    let mut buf = vec![0u8; (W * H * 4) as usize];
    for g in runs {
        let glyph = ab_glyph::GlyphId(g.gid).with_scale_and_position(scale, ab_glyph::point(0.0, 0.0));
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let bounds = outline.px_bounds();
        let ox = (g.x + bounds.min.x) as i32;
        let oy = (BASELINE + bounds.min.y) as i32;
        outline.draw(|x, y, cov| {
            let ax = ox + x as i32;
            let ay = oy + y as i32;
            if ax < 0 || ay < 0 || ax >= W as i32 || ay >= H as i32 { return; }
            let i = ((ay as u32 * W + ax as u32) * 4) as usize;
            let a = cov.clamp(0.0, 1.0);
            buf[i] = (255.0 * a) as u8;
            buf[i + 1] = buf[i];
            buf[i + 2] = buf[i];
            buf[i + 3] = 255;
        });
    }
    buf
}

fn skia_blob(font_bytes: &[u8], runs: &[G]) -> Vec<u8> {
    let data = Data::new_copy(font_bytes);
    let mgr = skia_safe::FontMgr::new();
    let tf = mgr.new_from_data(data, 0).expect("typeface");
    let mut font = Font::from_typeface(&tf, PX);
    font.set_subpixel(true);
    font.set_hinting(skia_safe::FontHinting::None);
    let mut builder = skia_safe::TextBlobBuilder::new();
    {
        let (glyphs, positions) = builder.alloc_run_pos(&font, runs.len(), None);
        for (i, g) in runs.iter().enumerate() {
            glyphs[i] = g.gid;
            positions[i] = Point::new(g.x, BASELINE);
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

fn ink(buf: &[u8]) -> usize {
    buf.chunks_exact(4).filter(|p| p[0] > 30).count()
}

fn bbox(buf: &[u8]) -> (u32, u32, u32, u32) {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for i in 0..(W * H) as usize {
        if buf[i * 4] > 30 {
            let x = (i as u32) % W;
            let y = (i as u32) / W;
            x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y);
        }
    }
    (x0, y0, x1, y1)
}

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../..");
    let font_bytes = std::fs::read(root.join("apps/editor-ui/public/fonts/Inter-Bold.ttf")).unwrap();
    {
        let face = ttf_parser::Face::parse(&font_bytes, 0).unwrap();
        let ab = FontRef::try_from_slice(&font_bytes).unwrap();
        let scaled = ab.as_scaled(PxScale::from(PX));
        let data = Data::new_copy(&font_bytes);
        let mgr = skia_safe::FontMgr::new();
        let tf = mgr.new_from_data(data, 0).unwrap();
        let mut sfont = Font::from_typeface(&tf, PX);
        sfont.set_subpixel(true);
        sfont.set_hinting(skia_safe::FontHinting::None);
        let m = sfont.metrics().1;
        println!(
            "METRICS ttf_upem={} asc={} desc={} | ab_glyph ascent={:.2} descent={:.2} | skia size={} scale_x={} ascent={:.2} descent={:.2}",
            face.units_per_em(),
            face.ascender(),
            face.descender(),
            scaled.ascent(),
            scaled.descent(),
            sfont.size(),
            sfont.scale_x(),
            m.ascent,
            m.descent
        );
    }

    {
        let font = FontRef::try_from_slice(&font_bytes).unwrap();
        let gid = font.glyph_id('H');
        let glyph = gid.with_scale_and_position(PxScale::from(PX), ab_glyph::point(0.0, 0.0));
        let outline = font.outline_glyph(glyph).unwrap();
        let b = outline.px_bounds();
        println!("H_BOUNDS min=({:.2},{:.2}) max=({:.2},{:.2}) w={:.2} h={:.2}", b.min.x, b.min.y, b.max.x, b.max.y, b.width(), b.height());
    }
    {
        let face = ttf_parser::Face::parse(&font_bytes, 0).unwrap();
        let gid = face.glyph_index('H').unwrap();
        let bb = face.glyph_bounding_box(gid).unwrap();
        println!("H_TTF_BOUNDS xmin={} ymin={} xmax={} ymax={} upem={}", bb.x_min, bb.y_min, bb.x_max, bb.y_max, face.units_per_em());
        println!("H_TTF_ASC ascender={} descender={} height={} typo_via_tables_skipped", face.ascender(), face.descender(), face.height());
    }
    // Size sweep: single H ink height vs nominal size on both stacks.
    for size in [48.0f32, 60.0, 72.0, 84.0] {
        let saved = PX;
        let _ = saved;
        // legacy: stamp H at this size
        let font = FontRef::try_from_slice(&font_bytes).unwrap();
        let scale = PxScale::from(size);
        let gid = font.glyph_id('H');
        let glyph = gid.with_scale_and_position(scale, ab_glyph::point(0.0, 0.0));
        let outline = font.outline_glyph(glyph).unwrap();
        let lb = outline.px_bounds();
        // skia: blob H at this size, measure ink height
        let data = Data::new_copy(&font_bytes);
        let mgr = skia_safe::FontMgr::new();
        let tf = mgr.new_from_data(data, 0).unwrap();
        let mut sfont = Font::from_typeface(&tf, size);
        sfont.set_subpixel(true);
        sfont.set_hinting(skia_safe::FontHinting::None);
        let mut builder = skia_safe::TextBlobBuilder::new();
        {
            let (glyphs, positions) = builder.alloc_run_pos(&sfont, 1, None);
            glyphs[0] = gid.0;
            positions[0] = Point::new(40.0, BASELINE);
        }
        let blob = builder.make().unwrap();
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
        surface.read_pixels(&info, &mut pixels, (W * 4) as usize, (0, 0));
        let sb = bbox(&pixels);
        println!("SIZE_SWEEP size={size} ab_h={:.2} skia_ink_h={} skia_ink_w={}", lb.height(), sb.3 - sb.1 + 1, sb.2 - sb.0 + 1);
    }
    for text in ["H", "HH", "Par", "Parity", "Parity Text"] {
        let runs = shape(&font_bytes, text);
        let legacy = legacy_stamp(&font_bytes, &runs);
        let skia = skia_blob(&font_bytes, &runs);
        println!(
            "{text:?} glyphs={} legacy_ink={} skia_ink={} ratio={:.3} rms={:.2} legacy_bbox={:?} skia_bbox={:?}",
            runs.len(),
            ink(&legacy),
            ink(&skia),
            ink(&skia) as f64 / ink(&legacy).max(1) as f64,
            rms(&legacy, &skia),
            bbox(&legacy),
            bbox(&skia)
        );
    }

    // Coverage mapping: legacy alpha bucket -> mean Skia alpha (Parity).
    let runs = shape(&font_bytes, "Parity");
    let legacy = legacy_stamp(&font_bytes, &runs);
    let skia = skia_blob(&font_bytes, &runs);
    let mut sums = [0.0f64; 8];
    let mut counts = [0usize; 8];
    for i in 0..(W * H) as usize {
        let lv = legacy[i * 4] as usize;
        let bucket = (lv / 32).min(7);
        sums[bucket] += skia[i * 4] as f64;
        counts[bucket] += 1;
    }
    for b in 0..8 {
        let mean = if counts[b] > 0 { sums[b] / counts[b] as f64 } else { 0.0 };
        println!("coverage bucket {} ({}..{}): n={} mean_skia={:.1}", b, b * 32, b * 32 + 31, counts[b], mean);
    }

    // Isolated vs in-word: glyph 'a' alone vs second glyph of "Parity".
    let solo_runs = shape(&font_bytes, "a");
    let solo_legacy = legacy_stamp(&font_bytes, &solo_runs);
    let solo_skia = skia_blob(&font_bytes, &solo_runs);
    let word_runs = shape(&font_bytes, "Parity");
    let word_legacy = legacy_stamp(&font_bytes, &word_runs);
    let word_skia = skia_blob(&font_bytes, &word_runs);
    // 'a' glyph origin in word: second run x.
    let a_x = word_runs[1].x as i32;
    let crop_rms = |a: &[u8], b: &[u8], x0: i32, y0: i32, w: i32, h: i32| -> f64 {
        let mut sum = 0.0f64;
        let mut n = 0usize;
        for yy in y0..y0 + h {
            for xx in x0..x0 + w {
                if xx < 0 || yy < 0 || xx >= W as i32 || yy >= H as i32 { continue; }
                let i = ((yy as u32 * W + xx as u32) * 4) as usize;
                for k in 0..3 {
                    let d = a[i + k] as f64 - b[i + k] as f64;
                    sum += d * d;
                    n += 1;
                }
            }
        }
        (sum / n as f64).sqrt()
    };
    let solo_rms = rms(&solo_legacy, &solo_skia);
    let inword_rms = crop_rms(&word_legacy, &word_skia, a_x - 4, 30, 60, 90);
    println!("glyph-a solo_rms={solo_rms:.2} inword_crop_rms={inword_rms:.2} solo_ink={} inword_skia_ink_crop={}",
        ink(&solo_skia),
        {
            let mut c = 0usize;
            for yy in 30..120 { for xx in (a_x-4)..(a_x+56) { let i = ((yy as u32 * W + xx as u32) * 4) as usize; if word_skia[i] > 30 { c += 1; } } }
            c
        }
    );
}
