import { CAPTION_BACKEND } from "@/constants/api";

const BACKEND_BASE = CAPTION_BACKEND.BASE_URL;

export async function checkBackendHealth(): Promise<boolean> {
  try {
    const res = await fetch(`${BACKEND_BASE}${CAPTION_BACKEND.HEALTH}`, {
      signal: AbortSignal.timeout(3000),
    });
    return res.ok;
  } catch {
    return false;
  }
}

export async function ensureBackendRunning(): Promise<{
  ready: boolean;
  message: string;
}> {
  // 1. Check if already running
  if (await checkBackendHealth()) {
    return { ready: true, message: "Caption engine is running." };
  }

  // 2. Not running — ask the Next.js API route to start it
  try {
    const res = await fetch("/api/caption-backend", { method: "POST" });
    const data = await res.json();

    if (data.status === "running") {
      return { ready: true, message: data.message || "Caption engine started." };
    }

    if (data.status === "starting") {
      // Backend was spawned but not yet ready — poll until ready
      for (let i = 0; i < 20; i++) {
        await new Promise((r) => setTimeout(r, 1000));
        if (await checkBackendHealth()) {
          return { ready: true, message: "Caption engine started." };
        }
      }
      return {
        ready: false,
        message: "Caption engine started but is not responding yet. Please try again in a moment.",
      };
    }

    return {
      ready: false,
      message: data.message || "Could not start caption engine.",
    };
  } catch {
    return {
      ready: false,
      message:
        "Could not reach the caption engine starter. Make sure the backend directory exists at power-word-detection/.",
    };
  }
}
