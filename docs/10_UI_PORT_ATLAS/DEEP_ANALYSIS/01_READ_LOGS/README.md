# Per-file read logs

Every reader writes one JSONL file here: `reader_<scope>.jsonl`. Each **line is one file** from
`../00_FILE_MANIFEST.json`, with this exact shape:

```json
{"path":"apps/.../file.tsx","readLevel":"full|sampled|header","symbols":["..."],"behaviour":"...","strings":["..."],"commands":["..."],"notes":"..."}
```

Rules:
- `path` must match the manifest `path` byte-for-byte.
- `readLevel` is `full` only if the whole file body was seen; `sampled` if only parts were read;
  `header` if only declarations/docs were read. Every file gets a line, even unread ones
  (`readLevel: "none"`, notes give the reason).
- `symbols`, `strings`, `commands` are the exact extracted facts, not guesses.
- A coverage checker compares every manifest path against the union of these logs. Any missing
  path is a **hard fail** for the analysis phase.

## Reader partitions

| Log file | Scope |
|---|---|
| `reader_react_engine.jsonl` | `apps/editor-ui/src/**` engine/bridge/store/hooks/lib/constants/app |
| `reader_react_panels.jsonl` | panels / layout / control-item / curves |
| `reader_react_timeline.jsonl` | timeline / scene / player / drag + remaining features/editor |
| `reader_react_components.jsonl` | components / browser-agent / media-search / root config / connector |
| `reader_gpui.jsonl` | `apps/native-gpui/src/**` + manifests |
| `reader_engine_core_app.jsonl` | octavius-core + octavius-app |
| `reader_engine_rest.jsonl` | remaining `rust/engine/crates/**` |
| `reader_tauri.jsonl` | `apps/desktop/src-tauri/src/**` |
| `reader_filmcraft.jsonl` | `filmcraft-main/**` (donor, grouped) |
| `reader_docs.jsonl` | `docs/**`, `verify/**`, `specs/**`, `tools/**`, root docs |
