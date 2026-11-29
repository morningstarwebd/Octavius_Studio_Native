import { spawn } from "node:child_process";
import { findLibclangDir } from "./libclang-path.mjs";

// Force software decoding for local dev.
//
// The old value "cuda" was a workaround for an OOM caused by unbounded
// `-threads 0` CPU decoding. That root cause is fixed in the decoder now
// (bounded 1..=4 threads), so the workaround is obsolete. Forcing CUDA is
// actively harmful here: the shell crashed twice with 0xe0000008 (commit
// limit) and ffmpeg crashed twice inside nvcuda64.dll / nvcuvid.dll with
// 0xc0000005 while this override was set. The engine's measured policy is
// software-by-default; hardware decode stays an explicit opt-in only.
if (!process.env.OCTAVIUS_HWACCEL) {
  process.env.OCTAVIUS_HWACCEL = "none";
}

// whisper-rs-sys runs bindgen at build time; bindgen panics without a real
// libclang. The environment may point at a %TEMP% path that was cleaned up,
// so resolve it to a directory that actually contains the library.
const libclangDir = findLibclangDir();
if (libclangDir) {
  if (process.env.LIBCLANG_PATH !== libclangDir) {
    console.log(`[dev] LIBCLANG_PATH -> ${libclangDir}`);
  }
  process.env.LIBCLANG_PATH = libclangDir;
} else {
  console.warn("[dev] no libclang found; install LLVM or set LIBCLANG_PATH " +
    "to a directory containing libclang.dll (whisper-rs-sys needs it to build)");
}

const child = spawn("tauri", ["dev"], {
  stdio: "inherit",
  shell: true,
});

for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => {
    if (!child.killed) child.kill(signal);
  });
}

child.on("error", (err) => {
  console.error("[dev] failed to start tauri:", err);
  process.exit(1);
});

child.on("exit", (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
  } else {
    process.exit(code ?? 0);
  }
});
