# Media Acceptance Diagnostics — NOT STARTED

Audit findings (no changes):

- `slots.rs:125-137` — GStreamer is the only video decoder; FFmpeg fallback explicitly absent.
- `slots.rs:186-217` — every non-Image class is routed to GStreamer; no extension allowlist refusal exists.
- `resolution.rs:190-314` — project-scoped asset resolution refuses cross-project media. This gate must be preserved.
- `gstreamer_provider.rs:83-102` — plugin availability is fail-closed, diagnostics recorded via `preview_diag::record_gstreamer_failure`.

Phase 5 will add typed diagnostic events for `AssetNotFoundInProject`, `GStreamerUnavailable` and `RequiresExternalSdk` without removing the project-scope gate. No diagnostics have been added yet.
