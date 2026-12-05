#!/usr/bin/env bash
# Media Lifecycle Scalability — same-file stage benchmark.
#
# DESIGN RULE: this script does not simulate any application stage it can call.
# The copy+hash and the probe are executed by the SHIPPED Rust functions via
# `cargo run --example media_ingest_bench`, because a `tee | sha256sum` pipeline
# is a different program with a different number. Only the FFmpeg stages, which
# the shell genuinely owns, are run here with the application's exact arguments.
#
# Usage:
#   scripts/media-lifecycle-bench.sh <media-file> [options]
#
# Options:
#   --base <dir>     PARENT directory on the SAME VOLUME as project storage.
#                    This script never deletes it: each run creates its own
#                    `run-XXXXXX` child inside it and removes only that child.
#                    (default: <appdata>/studio.octavius.editor/bench-scratch)
#   --iters <n>      warm iterations for the ingest stages (default 3)
#   --cold           single iteration only; run after a reboot for a true cold
#                    cache. Warm and cold must be reported separately.
#   --json <path>    also write the summary as JSON
#   -h, --help
#
# Every failure is fatal (`set -euo pipefail`) and every scratch path is removed
# by an EXIT trap, so a failed measurement can never be mistaken for a result.

set -euo pipefail

die() { printf 'error: %s\n' "$*" >&2; exit 1; }
now_ms() { date +%s%N | cut -b1-13; }

SRC=""
BASE=""
ITERS=3
COLD=0
JSON_OUT=""

while [ $# -gt 0 ]; do
  case "$1" in
    --base) BASE="${2:-}"; [ -n "$BASE" ] || die "--base needs a value"; shift 2 ;;
    --iters) ITERS="${2:-}"; [ -n "$ITERS" ] || die "--iters needs a value"; shift 2 ;;
    --cold) COLD=1; shift ;;
    --json) JSON_OUT="${2:-}"; [ -n "$JSON_OUT" ] || die "--json needs a value"; shift 2 ;;
    -h|--help) sed -n '2,30p' "$0"; exit 0 ;;
    -*) die "unknown option: $1" ;;
    *) [ -z "$SRC" ] || die "unexpected extra argument: $1"; SRC="$1"; shift ;;
  esac
done

[ -n "$SRC" ] || die "usage: $0 <media-file> [--base <dir>] [--iters N] [--cold] [--json <path>]"
[ -f "$SRC" ] || die "not a file: $SRC"
[ -r "$SRC" ] || die "not readable: $SRC"

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# ---- toolchain discovery (explicit, not PATH-lucky) ---------------------
FFMPEG="$REPO_ROOT/apps/desktop/src-tauri/ffmpeg-9.0.2-essentials_build/bin/ffmpeg.exe"
FFPROBE="$REPO_ROOT/apps/desktop/src-tauri/ffmpeg-9.0.2-essentials_build/bin/ffprobe.exe"
[ -x "$FFMPEG" ] || FFMPEG="$REPO_ROOT/rust/export/crates/decoder/ffmpeg-9.0.2-essentials_build/bin/ffmpeg.exe"
[ -x "$FFPROBE" ] || FFPROBE="$REPO_ROOT/rust/export/crates/decoder/ffmpeg-9.0.2-essentials_build/bin/ffprobe.exe"
[ -x "$FFMPEG" ] || die "ffmpeg not found (looked in apps/desktop/src-tauri and rust/export/crates/decoder)"
[ -x "$FFPROBE" ] || die "ffprobe not found (looked in apps/desktop/src-tauri and rust/export/crates/decoder)"

BENCH_BIN="$REPO_ROOT/rust/engine/target/release/examples/media_ingest_bench.exe"
# This repo sets CARGO_TARGET_DIR, so the example does not land under the
# crate's own target/. Resolve it rather than guessing.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
  case "$CARGO_TARGET_DIR" in
    /*|[A-Za-z]:[\\/]*) TARGET_ROOT="$CARGO_TARGET_DIR" ;;
    *) TARGET_ROOT="$REPO_ROOT/$CARGO_TARGET_DIR" ;;
  esac
  BENCH_BIN="$TARGET_ROOT/release/examples/media_ingest_bench.exe"
fi
if [ ! -x "$BENCH_BIN" ]; then
  echo "building media_ingest_bench (release)..." >&2
  ( cd "$REPO_ROOT/rust/engine" && cargo build --release -p octavius-app --example media_ingest_bench ) >&2 \
    || die "failed to build media_ingest_bench"
fi
[ -x "$BENCH_BIN" ] || die "bench binary missing after build: $BENCH_BIN"

# ---- scratch on the project volume --------------------------------------
if [ -z "$BASE" ]; then
  APPDATA_DIR="${APPDATA:-$HOME/AppData/Roaming}/studio.octavius.editor"
  BASE="$APPDATA_DIR/bench-scratch"
fi
mkdir -p "$BASE" || die "cannot create base dir: $BASE"

WORK="$(mktemp -d "$BASE/run-XXXXXX")" || die "cannot create scratch dir under $BASE"
cleanup() {
  rm -rf "$WORK" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

[ "$COLD" -eq 1 ] && ITERS=1

SRC_ABS="$(cd "$(dirname "$SRC")" && pwd)/$(basename "$SRC")"
BYTES="$(wc -c < "$SRC_ABS" | tr -d ' ')"
[ "$BYTES" -gt 0 ] || die "zero-byte source: $SRC_ABS"

echo "=== media-lifecycle-bench ==="
echo "source      : $SRC_ABS"
echo "source_bytes: $BYTES ($(awk -v b="$BYTES" 'BEGIN{printf "%.1f", b/1048576}') MiB)"
echo "scratch     : $WORK  (same volume as project storage)"
echo "mode        : $([ "$COLD" -eq 1 ] && echo 'cold (single pass)' || echo "warm ($ITERS iterations)")"
echo

# ---- 1..3  ingest (real path) + probe on the STORED copy ---------------
echo "--- ingest (shipped copy_and_hash_staged) + probe on stored copy ---"
BENCH_OUT="$WORK/ingest.txt"
"$BENCH_BIN" "$SRC_ABS" --base "$WORK/ingest" --iters "$ITERS" --project bench \
  > "$BENCH_OUT" 2>&1 || { cat "$BENCH_OUT" >&2; die "media_ingest_bench failed"; }
cat "$BENCH_OUT"

# ---- 4  probe of the SOURCE (for contrast, explicitly labelled) --------
t0=$(now_ms)
"$FFPROBE" -v error -print_format json -show_format -show_streams "$SRC_ABS" > "$WORK/probe_src.json" 2>/dev/null
t1=$(now_ms)
PROBE_SRC_MS=$((t1 - t0))
HAS_AUDIO=$(grep -c '"codec_type": "audio"' "$WORK/probe_src.json" 2>/dev/null || true)
[ -n "$HAS_AUDIO" ] || HAS_AUDIO=0
echo
echo "--- ffprobe (source, for contrast; the app probes the stored copy) ---"
echo "probe_source_ms: $PROBE_SRC_MS  audio_streams=$HAS_AUDIO"

# ---- 5  audio extraction, then the REAL content-addressed publish ------
AUDIO_EXTRACT_MS=0
AUDIO_PUBLISH_MS=0
WAV_BYTES=0
if [ "$HAS_AUDIO" -gt 0 ]; then
  WAV="$WORK/audio.wav"
  echo
  echo "--- audio extraction (exact app args: -vn -c:a pcm_s16le -ar 48000 -ac 2) ---"
  t0=$(now_ms)
  "$FFMPEG" -hide_banner -loglevel error -y -i "$SRC_ABS" -vn -c:a pcm_s16le -ar 48000 -ac 2 "$WAV" \
    || die "ffmpeg audio extraction failed"
  t1=$(now_ms)
  AUDIO_EXTRACT_MS=$((t1 - t0))
  WAV_BYTES="$(wc -c < "$WAV" | tr -d ' ')"
  echo "audio_extract_ms: $AUDIO_EXTRACT_MS  wav_bytes=$WAV_BYTES ($(awk -v b="$WAV_BYTES" 'BEGIN{printf "%.1f", b/1048576}') MiB)"

  echo
  echo "--- audio publish (shipped content-addressed ingest of the WAV) ---"
  AUDIO_OUT="$WORK/audio.txt"
  "$BENCH_BIN" "$WAV" --base "$WORK/audio" --iters 1 --project audio \
    > "$AUDIO_OUT" 2>&1 || { cat "$AUDIO_OUT" >&2; die "audio publish bench failed"; }
  cat "$AUDIO_OUT"
  AUDIO_PUBLISH_MS=$(awk -F'ingest_miss=' '/^iter 0:/{split($2,a," "); print a[1]+0}' "$AUDIO_OUT")
  [ -n "$AUDIO_PUBLISH_MS" ] || AUDIO_PUBLISH_MS=0
fi

# ---- 6  durable write ceiling on THIS volume --------------------------
echo
echo "--- durable write ceiling (fsync, same volume) ---"
BLOCKS=$(( (BYTES + 4194303) / 4194304 ))
WR_BYTES=$(( BLOCKS * 4194304 ))
t0=$(now_ms)
dd if=/dev/zero of="$WORK/wr.bin" bs=4194304 count="$BLOCKS" conv=fsync 2>/dev/null \
  || die "dd write benchmark failed"
t1=$(now_ms)
WR_MS=$((t1 - t0))
ACTUAL_WR="$(wc -c < "$WORK/wr.bin" | tr -d ' ')"
[ "$ACTUAL_WR" -eq "$WR_BYTES" ] || die "dd wrote $ACTUAL_WR bytes, expected $WR_BYTES"
WR_MIBPS=$(awk -v b="$ACTUAL_WR" -v m="$WR_MS" 'BEGIN{ if (m>0) printf "%.1f", (b/1048576)/(m/1000.0); else print "inf"}')
echo "write_bytes=$ACTUAL_WR  write_ms=$WR_MS  write_MiBps=$WR_MIBPS"

# ---- 7  summary -------------------------------------------------------
INGEST_MEDIAN_MS=$(awk -F'ingest_miss=' '/^median/{split($2,a," "); print a[1]+0}' "$BENCH_OUT")
PROBE_MEDIAN_MS=$(awk -F'probe=' '/^median/{split($2,a," "); print a[1]+0}' "$BENCH_OUT")
INGEST_FIRST_MS=$(awk -F'ingest_miss=' '/^iter 0:/{split($2,a," "); print a[1]+0}' "$BENCH_OUT")
INGEST_LAST_MS=$(awk -F'ingest_miss=' '/^iter /{v=$2+0} END{print v+0}' "$BENCH_OUT")
SYNC_MEDIAN_MS=$(awk -F'sync=' '/^durability/{split($2,a," "); print a[1]+0}' "$BENCH_OUT")
FLOOR_MS=$(awk -v b="$ACTUAL_WR" -v r="$WR_MIBPS" 'BEGIN{ if (r>0) printf "%.0f", (b/1048576)/r*1000; else print 0 }')

echo
echo "=== summary ==="
printf 'ingest_first_ms      : %s   (closest to cold)\n' "${INGEST_FIRST_MS:-0}"
printf 'ingest_last_ms       : %s   (writeback backlog is visible here)\n' "${INGEST_LAST_MS:-0}"
printf 'ingest_median_ms     : %s\n' "${INGEST_MEDIAN_MS:-0}"
printf 'probe_stored_ms      : %s\n' "${PROBE_MEDIAN_MS:-0}"
printf 'durability_sync_ms   : %s   (writeback the import did NOT wait for)\n' "${SYNC_MEDIAN_MS:-0}"
printf 'audio_extract_ms     : %s\n' "$AUDIO_EXTRACT_MS"
printf 'audio_publish_ms     : %s\n' "$AUDIO_PUBLISH_MS"
printf 'audio_artifact_bytes : %s\n' "$WAV_BYTES"
printf 'write_floor_ms       : %s   (copy of this file cannot beat this on this volume)\n' "$FLOOR_MS"

if [ -n "$JSON_OUT" ]; then
  cat > "$JSON_OUT" <<JSON
{
  "source": "$SRC_ABS",
  "source_bytes": $BYTES,
  "mode": "$([ "$COLD" -eq 1 ] && echo cold || echo warm)",
  "ingest_first_ms": ${INGEST_FIRST_MS:-0},
  "ingest_last_ms": ${INGEST_LAST_MS:-0},
  "ingest_median_ms": ${INGEST_MEDIAN_MS:-0},
  "probe_stored_ms": ${PROBE_MEDIAN_MS:-0},
  "durability_sync_ms": ${SYNC_MEDIAN_MS:-0},
  "audio_extract_ms": $AUDIO_EXTRACT_MS,
  "audio_publish_ms": $AUDIO_PUBLISH_MS,
  "audio_artifact_bytes": $WAV_BYTES,
  "write_bytes": $ACTUAL_WR,
  "write_ms": $WR_MS,
  "write_mibps": $WR_MIBPS,
  "write_floor_ms": $FLOOR_MS
}
JSON
  echo "json                 : $JSON_OUT"
fi
