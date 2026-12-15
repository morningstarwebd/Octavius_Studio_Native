use std::path::Path;

fn main() {
    let src = Path::new("src");
    let scalar = [
        "denoise.c", "rnn.c", "pitch.c", "kiss_fft.c", "celt_lpc.c", "nnet.c",
        "nnet_default.c", "parse_lpcnet_weights.c", "rnnoise_data.c", "rnnoise_tables.c",
    ];
    let mut b = cc::Build::new();
    b.files(scalar.iter().map(|f| src.join(f)))
        .include("include")
        .include(src)
        .opt_level(3)
        .warnings(false);
    if cfg!(target_arch = "x86_64") {
        // SIMD variants are separate translation units with their own flags.
        let mut sse = cc::Build::new();
        sse.file(src.join("x86/nnet_sse4_1.c")).include("include").include(src).opt_level(3).warnings(false);
        let mut avx = cc::Build::new();
        avx.file(src.join("x86/nnet_avx2.c")).include("include").include(src).opt_level(3).warnings(false);
        let mut rtcd = cc::Build::new();
        rtcd.files([src.join("x86/x86_dnn_map.c"), src.join("x86/x86cpu.c")])
            .include("include").include(src).opt_level(3).warnings(false);
        if cfg!(target_env = "msvc") {
            sse.flag("/arch:AVX2").define("__SSE4_1__", "1");
            avx.flag("/arch:AVX2").define("__AVX2__", "1");
        } else {
            sse.flag("-msse4.1");
            avx.flag("-mavx2");
        }
        sse.compile("rnnoise_sse41");
        avx.compile("rnnoise_avx2");
        rtcd.compile("rnnoise_rtcd");
    }
    b.compile("rnnoise");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=include");
}
