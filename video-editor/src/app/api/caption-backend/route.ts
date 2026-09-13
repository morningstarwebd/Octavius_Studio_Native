/**
 * Next.js API route: POST /api/caption-backend
 *
 * Spawns the Python caption engine (power-word-detection) in the background
 * when the editor needs it. If the backend is already running on port 8000,
 * returns immediately. Otherwise creates venv if needed, installs deps,
 * spawns uvicorn and polls until ready.
 */
import { NextResponse } from "next/server";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, appendFileSync } from "node:fs";
import path from "node:path";
import os from "node:os";
import net from "node:net";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

const BACKEND_PORT = 8000;

function pingPort(port: number, host: string): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = new net.Socket();
    const done = () => { socket.destroy(); resolve(true); };
    const fail = () => { socket.destroy(); resolve(false); };
    socket.setTimeout(800);
    socket.once("connect", done);
    socket.once("timeout", fail);
    socket.once("error", fail);
    socket.connect(port, host);
  });
}

function findSystemPython(): string {
  const isWin = os.platform() === "win32";
  const probes = isWin ? ["python", "py", "python3"] : ["python3", "python"];
  for (const p of probes) {
    const r = spawnSync(p, ["--version"], { stdio: "ignore" });
    if (r.status === 0) return p;
  }
  return probes[0];
}

function getVenvPython(serviceDir: string): string {
  return os.platform() === "win32"
    ? path.join(serviceDir, "venv", "Scripts", "python.exe")
    : path.join(serviceDir, "venv", "bin", "python");
}

export async function POST() {
  // 1. Already running?
  const already = await pingPort(BACKEND_PORT, "127.0.0.1");
  if (already) {
    return NextResponse.json({
      status: "running",
      message: "Caption engine is already running.",
    });
  }

  // 2. Locate the backend directory
  const cwd = process.cwd();
  const candidates = [
    path.resolve(cwd, "..", "power-word-detection"),
    path.resolve(cwd, "power-word-detection"),
    path.resolve(cwd, "..", "..", "power-word-detection"),
    path.resolve(cwd, "..", "..", "..", "power-word-detection"),
  ];
  const serviceDir = candidates.find((c) => existsSync(path.join(c, "backend", "main.py")));
  if (!serviceDir) {
    return NextResponse.json(
      {
        status: "error",
        message:
          "Caption engine directory (power-word-detection/) not found. " +
          "Make sure it exists next to the video-editor directory.",
      },
      { status: 404 },
    );
  }

  // 3. Log file for debugging
  const logDir = path.join(serviceDir, "logs");
  try { mkdirSync(logDir, { recursive: true }); } catch { /* ignore */ }
  const logPath = path.join(logDir, "editor-spawn.log");
  const logLine = (msg: string) => {
    try { appendFileSync(logPath, `[${new Date().toISOString()}] ${msg}\n`); } catch { /* ignore */ }
  };

  // 4. Create venv if missing
  const venvPython = getVenvPython(serviceDir);
  if (!existsSync(venvPython)) {
    logLine("venv not found, creating virtual environment...");
    const sysPython = findSystemPython();
    const createVenv = spawnSync(sysPython, ["-m", "venv", "venv"], {
      cwd: serviceDir,
      timeout: 60000,
      stdio: ["ignore", "pipe", "pipe"],
      shell: os.platform() === "win32",
    });
    if (createVenv.status !== 0) {
      const err = createVenv.stderr?.toString() || "unknown error";
      logLine(`failed to create venv: ${err}`);
      return NextResponse.json(
        { status: "error", message: `Failed to create virtual environment: ${err.slice(-300)}` },
        { status: 500 },
      );
    }
    logLine("venv created successfully");
  }

  // 5. Install dependencies into venv
  const pip = os.platform() === "win32"
    ? path.join(serviceDir, "venv", "Scripts", "pip.exe")
    : path.join(serviceDir, "venv", "bin", "pip");

  logLine("installing dependencies...");
  const pipInstall = spawnSync(pip, ["install", "-r", "requirements.txt"], {
    cwd: serviceDir,
    timeout: 600000, // 10 min for heavy installs like torch
    stdio: ["ignore", "pipe", "pipe"],
    shell: os.platform() === "win32",
  });
  if (pipInstall.status !== 0) {
    const pipErr = pipInstall.stderr?.toString() || "unknown error";
    logLine(`pip install failed: ${pipErr}`);
    return NextResponse.json(
      { status: "error", message: `Failed to install dependencies: ${pipErr.slice(-300)}` },
      { status: 500 },
    );
  }
  logLine("dependencies installed");

  // 6. Spawn the backend using venv python
  const env = { ...process.env, PYTHONUNBUFFERED: "1" };
  const args = [
    "-m", "uvicorn", "backend.main:app",
    "--host", "127.0.0.1",
    "--port", String(BACKEND_PORT),
  ];

  logLine(`spawning ${venvPython} ${args.join(" ")} in ${serviceDir}`);
  const child = spawn(venvPython, args, {
    cwd: serviceDir,
    env,
    detached: true,
    stdio: ["ignore", "pipe", "pipe"],
    windowsHide: true,
  });
  child.unref();

  let stderrOutput = "";
  child.stdout?.on("data", (b) => logLine(`stdout: ${b.toString()}`));
  child.stderr?.on("data", (b) => {
    const msg = b.toString();
    stderrOutput += msg;
    logLine(`stderr: ${msg}`);
  });
  child.on("exit", (code, sig) => logLine(`child exited code=${code} signal=${sig}`));
  child.on("error", (err) => logLine(`spawn error: ${err.message}`));

  // 7. Poll until the backend responds (cold start can take 10-30s)
  const maxAttempts = 60; // 60 * 1s = 60s
  for (let i = 0; i < maxAttempts; i++) {
    await new Promise((r) => setTimeout(r, 1000));
    const up = await pingPort(BACKEND_PORT, "127.0.0.1");
    if (up) {
      logLine(`caption engine responded on port ${BACKEND_PORT} after ${i + 1}s`);
      return NextResponse.json({
        status: "running",
        message: "Caption engine started successfully.",
      });
    }
  }

  logLine(`caption engine did not respond on port ${BACKEND_PORT} within ${maxAttempts}s`);
  const hint = stderrOutput ? `\nBackend output:\n${stderrOutput.slice(-500)}` : "";
  return NextResponse.json(
    {
      status: "error",
      message:
        `Caption engine did not start within ${maxAttempts}s. Check logs at ${logPath}${hint}`,
    },
    { status: 504 },
  );
}

export async function GET() {
  const running = await pingPort(BACKEND_PORT, "127.0.0.1");
  return NextResponse.json({ running, port: BACKEND_PORT });
}
