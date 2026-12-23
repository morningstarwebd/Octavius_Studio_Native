# OFS-D-003 - Export above 1080p emits a 1080p stream and fails mux validation

**Status:** CONFIRMED failure; **root cause NOT determined** ·
**Class:** export capability / correctness · **Severity:** high (high-resolution
export is a core capability)

## Reproduction

Environment: release-profile `ner-runtime --example export_profile`,
`OCTAVIUS_PROFILE_W/H` set to the target, 10 frames, 1 run, fresh
`OCTAVIUS_PROFILE_OUT` per case (the source media is regenerated at the
requested resolution, so no stale-source variable).

| Case | Result |
|---|---|
| 1920x1080, 10 frames | PASS - 4,638 ms, 954,741 bytes, probe 1920x1080 h264 |
| 2560x1440, 10 frames | FAILED after 5,502 ms |
| 3840x2160, 10 frames | FAILED after 7,330 ms |

Exact failure text (1440p):

```
mux failed: export validation failed: decoded 8294400 bytes, expected 14745600
for 2560x1440 RGBA (temp output removed, previous output preserved)
```

4K is identical with `expected 33177600 for 3840x2160 RGBA`.

## Observed facts

- `8,294,400 = 1920 * 1080 * 4`: the decoded output is exactly 1080p RGBA in
  both failing cases, whatever the requested size.
- The configuration is correct - the printed `ExportConfiguration` carries
  2560x1440 / 3840x2160, and the mux validator itself expects the requested
  size.
- Fail-closed behaviour works: the temp output was removed and the previous
  output preserved.
- The example harness returns process exit code 0 even when the run failed
  (harness limitation - it does not propagate the failure to the exit code).
- Peak sampled working set grows with resolution: ~136 MB at 360p, ~128-182 MB
  at 720p, ~146-208 MB at 1080p, 224 MB at 1440p, 311 MB at 4K.

## Not yet established

Where the 1080p cap lives: renderer output size, encoder configuration, or the
mux validator's decode side. No root cause is claimed. Next isolation step:
run the same sizes through a composition with no decoded media, and inspect the
encoder's configured dimensions versus the render graph's frame size.
