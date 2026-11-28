import { spawn } from "node:child_process";

// On this box the decoder's CUDA auto-probe can fail while Next.js is busy,
// falling back to multi-threaded CPU decoding that exhausts system memory
// ("memory allocation ... failed" / STATUS_STACK_BUFFER_OVERRUN).
// Force NVDEC so preview frames decode on the GPU instead.
// An explicitly set value always wins.
if (!process.env.OCTAVIUS_HWACCEL) {
  process.env.OCTAVIUS_HWACCEL = "cuda";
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
