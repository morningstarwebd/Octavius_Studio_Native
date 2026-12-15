//! Phase 0H end-to-end comparison (isolated, NOT production code).
//! Path 1: CPU Skia raster -> CPU pixels -> wgpu 0.19 texture upload.
//! Path 2: Ganesh GL submit+readback (0G numbers) -> same wgpu upload.
//! Path 3: direct sharing investigated separately (no wgpu 0.19 API).

use std::path::PathBuf;
use std::time::Instant;

use skia_safe::{Color4f, Font, Paint, Point, Surface};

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

fn blob700(dev_path: &std::path::Path, runs: &[RunGlyph], px: f32) -> skia_safe::TextBlob {
    let data = skia_safe::Data::from_filename(dev_path).expect("font data");
    let mgr = skia_safe::FontMgr::new();
    let tf = mgr.new_from_data(data, 0).expect("typeface");
    let coords = [skia_safe::font_arguments::variation_position::Coordinate {
        axis: skia_safe::font_arguments::variation_position::Coordinate::wght,
        value: 700.0,
    }];
    let position = skia_safe::font_arguments::VariationPosition { coordinates: &coords };
    let args = skia_safe::FontArguments::new().set_variation_design_position(position);
    let tf700 = tf.clone_with_arguments(&args).expect("wght700 clone");
    let font = Font::from_typeface(&tf700, px);
    let mut builder = skia_safe::TextBlobBuilder::new();
    {
        let (glyphs, positions) = builder.alloc_run_pos(&font, runs.len(), None);
        for (i, g) in runs.iter().enumerate() {
            glyphs[i] = g.gid;
            positions[i] = Point::new(g.x, g.y);
        }
    }
    builder.make().expect("blob")
}

fn white() -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
    p
}

fn stats(mut ms: Vec<f64>) -> (f64, f64, f64) {
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    (mean, ms[ms.len() / 2], ms[(ms.len() as f64 * 0.95) as usize])
}

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out_dir = manifest.join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let dev_path = manifest.join("fonts/NotoSansDevanagari-Variable.ttf");
    let dev = std::fs::read(&dev_path).unwrap();
    let runs = shape_runs(&dev, "हिंदी क्षत्रिय", 96.0, Some(700.0));
    let blob = blob700(&dev_path, &runs, 96.0);
    let img_info = skia_safe::ImageInfo::new_n32_premul((CW, CH), None);
    let mut pixels = vec![0u8; (CW * CH * 4) as usize];

    // --- Path 1a: CPU raster paint timing (surface+paint+snapshot, no encode) ---
    let mut paint_ms = Vec::new();
    for _ in 0..100 {
        let s = Instant::now();
        let mut surface = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &white());
        let _img = surface.image_snapshot();
        paint_ms.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    let (paint_mean, paint_p50, paint_p95) = stats(paint_ms);

    // --- Path 1b: CPU read_pixels timing ---
    let mut surface = Surface::new_raster_n32_premul((CW, CH)).expect("surface");
    {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &white());
    }
    let mut read_ms = Vec::new();
    for _ in 0..100 {
        let s = Instant::now();
        let ok = surface.read_pixels(&img_info, &mut pixels, (CW * 4) as usize, (0, 0));
        assert!(ok);
        read_ms.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    let (read_mean, read_p50, read_p95) = stats(read_ms);

    // --- wgpu 0.19 upload timing ---
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::default());
    let adapter = futures::executor::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("adapter");
    let info = adapter.get_info();
    println!("wgpu adapter name={} backend={:?} device_type={:?}", info.name, info.backend, info.device_type);
    let (device, queue) = futures::executor::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("phase0h-upload-bench"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
        },
        None,
    ))
    .expect("device");
    device.on_uncaptured_error(Box::new(|e| {
        eprintln!("wgpu uncaptured error: {e:?}");
        let mut src: Option<&(dyn std::error::Error + 'static)> = std::error::Error::source(&e);
        while let Some(s) = src {
            eprintln!("wgpu caused by: {s} ({s:?})");
            src = s.source();
        }
    }));
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("phase0h-texture"),
        size: wgpu::Extent3d { width: CW as u32, height: CH as u32, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("phase0h-staging"),
        size: pixels.len() as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let mut up_ms = Vec::new();
    let mut up_sync_ms = Vec::new();
    for _ in 0..50 {
        let s = Instant::now();
        queue.write_buffer(&staging, 0, &pixels);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("phase0h-copy") });
        encoder.copy_buffer_to_texture(
            wgpu::ImageCopyBuffer {
                buffer: &staging,
                layout: wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some((CW * 4) as u32), rows_per_image: Some(CH as u32) },
            },
            wgpu::ImageCopyTexture { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::Extent3d { width: CW as u32, height: CH as u32, depth_or_array_layers: 1 },
        );
        queue.submit(std::iter::once(encoder.finish()));
        up_ms.push(s.elapsed().as_secs_f64() * 1000.0);
        let s = Instant::now();
        device.poll(wgpu::Maintain::Wait);
        up_sync_ms.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    let (up_mean, up_p50, up_p95) = stats(up_ms);
    let (sync_mean, sync_p50, sync_p95) = stats(up_sync_ms);

    println!("path1 paint mean={paint_mean:.2} p50={paint_p50:.2} p95={paint_p95:.2}");
    println!("path1 readpixels mean={read_mean:.2} p50={read_p50:.2} p95={read_p95:.2}");
    println!("wgpu write_buffer mean={up_mean:.2} p50={up_p50:.2} p95={up_p95:.2}");
    println!("wgpu poll-wait mean={sync_mean:.2} p50={sync_p50:.2} p95={sync_p95:.2}");
    let p1_total = paint_mean + read_mean + up_mean;
    println!("path1 total(no sync)={p1_total:.2} with-sync={:.2}", p1_total + sync_mean);

    let report = format!(
        "{{\n  \"adapter\": \"{}\",\n  \"paint\": {{\"ms\": {paint_mean:.2}, \"p50\": {paint_p50:.2}, \"p95\": {paint_p95:.2}}},\n  \"readPixels\": {{\"ms\": {read_mean:.2}, \"p50\": {read_p50:.2}, \"p95\": {read_p95:.2}}},\n  \"uploadWrite\": {{\"ms\": {up_mean:.2}, \"p50\": {up_p50:.2}, \"p95\": {up_p95:.2}}},\n  \"uploadSync\": {{\"ms\": {sync_mean:.2}, \"p50\": {sync_p50:.2}, \"p95\": {sync_p95:.2}}},\n  \"path1TotalNoSync\": {p1_total:.2},\n  \"path2From0G\": {{\"glSubmitMs\": 0.37, \"glReadbackMs\": 11.96}},\n  \"path2TotalNoSync\": {:.2}\n}}\n",
        info.name.replace('"', "'"),
        0.37 + 11.96 + up_mean
    );
    std::fs::write(out_dir.join("results_e2e.json"), report).unwrap();
    println!("wrote results_e2e.json");
}
