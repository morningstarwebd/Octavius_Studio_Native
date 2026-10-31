//! Safe, zero-cost Rust abstractions over ONNX Runtime 1.17+ C-ABI with DirectML & CPU fallback.

use std::ffi::{c_char, c_void, CStr, CString};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;
use std::sync::Arc;

use libloading::{Library, Symbol};

use crate::error::{MaskError, MaskResult};
use crate::ort_probe::probe_onnxruntime;

pub type OrtStatus = c_void;
pub type OrtEnv = c_void;
pub type OrtSession = c_void;
pub type OrtSessionOptions = c_void;
pub type OrtMemoryInfo = c_void;
pub type OrtValue = c_void;
pub type OrtRunOptions = c_void;

#[repr(C)]
pub struct OrtApiBase {
    pub get_api: unsafe extern "C" fn(version: u32) -> *const OrtApiTable,
    pub get_version_string: unsafe extern "C" fn() -> *const c_char,
}

pub type OrtGetApiBaseFn = unsafe extern "C" fn() -> *const OrtApiBase;
pub type OrtAppendDmlFn = unsafe extern "C" fn(opts: *mut OrtSessionOptions, device_id: i32) -> *mut OrtStatus;

#[repr(C)]
pub struct OrtApiTable {
    pub raw: [*const c_void; 280],
}

impl OrtApiTable {
    #[inline(always)]
    pub unsafe fn get_error_message(&self, status: *const OrtStatus) -> String {
        let fn_ptr: unsafe extern "C" fn(*const OrtStatus) -> *const c_char = std::mem::transmute(self.raw[2]);
        let ptr = fn_ptr(status);
        if ptr.is_null() {
            "unknown onnxruntime error".to_string()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }

    #[inline(always)]
    pub unsafe fn release_status(&self, status: *mut OrtStatus) {
        if !status.is_null() {
            let fn_ptr: unsafe extern "C" fn(*mut OrtStatus) = std::mem::transmute(self.raw[93]);
            fn_ptr(status);
        }
    }

    #[inline(always)]
    pub unsafe fn check_status(&self, status: *mut OrtStatus) -> MaskResult<()> {
        if status.is_null() {
            Ok(())
        } else {
            let msg = self.get_error_message(status);
            self.release_status(status);
            Err(MaskError::InvalidMatte(format!("ONNX Runtime error: {}", msg)))
        }
    }

    #[inline(always)]
    pub unsafe fn create_env(&self, log_id: &str) -> MaskResult<*mut OrtEnv> {
        let c_id = CString::new(log_id).unwrap();
        let fn_ptr: unsafe extern "C" fn(u32, *const c_char, *mut *mut OrtEnv) -> *mut OrtStatus =
            std::mem::transmute(self.raw[3]);
        let mut out = ptr::null_mut();
        self.check_status(fn_ptr(3, c_id.as_ptr(), &mut out))?;
        Ok(out)
    }

    #[inline(always)]
    pub unsafe fn release_env(&self, env: *mut OrtEnv) {
        if !env.is_null() {
            let fn_ptr: unsafe extern "C" fn(*mut OrtEnv) = std::mem::transmute(self.raw[92]);
            fn_ptr(env);
        }
    }

    #[inline(always)]
    pub unsafe fn create_session_options(&self) -> MaskResult<*mut OrtSessionOptions> {
        let fn_ptr: unsafe extern "C" fn(*mut *mut OrtSessionOptions) -> *mut OrtStatus =
            std::mem::transmute(self.raw[10]);
        let mut out = ptr::null_mut();
        self.check_status(fn_ptr(&mut out))?;
        Ok(out)
    }

    #[inline(always)]
    pub unsafe fn release_session_options(&self, opts: *mut OrtSessionOptions) {
        if !opts.is_null() {
            let fn_ptr: unsafe extern "C" fn(*mut OrtSessionOptions) = std::mem::transmute(self.raw[100]);
            fn_ptr(opts);
        }
    }

    #[inline(always)]
    pub unsafe fn set_intra_op_num_threads(&self, opts: *mut OrtSessionOptions, threads: i32) -> MaskResult<()> {
        let fn_ptr: unsafe extern "C" fn(*mut OrtSessionOptions, i32) -> *mut OrtStatus =
            std::mem::transmute(self.raw[24]);
        self.check_status(fn_ptr(opts, threads))
    }

    #[inline(always)]
    pub unsafe fn create_session(
        &self,
        env: *const OrtEnv,
        path: &Path,
        opts: *const OrtSessionOptions,
    ) -> MaskResult<*mut OrtSession> {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let fn_ptr: unsafe extern "C" fn(*const OrtEnv, *const u16, *const OrtSessionOptions, *mut *mut OrtSession) -> *mut OrtStatus =
            std::mem::transmute(self.raw[7]);
        let mut out = ptr::null_mut();
        self.check_status(fn_ptr(env, wide.as_ptr(), opts, &mut out))?;
        Ok(out)
    }

    #[inline(always)]
    pub unsafe fn release_session(&self, sess: *mut OrtSession) {
        if !sess.is_null() {
            let fn_ptr: unsafe extern "C" fn(*mut OrtSession) = std::mem::transmute(self.raw[95]);
            fn_ptr(sess);
        }
    }

    #[inline(always)]
    pub unsafe fn create_cpu_memory_info(&self) -> MaskResult<*mut OrtMemoryInfo> {
        let fn_ptr: unsafe extern "C" fn(u32, u32, *mut *mut OrtMemoryInfo) -> *mut OrtStatus =
            std::mem::transmute(self.raw[69]);
        let mut out = ptr::null_mut();
        self.check_status(fn_ptr(0, 0, &mut out))?;
        Ok(out)
    }

    #[inline(always)]
    pub unsafe fn release_memory_info(&self, mem: *mut OrtMemoryInfo) {
        if !mem.is_null() {
            let fn_ptr: unsafe extern "C" fn(*mut OrtMemoryInfo) = std::mem::transmute(self.raw[94]);
            fn_ptr(mem);
        }
    }

    #[inline(always)]
    pub unsafe fn create_tensor_f32(
        &self,
        mem: *const OrtMemoryInfo,
        data: &mut [f32],
        shape: &[i64],
    ) -> MaskResult<*mut OrtValue> {
        let fn_ptr: unsafe extern "C" fn(
            *const OrtMemoryInfo,
            *mut c_void,
            usize,
            *const i64,
            usize,
            u32,
            *mut *mut OrtValue,
        ) -> *mut OrtStatus = std::mem::transmute(self.raw[49]);
        let mut out = ptr::null_mut();
        // 1 = ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT
        self.check_status(fn_ptr(
            mem,
            data.as_mut_ptr() as *mut c_void,
            data.len() * std::mem::size_of::<f32>(),
            shape.as_ptr(),
            shape.len(),
            1,
            &mut out,
        ))?;
        Ok(out)
    }

    #[inline(always)]
    pub unsafe fn create_tensor_i32(
        &self,
        mem: *const OrtMemoryInfo,
        data: &mut [i32],
        shape: &[i64],
    ) -> MaskResult<*mut OrtValue> {
        let fn_ptr: unsafe extern "C" fn(
            *const OrtMemoryInfo,
            *mut c_void,
            usize,
            *const i64,
            usize,
            u32,
            *mut *mut OrtValue,
        ) -> *mut OrtStatus = std::mem::transmute(self.raw[49]);
        let mut out = ptr::null_mut();
        // 6 = ONNX_TENSOR_ELEMENT_DATA_TYPE_INT32
        self.check_status(fn_ptr(
            mem,
            data.as_mut_ptr() as *mut c_void,
            data.len() * std::mem::size_of::<i32>(),
            shape.as_ptr(),
            shape.len(),
            6,
            &mut out,
        ))?;
        Ok(out)
    }

    #[inline(always)]
    pub unsafe fn get_tensor_mutable_data_f32(&self, val: *mut OrtValue) -> MaskResult<*mut f32> {
        let fn_ptr: unsafe extern "C" fn(*mut OrtValue, *mut *mut c_void) -> *mut OrtStatus =
            std::mem::transmute(self.raw[51]);
        let mut out = ptr::null_mut();
        self.check_status(fn_ptr(val, &mut out))?;
        Ok(out as *mut f32)
    }

    #[inline(always)]
    pub unsafe fn release_value(&self, val: *mut OrtValue) {
        if !val.is_null() {
            let fn_ptr: unsafe extern "C" fn(*mut OrtValue) = std::mem::transmute(self.raw[96]);
            fn_ptr(val);
        }
    }

    #[inline(always)]
    pub unsafe fn run(
        &self,
        sess: *mut OrtSession,
        in_names: &[*const c_char],
        inputs: &[*const OrtValue],
        out_names: &[*const c_char],
        outputs: &mut [*mut OrtValue],
    ) -> MaskResult<()> {
        let fn_ptr: unsafe extern "C" fn(
            *mut OrtSession,
            *const OrtRunOptions,
            *const *const c_char,
            *const *const OrtValue,
            usize,
            *const *const c_char,
            usize,
            *mut *mut OrtValue,
        ) -> *mut OrtStatus = std::mem::transmute(self.raw[9]);
        self.check_status(fn_ptr(
            sess,
            ptr::null(),
            in_names.as_ptr(),
            inputs.as_ptr(),
            inputs.len(),
            out_names.as_ptr(),
            out_names.len(),
            outputs.as_mut_ptr(),
        ))
    }
}

/// Shared runtime context holding dynamic library and OrtApi handle.
pub struct OrtContext {
    pub api: &'static OrtApiTable,
    pub append_dml_fn: Option<OrtAppendDmlFn>,
    pub env: *mut OrtEnv,
    pub mem_info: *mut OrtMemoryInfo,
    _lib: Library,
}

unsafe impl Send for OrtContext {}
unsafe impl Sync for OrtContext {}

impl Drop for OrtContext {
    fn drop(&mut self) {
        unsafe {
            if !self.mem_info.is_null() {
                self.api.release_memory_info(self.mem_info);
                self.mem_info = ptr::null_mut();
            }
            if !self.env.is_null() {
                self.api.release_env(self.env);
                self.env = ptr::null_mut();
            }
        }
    }
}

impl OrtContext {
    pub fn load() -> MaskResult<Arc<Self>> {
        let info = probe_onnxruntime()?;
        unsafe {
            let lib = Library::new(&info.path)
                .map_err(|e| MaskError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;

            let get_api_base: Symbol<OrtGetApiBaseFn> = lib
                .get(b"OrtGetApiBase")
                .map_err(|e| MaskError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, e.to_string())))?;

            let base = get_api_base();
            if base.is_null() {
                return Err(MaskError::InvalidMatte("OrtGetApiBase returned null".into()));
            }

            let api_ptr = ((*base).get_api)(17);
            if api_ptr.is_null() {
                return Err(MaskError::InvalidMatte("OrtGetApi(17) returned null".into()));
            }

            let api: &'static OrtApiTable = &*api_ptr;
            let dml_symbol = lib.get::<OrtAppendDmlFn>(b"OrtSessionOptionsAppendExecutionProvider_DML").ok();
            let append_dml_fn = dml_symbol.map(|s| *s);

            let env = api.create_env("OctaviusMaskIntelligence")?;
            let mem_info = api.create_cpu_memory_info()?;

            Ok(Arc::new(Self {
                _lib: lib,
                api,
                append_dml_fn,
                env,
                mem_info,
            }))
        }
    }

    pub fn create_session(self: &Arc<Self>, model_path: &Path, prefer_gpu: bool) -> MaskResult<(NativeOrtSession, bool)> {
        unsafe {
            let mut used_gpu = false;
            let opts = self.api.create_session_options()?;
            self.api.set_intra_op_num_threads(opts, 4)?;

            if prefer_gpu {
                if let Some(append_dml) = self.append_dml_fn {
                    let st = append_dml(opts, 0);
                    if st.is_null() {
                        used_gpu = true;
                    } else {
                        self.api.release_status(st);
                    }
                }
            }

            // Attempt session creation (with GPU if available)
            match self.api.create_session(self.env, model_path, opts) {
                Ok(sess) => {
                    self.api.release_session_options(opts);
                    Ok((NativeOrtSession {
                        ctx: Arc::clone(self),
                        session: sess,
                    }, used_gpu))
                }
                Err(_e) if used_gpu => {
                    // Fall back to clean CPU session
                    self.api.release_session_options(opts);
                    let cpu_opts = self.api.create_session_options()?;
                    self.api.set_intra_op_num_threads(cpu_opts, 4)?;
                    let sess = self.api.create_session(self.env, model_path, cpu_opts)?;
                    self.api.release_session_options(cpu_opts);
                    Ok((NativeOrtSession {
                        ctx: Arc::clone(self),
                        session: sess,
                    }, false))
                }
                Err(e) => {
                    self.api.release_session_options(opts);
                    Err(e)
                }
            }
        }
    }
}

pub struct NativeOrtSession {
    ctx: Arc<OrtContext>,
    pub session: *mut OrtSession,
}

unsafe impl Send for NativeOrtSession {}
unsafe impl Sync for NativeOrtSession {}

impl Drop for NativeOrtSession {
    fn drop(&mut self) {
        unsafe {
            if !self.session.is_null() {
                self.ctx.api.release_session(self.session);
                self.session = ptr::null_mut();
            }
        }
    }
}
