"""Decode a demo MP4 to half-resolution RGB frames (analysis tooling)."""
import os
import subprocess

import numpy as np

FFMPEG = r"C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffmpeg.exe"
DEFAULT_DIR = r"C:\Users\jishu\AppData\Local\Temp\opencode\motioncaption_presets\presets"
W, H = 250, 155


def decode(index, videos_dir=DEFAULT_DIR):
    path = os.path.join(videos_dir, f"{index}.mp4")
    if not os.path.exists(path):
        raise FileNotFoundError(path)
    cmd = [FFMPEG, "-v", "error", "-i", path, "-vf", f"scale={W}:{H}",
           "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    raw = subprocess.check_output(cmd)
    return np.frombuffer(raw, np.uint8).reshape(-1, H, W, 3).copy()
