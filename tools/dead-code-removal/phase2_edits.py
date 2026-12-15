#!/usr/bin/env python3
"""Marker-anchored Phase-2 source edits. Each splice asserts its markers occur
exactly once; aborts before writing that file on any mismatch."""
import os, sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def splice(path, start_marker, end_marker, replacement="", end_inclusive=False):
    p = os.path.join(REPO, path)
    txt = open(p, encoding="utf-8").read()
    if start_marker not in txt:
        print(f"SKIP (already applied) {path}: {start_marker[:50].encode('ascii','backslashreplace').decode()!r}")
        return
    assert txt.count(start_marker) == 1, f"{path}: start marker x{txt.count(start_marker)}: {start_marker[:60]}"
    i = txt.index(start_marker)
    j = txt.index(end_marker, i)
    if end_inclusive:
        j += len(end_marker)
    new = txt[:i] + replacement + txt[j:]
    open(p, "w", encoding="utf-8", newline="").write(new)
    print(f"SPLICED {path}: removed {txt[i:j].count(chr(10))} lines at {start_marker[:50].encode('ascii','backslashreplace').decode()!r}")


def drop_line(path, exact):
    p = os.path.join(REPO, path)
    txt = open(p, encoding="utf-8").read()
    if exact + "\n" not in txt:
        print(f"SKIP (already applied) {path}: {exact[:50]}")
        return
    assert txt.count(exact + "\n") == 1, f"{path}: line x{txt.count(exact + chr(10))}: {exact[:60]}"
    open(p, "w", encoding="utf-8", newline="").write(txt.replace(exact + "\n", "", 1))
    print(f"DROPPED LINE {path}: {exact[:60]}")


# --- muxer: remove mux_preencoded family (lines 409-567 at audit time) ---
splice("rust/export/crates/muxer/src/lib.rs",
       "    /// Mux pre-encoded packets with audio from a caller-owned",
       "    /// Write a run of numbered picture files")

# --- muxer capabilities: remove native trial-encode registration ---
drop_line("rust/export/crates/muxer/src/capabilities.rs", "mod native;")
drop_line("rust/export/crates/muxer/src/capabilities.rs", "    native::register_backends(&mut out);")

# --- runtime pipeline: imports (assert sole-use first) ---
pipe = "rust/export/crates/runtime/src/pipeline.rs"
txt = open(os.path.join(REPO, pipe), encoding="utf-8").read()
if "use ner_encoder::backend::" in txt and "Optional native encoder" in txt:
    for sym, want in (("VideoEncoderBackend", 1), ("ColorRequest", 2), ("EncoderRequest", 2), ("PacketFormat", 2), ("RateControlMode", 4)):
        assert txt.count(sym) == want, f"{sym}: expected {want}, got {txt.count(sym)}"
drop_line(pipe, "use ner_encoder::backend::{ColorRequest, EncoderRequest, PacketFormat, RateControlMode, VideoEncoderBackend};")
drop_line(pipe, "use ner_encoder::convert::{rgba_to_yuv420, MatrixCoefficients, Range as SampleRange};")
drop_line(pipe, "use ner_h264_backend::NativeH264Backend;")

# native request + backend open + conversion_matrix (dead after branch removal)
splice(pipe, "    // ── Optional native encoder", "    // ── Frame loop")

# frame-loop written block: keep only the ffmpeg stream/encoder arm
splice(pipe, "        let written = {", "        };\n        written.map_err",
       "        let written = {\n"
       "            let _timer = crate::profile::StageGuard::new(\"frame_encode_write\");\n"
       "            match stream.as_mut() {\n"
       "                Some(handle) => handle\n"
       "                    .write_frame(&rendered.rgba)\n"
       "                    .map_err(|e| format!(\"{e:#}\")),\n"
       "                None => encoder\n"
       "                    .encode_frame(&rendered.rgba, frame_idx)\n"
       "                    .map_err(|e| format!(\"{e}\")),\n"
       "            }\n")

# flush block
splice(pipe, "    if let Some(backend) = native_backend.as_mut() {", "    let mux_result = {")

# mux branch: drop if-arm, keep else (stream/ffmpeg) arm, drop duplicate close
splice(pipe, "        if native_backend.is_some() {", "        } else {\n")
splice(pipe, "        }\n        }\n    };\n    // Any error below", "    // Any error below",
       "        }\n    };\n")

# --- perception test: remove grouping import + section-1 tests ---
tst = "apps/editor-ui/tests/browser-window-perception.test.ts"
splice(tst, "import {\n\tACTION_GROUPS,", "\n} from \"../src/features/browser-agent/grouping\";\n", "")
splice(tst, "// --- 1. the panel and the agent agree", "// --- 2. ownership is a state machine")
print("ALL SPLICESS OK")
