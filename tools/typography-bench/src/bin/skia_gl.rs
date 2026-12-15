//! Phase 0G isolated GL runtime harness (NOT production code).
//! Raw Win32/WGL FFI context + Skia Ganesh GL surface + variation-cloned blob.
//! No new crates: system DLLs only.

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::path::PathBuf;
use std::time::Instant;

use skia_safe::{Color4f, ColorType, EncodedImageFormat, Font, Paint, Point, Surface};

const CW: i32 = 1920;
const CH: i32 = 1080;

// ---------- Win32 / WGL FFI ----------
type HWND = *mut c_void;
type HDC = *mut c_void;
type HGLRC = *mut c_void;

#[repr(C)]
struct WNDCLASSW {
    style: u32,
    proc: usize,
    cb_cls_extra: i32,
    cb_win_extra: i32,
    instance: usize,
    icon: usize,
    cursor: usize,
    brush: usize,
    menu: usize,
    class_name: *const u16,
}

#[repr(C)]
struct PFD {
    size: u16,
    version: u16,
    flags: u32,
    pixel_type: u8,
    color_bits: u8,
    red_bits: u8,
    red_shift: u8,
    green_bits: u8,
    green_shift: u8,
    blue_bits: u8,
    blue_shift: u8,
    alpha_bits: u8,
    alpha_shift: u8,
    accum_bits: u8,
    accum_red: u8,
    accum_green: u8,
    accum_blue: u8,
    accum_alpha: u8,
    depth_bits: u8,
    stencil_bits: u8,
    aux_buffers: u8,
    layer_type: u8,
    reserved: u8,
    layer_mask: u32,
    visible_mask: u32,
    damage_mask: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassW(wc: *const WNDCLASSW) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: usize, inst: usize, param: usize) -> HWND;
    fn DefWindowProcW(hwnd: HWND, msg: u32, wp: usize, lp: isize) -> isize;
    fn GetDC(hwnd: HWND) -> HDC;
    fn ReleaseDC(hwnd: HWND, dc: HDC) -> i32;
    fn DestroyWindow(hwnd: HWND) -> i32;
    fn GetModuleHandleW(name: *const u16) -> usize;
}

#[link(name = "gdi32")]
extern "system" {
    fn ChoosePixelFormat(dc: HDC, pfd: *const PFD) -> i32;
    fn SetPixelFormat(dc: HDC, fmt: i32, pfd: *const PFD) -> i32;
}

#[link(name = "opengl32")]
extern "system" {
    fn wglCreateContext(dc: HDC) -> HGLRC;
    fn wglMakeCurrent(dc: HDC, ctx: HGLRC) -> i32;
    fn wglDeleteContext(ctx: HGLRC) -> i32;
    fn wglGetProcAddress(name: *const u8) -> *mut c_void;
}

type GlGenFramebuffers = unsafe extern "system" fn(u32, *mut u32);
type GlGlBindFramebuffer = unsafe extern "system" fn(u32, u32);
type GlGenTextures = unsafe extern "system" fn(u32, *mut u32);
type GlBindTexture = unsafe extern "system" fn(u32, u32);
type GlTexImage2D = unsafe extern "system" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void);
type GlTexParameteri = unsafe extern "system" fn(u32, u32, i32);
type GlFramebufferTexture2D = unsafe extern "system" fn(u32, u32, u32, u32, i32);
type GlCheckFramebufferStatus = unsafe extern "system" fn(u32) -> u32;
type GlDeleteFramebuffers = unsafe extern "system" fn(u32, *const u32);
type GlDeleteTextures = unsafe extern "system" fn(u32, *const u32);
type GlGetError = unsafe extern "system" fn() -> u32;

const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_RGBA8: u32 = 0x8058;
const GL_RGBA: u32 = 0x1908;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8DCD;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_LINEAR: i32 = 0x2601;

#[link(name = "kernel32")]
extern "system" {
    fn GetProcAddress(module: usize, name: *const u8) -> *mut c_void;
}

fn gl_proc_opt<T>(name: &str) -> Option<T> {
    let cname = std::ffi::CString::new(name).unwrap();
    let mut p = unsafe { wglGetProcAddress(cname.as_ptr() as *const u8) };
    if p.is_null() {
        let wide: Vec<u16> = "opengl32.dll\0".encode_utf16().collect();
        let module = unsafe { GetModuleHandleW(wide.as_ptr()) };
        p = unsafe { GetProcAddress(module, cname.as_ptr() as *const u8) };
    }
    if p.is_null() {
        None
    } else {
        Some(unsafe { std::mem::transmute_copy(&p) })
    }
}

fn gl_proc<T>(name: &str) -> T {
    let cname = std::ffi::CString::new(name).unwrap();
    let mut p = unsafe { wglGetProcAddress(cname.as_ptr() as *const u8) };
    if p.is_null() {
        let wide: Vec<u16> = "opengl32.dll\0".encode_utf16().collect();
        let module = unsafe { GetModuleHandleW(wide.as_ptr()) };
        p = unsafe { GetProcAddress(module, cname.as_ptr() as *const u8) };
    }
    assert!(!p.is_null(), "missing GL proc {name}");
    unsafe { std::mem::transmute_copy(&p) }
}

struct GlCtx {
    hwnd: HWND,
    dc: HDC,
    ctx: HGLRC,
    gen_fb: GlGenFramebuffers,
    bind_fb: GlGlBindFramebuffer,
    gen_tex: GlGenTextures,
    bind_tex: GlBindTexture,
    tex_image: GlTexImage2D,
    tex_param: GlTexParameteri,
    fb_tex: GlFramebufferTexture2D,
    check_fb: GlCheckFramebufferStatus,
    del_fb: GlDeleteFramebuffers,
    del_tex: GlDeleteTextures,
    get_err: GlGetError,
    get_string: Option<unsafe extern "system" fn(u32) -> *const u8>,
}

impl GlCtx {
    fn create() -> Self {
        unsafe {
            let class_name: Vec<u16> = "SkiaGlProbe\0".encode_utf16().collect();
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.style = 0x0020; // CS_OWNDC
            wc.proc = DefWindowProcW as usize;
            wc.instance = GetModuleHandleW(std::ptr::null());
            wc.class_name = class_name.as_ptr();
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(0, class_name.as_ptr(), class_name.as_ptr(), 0x8000_0000, 0, 0, 64, 64, std::ptr::null_mut(), 0, wc.instance, 0);
            assert!(!hwnd.is_null(), "window create failed");
            let dc = GetDC(hwnd);
            assert!(!dc.is_null(), "dc failed");
            let mut pfd: PFD = std::mem::zeroed();
            pfd.size = std::mem::size_of::<PFD>() as u16;
            pfd.version = 1;
            pfd.flags = 0x0004 | 0x0020 | 0x0001; // DRAW_TO_WINDOW | SUPPORT_OPENGL | DOUBLEBUFFER
            pfd.pixel_type = 0; // RGBA
            pfd.color_bits = 32;
            pfd.depth_bits = 24;
            pfd.stencil_bits = 8;
            let fmt = ChoosePixelFormat(dc, &pfd);
            assert!(fmt > 0, "choose pixel format failed");
            assert!(SetPixelFormat(dc, fmt, &pfd) != 0, "set pixel format failed");
            // Bootstrap: legacy context first (extension query needs a current context),
            // then upgrade to a 3.3 core context when the driver allows it.
            let legacy = wglCreateContext(dc);
            assert!(!legacy.is_null(), "legacy wglCreateContext failed");
            assert!(wglMakeCurrent(dc, legacy) != 0, "legacy makeCurrent failed");
            let attribs_name = std::ffi::CString::new("wglCreateContextAttribsARB").unwrap();
            let create_attribs_ptr = wglGetProcAddress(attribs_name.as_ptr() as *const u8);
            let mut ctx: HGLRC = std::ptr::null_mut();
            if !create_attribs_ptr.is_null() {
                let create_attribs: unsafe extern "system" fn(HDC, HGLRC, *const i32) -> HGLRC =
                    std::mem::transmute(create_attribs_ptr);
                let attribs: [i32; 7] = [0x2091, 3, 0x2092, 3, 0x9126, 1, 0];
                ctx = create_attribs(dc, std::ptr::null_mut(), attribs.as_ptr());
            }
            if !ctx.is_null() {
                assert!(wglMakeCurrent(dc, ctx) != 0, "core makeCurrent failed");
                wglDeleteContext(legacy);
            } else {
                ctx = legacy;
            }
            assert!(!ctx.is_null(), "wglCreateContext failed");
            assert!(wglMakeCurrent(dc, ctx) != 0, "wglMakeCurrent failed");
            Self {
                hwnd,
                dc,
                ctx,
                gen_fb: gl_proc("glGenFramebuffers"),
                bind_fb: gl_proc("glBindFramebuffer"),
                gen_tex: gl_proc("glGenTextures"),
                bind_tex: gl_proc("glBindTexture"),
                tex_image: gl_proc("glTexImage2D"),
                tex_param: gl_proc("glTexParameteri"),
                fb_tex: gl_proc("glFramebufferTexture2D"),
                check_fb: gl_proc("glCheckFramebufferStatus"),
                del_fb: gl_proc("glDeleteFramebuffers"),
                del_tex: gl_proc("glDeleteTextures"),
                get_err: gl_proc("glGetError"),
                get_string: gl_proc_opt("glGetString"),
            }
        }
    }

    fn make_fbo(&self, w: i32, h: i32) -> (u32, u32) {
        unsafe {
            let mut tex = 0u32;
            (self.gen_tex)(1, &mut tex);
            (self.bind_tex)(GL_TEXTURE_2D, tex);
            (self.tex_param)(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            (self.tex_param)(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            (self.tex_image)(GL_TEXTURE_2D, 0, GL_RGBA8 as i32, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, std::ptr::null());
            let e1 = (self.get_err)();
            eprintln!("diag after texImage glError={e1:#x} tex={tex}");
            if let Some(get_level) = gl_proc_opt::<unsafe extern "system" fn(u32, i32, u32, *mut i32)>("glGetTexLevelParameteriv") {
                let mut tw: i32 = -1;
                let mut th: i32 = -1;
                (self.bind_tex)(GL_TEXTURE_2D, tex);
                get_level(GL_TEXTURE_2D, 0, 0x1000, &mut tw);
                get_level(GL_TEXTURE_2D, 0, 0x1001, &mut th);
                eprintln!("diag tex level0 size={tw}x{th}");
            }
            let mut fbo = 0u32;
            (self.gen_fb)(1, &mut fbo);
            (self.bind_fb)(GL_FRAMEBUFFER, fbo);
            (self.fb_tex)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex, 0);
            let e2 = (self.get_err)();
            eprintln!("diag after attach glError={e2:#x} fbo={fbo}");
            if let Some(get_att) = gl_proc_opt::<unsafe extern "system" fn(u32, u32, u32, *mut i32)>("glGetFramebufferAttachmentParameteriv") {
                let mut aname: i32 = -1;
                let mut atype: i32 = -1;
                get_att(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, 0x8CD1, &mut aname);
                get_att(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, 0x8CD0, &mut atype);
                eprintln!("diag attach object_name={aname} object_type={atype:#x}");
            }
            if let Some(draw_buf) = gl_proc_opt::<unsafe extern "system" fn(u32)>("glDrawBuffer") {
                draw_buf(GL_COLOR_ATTACHMENT0);
                let e3 = (self.get_err)();
                eprintln!("diag after drawBuffer glError={e3:#x}");
            }
            if let Some(get_level) = gl_proc_opt::<unsafe extern "system" fn(u32, i32, u32, *mut i32)>("glGetTexLevelParameteriv") {
                let mut ifmt: i32 = -1;
                get_level(GL_TEXTURE_2D, 0, 0x1003, &mut ifmt);
                eprintln!("diag tex internal_format={ifmt:#x}");
            }
            if let Some(get_att) = gl_proc_opt::<unsafe extern "system" fn(u32, u32, u32, *mut i32)>("glGetFramebufferAttachmentParameteriv") {
                let mut lvl: i32 = -1;
                get_att(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, 0x8CD2, &mut lvl);
                eprintln!("diag attach texture_level={lvl}");
            }
            // Probe: small texture FBO completeness on the same context.
            {
                let mut t2 = 0u32;
                (self.gen_tex)(1, &mut t2);
                (self.bind_tex)(GL_TEXTURE_2D, t2);
                (self.tex_image)(GL_TEXTURE_2D, 0, GL_RGBA8 as i32, 256, 256, 0, GL_RGBA, GL_UNSIGNED_BYTE, std::ptr::null());
                let mut f2 = 0u32;
                (self.gen_fb)(1, &mut f2);
                (self.bind_fb)(GL_FRAMEBUFFER, f2);
                (self.fb_tex)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, t2, 0);
                if let Some(draw_buf) = gl_proc_opt::<unsafe extern "system" fn(u32)>("glDrawBuffer") {
                    draw_buf(GL_COLOR_ATTACHMENT0);
                }
                let st2 = (self.check_fb)(GL_FRAMEBUFFER);
                eprintln!("diag small fbo status={st2:#x}");
                (self.bind_fb)(GL_FRAMEBUFFER, fbo);
            }
            let status = (self.check_fb)(GL_FRAMEBUFFER);
            eprintln!("diag main fbo status={status:#x} (continuing to test Skia render)");
            // Phase 0H experiments: alternate targets + plural draw buffers + re-attach.
            let st_draw = (self.check_fb)(0x8DB9);
            let st_read = (self.check_fb)(0x8CBA);
            eprintln!("diag0H draw_target={st_draw:#x} read_target={st_read:#x}");
            if let Some(draw_buffers) = gl_proc_opt::<unsafe extern "system" fn(u32, *const u32)>("glDrawBuffers") {
                draw_buffers(1, &GL_COLOR_ATTACHMENT0);
                let st2 = (self.check_fb)(GL_FRAMEBUFFER);
                eprintln!("diag0H after DrawBuffers status={st2:#x} err={:#x}", (self.get_err)());
            }
            (self.fb_tex)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex, 0);
            let st3 = (self.check_fb)(GL_FRAMEBUFFER);
            eprintln!("diag0H after reattach status={st3:#x} err={:#x}", (self.get_err)());
            (fbo, tex)
        }
    }

    fn destroy(&self) {
        unsafe {
            wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut());
            wglDeleteContext(self.ctx);
            ReleaseDC(self.hwnd, self.dc);
            DestroyWindow(self.hwnd);
        }
    }
}

// ---------- shaping (same as varfix) ----------
#[derive(Clone, Copy)]
struct RunGlyph { gid: u16, x: f32, y: f32 }

fn shape_runs(font_bytes: &[u8], text: &str, px: f32, wght: Option<f32>, out_w: i32, out_h: i32) -> Vec<RunGlyph> {
    let face = ttf_parser::Face::parse(font_bytes, 0).expect("ttf face");
    let mut rb_face = rustybuzz::Face::from_slice(font_bytes, 0).expect("rb face");
    if let Some(w) = wght { rb_face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), w); }
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let glyphs = rustybuzz::shape(&rb_face, &[], buffer);
    let scale = px / face.units_per_em() as f32;
    let baseline = out_h as f32 * 0.62 - face.ascender() as f32 * scale;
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
    let _ = out_w;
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

    // --- A: context lifecycle + GPU surface + blob render ---
    let gl = GlCtx::create();
    if let Some(gs) = gl.get_string {
        let v = unsafe { gs(0x1F02) };
        if !v.is_null() {
            let s = unsafe { std::ffi::CStr::from_ptr(v as *const i8) }.to_string_lossy();
            println!("gl version={s}");
        }
    }
    println!("gl context created");
    let interface = skia_safe::gpu::ganesh::gl::make_win_interface::interfaces::make_win().expect("gl interface");
    println!("gl interface ok");
    let mut direct = skia_safe::gpu::ganesh::gl::direct_contexts::make_gl(interface, None::<&skia_safe::gpu::ContextOptions>).expect("direct context");
    println!("ganesh direct context ok");

    let runs = shape_runs(&dev, "हिंदी क्षत्रिय", 96.0, Some(700.0), CW, CH);
    let blob = blob700(&dev_path, &runs, 96.0);

    let make_surface = |gl: &GlCtx, direct: &mut skia_safe::gpu::DirectContext| -> (Surface, u32, u32) {
        let (fbo, tex) = gl.make_fbo(CW, CH);
        let info = skia_safe::gpu::gl::FramebufferInfo {
            fboid: fbo,
            format: GL_RGBA8,
            protected: skia_safe::gpu::Protected::No,
        };
        let rt = skia_safe::gpu::ganesh::gl::backend_render_targets::make_gl((CW, CH), None::<usize>, 8, info);
        let surface = skia_safe::gpu::surfaces::wrap_backend_render_target(
            direct,
            &rt,
            skia_safe::gpu::SurfaceOrigin::BottomLeft,
            ColorType::RGBA8888,
            None::<skia_safe::ColorSpace>,
            None,
        )
        .expect("gpu surface");
        (surface, fbo, tex)
    };

    let img_info = skia_safe::ImageInfo::new_n32_premul((CW, CH), None);
    let mut readback = vec![0u8; (CW * CH * 4) as usize];

    // Render once + readback + save (flip Y: GL origin bottom-left).
    {
        let (mut surface, fbo, tex) = make_surface(&gl, &mut direct);
        {
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &white());
        }
        let _ = direct.flush_and_submit();
        let ok = surface.read_pixels(&img_info, &mut readback, (CW * 4) as usize, (0, 0));
        println!("gpu readback ok={ok}");
        let mut flipped = Vec::with_capacity(readback.len());
        for row in readback.chunks_exact((CW * 4) as usize).rev() {
            flipped.extend_from_slice(row);
        }
        if let Some(img) = image::RgbaImage::from_vec(CW as u32, CH as u32, flipped) {
            let _ = img.save(out_dir.join("gl_F09_blob700_1080p.png"));
        }
        unsafe { (gl.del_fb)(1, &fbo) };
        unsafe { (gl.del_tex)(1, &tex) };
    }

    // --- B: timings (surface create on same ctx; separate submit/readback) ---
    let mut submit_samples = Vec::new();
    let mut read_samples = Vec::new();
    let (mut surface, fbo, tex) = make_surface(&gl, &mut direct);
    for _ in 0..100 {
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &white());
        let s = Instant::now();
        let _ = direct.flush_and_submit();
        submit_samples.push(s.elapsed().as_secs_f64() * 1000.0);
        let s = Instant::now();
        let ok = surface.read_pixels(&img_info, &mut readback, (CW * 4) as usize, (0, 0));
        assert!(ok);
        read_samples.push(s.elapsed().as_secs_f64() * 1000.0);
    }
    let (s_mean, s50, s95) = stats(submit_samples);
    let (r_mean, r50, r95) = stats(read_samples);
    println!("gpu submit mean={s_mean:.2} p50={s50:.2} p95={s95:.2}");
    println!("gpu readback mean={r_mean:.2} p50={r50:.2} p95={r95:.2}");
    unsafe { (gl.del_fb)(1, &fbo) };
    unsafe { (gl.del_tex)(1, &tex) };
    drop(surface);

    // Surface creation cost (20x create+drop on same context).
    let mut create_samples = Vec::new();
    for _ in 0..20 {
        let s = Instant::now();
        let (surface, fbo, tex) = make_surface(&gl, &mut direct);
        create_samples.push(s.elapsed().as_secs_f64() * 1000.0);
        drop(surface);
        unsafe { (gl.del_fb)(1, &fbo) };
        unsafe { (gl.del_tex)(1, &tex) };
    }
    let (c_mean, c50, c95) = stats(create_samples);
    println!("gpu surface-create mean={c_mean:.2} p50={c50:.2} p95={c95:.2}");

    // Repeated render loop (200 frames, same surface) — cleanup sanity.
    {
        let (mut surface, fbo, tex) = make_surface(&gl, &mut direct);
        for _ in 0..200 {
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
            canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &white());
            let _ = direct.flush_and_submit();
        }
        let err = unsafe { (gl.get_err)() };
        println!("gpu 200-frame loop done gl_error={err:#x}");
        unsafe { (gl.del_fb)(1, &fbo) };
        unsafe { (gl.del_tex)(1, &tex) };
    }

    // Context recreate smoke (loss recovery path at harness level).
    drop(direct);
    gl.destroy();
    let gl2 = GlCtx::create();
    let interface2 = skia_safe::gpu::ganesh::gl::make_win_interface::interfaces::make_win().expect("gl interface 2");
    let mut direct2 = skia_safe::gpu::ganesh::gl::direct_contexts::make_gl(interface2, None::<&skia_safe::gpu::ContextOptions>).expect("direct context 2");
    {
        let (mut surface, fbo, tex) = make_surface(&gl2, &mut direct2);
        let canvas = surface.canvas();
        canvas.clear(Color4f::new(0.0, 0.0, 0.0, 1.0));
        canvas.draw_text_blob(&blob, Point::new(0.0, 0.0), &white());
        let _ = direct2.flush_and_submit();
        let ok = surface.read_pixels(&img_info, &mut readback, (CW * 4) as usize, (0, 0));
        println!("gpu recreate render ok={ok}");
        unsafe { (gl2.del_fb)(1, &fbo) };
        unsafe { (gl2.del_tex)(1, &tex) };
    }
    drop(direct2);
    gl2.destroy();
    println!("gl context destroyed");

    let report = format!(
        "{{\n  \"submit\": {{\"ms\": {s_mean:.2}, \"p50\": {s50:.2}, \"p95\": {s95:.2}}},\n  \"readback\": {{\"ms\": {r_mean:.2}, \"p50\": {r50:.2}, \"p95\": {r95:.2}}},\n  \"surfaceCreate\": {{\"ms\": {c_mean:.2}, \"p50\": {c50:.2}, \"p95\": {c95:.2}}}\n}}\n"
    );
    std::fs::write(out_dir.join("results_gl.json"), report).unwrap();
    println!("wrote results_gl.json");
    let _ = EncodedImageFormat::PNG;
}
