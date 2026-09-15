//! Build script: compiles `ui/main.slint` (N1 shell + N2 kit fixture) via
//! slint-build. Sibling imports resolve relative to the .slint file.

fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui");
    println!("cargo::rerun-if-changed={}", dir.display());
    slint_build::compile(dir.join("main.slint"))
        .expect("main.slint must compile (N1 shell + N2 kit)");
}
