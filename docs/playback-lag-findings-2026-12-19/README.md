# Playback lag findings - 2026-12-19

Permanent snapshot of the markdown records gathered on this date, so the exact
evidence is never lost or re-worded. **These are copies**: the originals stay at
their canonical paths (`NEW_FINDINGS.md` is referenced by other documents, so it
is deliberately not moved).

| File | What it is |
|---|---|
| `NEW_FINDINGS.md` | Running project findings register, copied as of 2026-12-19. |
| `PLAYBACK_LAG_DURING_MEDIA_PREPARATION.md` | The original observation: playback is fine once video/audio are prepared, but lags while audio is extracting / media is not prepared. |
| `PLAYBACK_LAG_EVIDENCE_2026-12-19.md` | Measured evidence report: standalone ffmpeg timings on the 27-min 1080p file, the in-app session timeline (17.4 s to attach, 4.3 s audio session, 5 s still timeouts, -2.5/-3.4 s A/V drift, 24 s at Critical memory), the read-only source investigation, and the confirmed-defects-vs-hypotheses table. |

## Where the originals live

- `docs/NEW_FINDINGS.md`
- `docs/PLAYBACK_LAG_DURING_MEDIA_PREPARATION.md`
- `docs/PLAYBACK_LAG_EVIDENCE_2026-12-19.md`

## Open items recorded in the evidence report

- The instrumented session (seven temporary probes) had not yet been run and
  analyzed when this snapshot was made; post-instrumentation numbers are pending.
- Unproven: memory pressure causing the still timeouts; audio late-install
  causing the initial A/V drift.
- Unmeasured: waveform generation cost, pre-bake behaviour, export.
