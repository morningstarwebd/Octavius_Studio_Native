# GAP-12 · Hardware Control Surfaces Implementation Blueprint

- **Repository:** `D:\Octavius_Studio_Native` (Windows/PowerShell)
- **Date:** 2026-12-22
- **Mode:** read-only inspection. No build, no test run, no source modification. The only write is this document.
- **Evidence drafts read first:** `analysis-output/competitive-intelligence/drafts/04-media-playback-preview.md`, `01-frontend-editor-ui.md`, `09-shell-browser-ai-lifecycle.md`, `03-app-dispatch-persistence.md`, `GAP_ANALYSIS_CODE_LEVEL.md`.
- **Verification rule applied:** every anchor below was re-checked against source in this session before being cited.
- **Classification vocabulary:** `VERIFIED`, `PARTIALLY VERIFIED`, `INFERRED`, `NOT FOUND`, `NOT TESTED`, `BLOCKED`.

## 0. Verdict

| Question | Answer | Classification |
|---|---|---|
| Is there a transport command surface a device could drive? | Yes: 10 `octavius_playback_*` IPC commands over a real transport state machine and clock. | `VERIFIED` |
| Is there any MIDI/HID device input? | No. Repo-wide `mackie`, `hui`, `midir`, `gamepad`, `hidapi`, `joystick` = 0; `midi` hits are synth note dispatch, MIME types and a browser permission name. | `NOT FOUND` (boundary: all first-party `.rs/.ts/.tsx/.toml`) |
| Is there a device abstraction to plug into? | No. `AppState` has no device field; audio opens the default output only. | `VERIFIED` |
| Is there reusable input plumbing? | Partially: low-level Win32 hooks exist, but only to attribute human input to the hosted browser window. | `VERIFIED` |
| Is there a command/action registry to map onto? | Partially: the keyboard shortcut registry is a combo→handler map; the Rust transport methods are the real command surface. | `VERIFIED` |

The physical control surface is a **new subsystem** whose actuation targets already exist. The work is the device layer, the mapping layer and the feedback loop, not the transport.

---

## E1 · Existing implementation map (exact-line excerpts)

### E1.1 Transport commands (the actuation targets)

```rust
// apps/desktop/src-tauri/src/commands/playback.rs:149-156
#[tauri::command]
pub(crate) fn octavius_playback_play(state: State<'_, AppState>) -> Result<PlaybackTransport, String> {
    if let Some(t) = live_transport_during_preview(&state) { return Ok(t); }
    match state.transport_play_checked() {
        Ok(t) => Ok(PlaybackTransport::from(t)),
        Err(reason) => Err(reason.to_string()),
    }
}
```

The complete set, registered at `app.rs:127-137`:

| Command | Lines | Notes |
|---|---|---|
| `octavius_playback_play` | `playback.rs:149-156` | Refuses an empty timeline with an IPC error |
| `octavius_playback_pause` | `:159-163` | |
| `octavius_playback_stop` | `:166-170` | Pause + playhead 0 |
| `octavius_playback_seek` | `:177-185` | Clamps and pauses; `origin` is diagnostic |
| `octavius_playback_step_frame` | `:188-192` | ±1 frame |
| `octavius_playback_set_rate` | `:195-199` | Clamped `[0.1, 4]` |
| `octavius_playback_set_loop` | `:203-212` | Mark in/out |
| `octavius_playback_get_transport` | `:215-225` | Live playhead read |
| `octavius_playback_tick` | `:229-233` | Manual clock tick |
| `octavius_playback_sync_from_store` | `:237-246` | Push store truth into the clock |

While a historical VCS preview is live, every transport command is a no-op that returns the frozen transport (`playback.rs:5-14`). A device adapter must respect that same gate rather than bypass it.

### E1.2 Transport state and clock

```rust
// rust/engine/crates/octavius-playback/src/engine.rs:54-70 (abridged)
pub struct TransportState {
    pub sequence: u64,
    pub playing: bool,
    pub playhead_ms: f64,
    pub playback_rate: f64,
    pub loop_enabled: bool,
    pub loop_in_ms: f64,
    pub loop_out_ms: f64,
    pub anchor_playhead_ms: f64,
    pub anchor_instant: Option<std::time::Instant>,
}
```

- Rate clamp: `engine.rs:35-41`.
- Monotonic anchor formula and rationale: `engine.rs:13-33`.
- Clock thread: `spawn_playback_clock` at `playback_clock.rs:332`; it samples at 8 ms, emits anchor on transitions (`:651`), `playback-ended` (`:676`), and `playback-tick` (`:717`).
- All mutation methods live on `AppState`: `state/transport.rs:76-706` (`transport_play`, `_play_checked`, `_pause`, `_stop`, `_seek`, `_seek_with_origin`, `_step_frame`, `_set_rate`, `_set_loop`, `_tick`, `_sync_from_store`, `_mirror_engine`).

The clock's `sequence` counter is explicitly designed so an older asynchronous response cannot overwrite a newer transition (`engine.rs:45-47`). Device feedback should use the same counter to drop stale LED updates.

### E1.3 Mixer-adjacent command surface

There is no dedicated mixer panel; mix parameters live on clips, tracks and the project master:

| Parameter | Command | Evidence |
|---|---|---|
| Track mute/solo/lock/name/order | `UPDATE_TRACK` | `octavius-core/src/commands.rs:111-128`; `Track` fields `model.rs:251-279` |
| Master gain | `SET_PROJECT_MASTER_VOLUME` | `commands.rs:351-355` |
| Clip volume | `set_volume` → details patch | `commands.rs:809-812` |
| Session clip volume/pan/keyframes | `octavius_audio_session_set_clip_volume`, `_set_clip_pan`, `_set_clip_keyframes` | `commands/audio.rs:469-537`; registered `app.rs:204-209` |
| Session master volume | `octavius_audio_session_set_volume` | `commands/audio.rs:485` |
| Effect parameters | `octavius_audio_session_set_effect_param`, `_set_track_effect_param` | `commands/audio.rs:440-467,538-560` |

`Track` has no volume field (`model.rs:251-279`), so a hardware fader cannot honestly map to "track volume" today. Real fader targets are master volume, clip volume of the selected clip, and mute/solo states.

### E1.4 Existing input plumbing

```rust
// apps/desktop/src-tauri/src/browser/native_input.rs:33-44 (abridged)
#![cfg(windows)]
...
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, ... WH_KEYBOARD_LL, WH_MOUSE_LL, ...
};
```

This is the only low-level input hook in the product. Its purpose is ownership attribution for the hosted Chromium window (`native_input.rs:1-31`), not command input. It is `cfg(windows)` and lives inside the browser subsystem.

The keyboard shortcut registry on the UI side is a combo→handler map:

```ts
// apps/editor-ui/src/features/editor/hooks/use-shortcuts.ts:46-49
const registry = new Map<string, ShortcutDef>();
/** Effective combo -> shortcut id. */
const comboIndex = new Map<string, string>();
const overrides: ShortcutOverrides = readShortcutOverrides();
```

with persistence in `shortcut-bindings.ts:13` (`octavius.shortcuts.v1`) and normalization at `:41-54`. Handlers receive a `KeyboardEvent` (`use-shortcuts.ts:43`), which is not the shape a MIDI event has.

### E1.5 What the MIDI evidence actually is

| Hit | Reality | Evidence |
|---|---|---|
| `fn midi(&mut self, offset, msg: [u8; 3])` | Synth note dispatcher, no device I/O | `rust/engine/crates/soundcraft-dsp/src/plugins/synth.rs:528` |
| Trait default `fn midi(...) {}` | No-op default for effect plugins | `soundcraft-dsp/src/lib.rs:237` |
| `.mid`/`.midi` MIME | Import classification as audio | `octavius-app/src/media_ops.rs:698-710,718` |
| `midi_system_exclusive_messages` | CDP permission-kind name for the browser agent | `apps/desktop/src-tauri/src/browser/events.rs:94` |

Repo-wide scan for `mackie|hui|midir|control surface|gamepad|hidapi|joystick` (all first-party `.rs/.ts/.tsx/.toml`, excluding `node_modules`, `target`, `.next`) returns: `mackie` 0, `hui` 0, `midir` 0, `gamepad|hidapi|joystick` 0, `control surface` 3 incidental comments (`audio-effect-graph.tsx:511`, `audio_session.rs:3256`, `text_render_ir/tests.rs:994`). Web MIDI is not used in the frontend (`requestMIDIAccess` = 0). No MIDI/HID crate appears in any Cargo manifest.

### E1.6 Audio device abstraction (what exists)

Audio output is cpal over the **default** host/device:

```rust
// rust/engine/crates/octavius-playback/src/audio_session.rs:4524-4528
pub fn build_output_stream(shared: &Arc<SharedIo>) -> anyhow::Result<cpal::Stream> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow!("no default audio output device"))?;
```

`octavius_audio_session_create` takes `assets_dir` and `follow_transport`, not a device id (`commands/audio.rs:195-199`). cpal itself is cross-platform, but the product has no device-selection or device-hotplug surface today.

### E1.7 Absence evidence method

- Grep tool (ripgrep) over `apps/desktop/src-tauri/src`, `rust/`, `apps/editor-ui/src` for the terms above.
- PowerShell recursive scan over `*.rs, *.ts, *.tsx, *.toml` excluding `node_modules`, `target`, `.next` for the same terms (completed; all zero).
- Directory inspection of `commands/` and `state/` for any device module: none.

---

## E2 · Change inventory

| File | Responsibility | Action | Why | Dependencies |
|---|---|---|---|---|
| `apps/desktop/src-tauri/src/control_surface/mod.rs` (new) | Module root, manager | Create | One owner for devices | none |
| `.../control_surface/device.rs` (new) | Discovery + port open/close | Create | Device lifecycle | MIDI backend crate |
| `.../control_surface/protocol/mod.rs` (new) | Wire codecs | Create | MCU/HUI are byte protocols | none |
| `.../control_surface/protocol/mackie.rs` (new) | Mackie Control encode/decode | Create | First adapter | codec |
| `.../control_surface/protocol/hui.rs` (new) | HUI encode/decode | Create later | Second adapter | codec |
| `.../control_surface/mapping.rs` (new) | Element→action table | Create | User binding | action registry |
| `.../control_surface/feedback.rs` (new) | LED/display/motor frame builder + diff | Create | Device feedback | mapping |
| `apps/desktop/src-tauri/src/state/core.rs` | `AppState` | Add `control_surface: Mutex<ControlSurfaceManager>` | Managed state | module |
| `apps/desktop/src-tauri/src/app.rs` | Registration | Add commands; start/stop manager in setup/shutdown | IPC surface | commands |
| `.../commands/control_surface.rs` (new) | Tauri commands | Create | UI configuration + status | manager |
| `apps/desktop/src-tauri/Cargo.toml` | Dependency | Add a MIDI backend crate (PROPOSED `midir`) | No platform MIDI code exists | crate choice |
| `apps/editor-ui/src/features/editor/settings/control-surface-panel.tsx` (new) | Settings UI | Create | Choose device, edit bindings | IPC |
| `apps/editor-ui/src/features/editor/bridge/native-control-surface.ts` (new) | TS bridge | Create | Typed invoke/listen | native events |
| `apps/editor-ui/src/features/editor/settings/app-preferences.ts` | Preferences | Add binding persistence (PROPOSED) | Bindings are app-level | storage |
| Tests: `control_surface/tests.rs`, TS unit tests | Verification | Create | Acceptance | all |

No change to `VCS_ENABLED`, the dispatch fence, the preview pipeline or the audio callback.

---

## E3 · Proposed contracts (PROPOSED — none of these exists today)

### E3.1 Device description

```rust
// PROPOSED
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceDescriptor {
    pub id: String,                 // stable: protocol + port name + serial if given
    pub name: String,
    pub vendor: Option<String>,
    pub protocol: SurfaceProtocol,  // MackieControl | Hui | GenericMidi | Hid
    pub input_port: String,
    pub output_port: String,
    pub capabilities: SurfaceCapabilities, // faders, encoders, lcd, motorized
    pub connected: bool,
}
```

### E3.2 Normalized input event

```rust
// PROPOSED
pub enum SurfaceEvent {
    Button { element: ElementId, pressed: bool },
    Fader { element: ElementId, value: f32 },        // 0.0..=1.0 normalized
    Encoder { element: ElementId, delta: i32 },      // detents, signed
    Jog { delta: i32 },
    Touch { element: ElementId, touched: bool },
    Transport { kind: TransportButton },             // play/pause/stop/record/ff/rw/loop
}

pub struct ElementId(pub String); // e.g. "fader.3", "button.mute.5", "transport.play"
```

### E3.3 Action binding

```rust
// PROPOSED
pub struct ActionBinding {
    pub element: ElementId,
    pub action: ActionId,       // stable id, e.g. "transport.play-pause", "track.mute:<index>", "master.volume"
    pub mode: BindingMode,      // Absolute | Relative | Toggle | Momentary
}

pub struct SurfaceProfile {
    pub id: String,
    pub protocol: SurfaceProtocol,
    pub bindings: Vec<ActionBinding>,
    pub display_template: Option<String>,
}
```

`ActionId` must be a stable registry, not a raw command string: some actions are transport methods (`state/transport.rs`), some are dispatch commands (`UPDATE_TRACK`, `SET_PROJECT_MASTER_VOLUME`). The existing shortcut ids (`use-shortcuts.ts:46-49`) are the closest precedent but are bound to keyboard handlers, so the registry should be extracted or mirrored, not reused directly.

### E3.4 Feedback frame

```rust
// PROPOSED
pub struct FeedbackFrame {
    pub leds: Vec<(ElementId, LedState)>,     // Off | On | Blink(fast|slow)
    pub displays: Vec<(u8, String)>,          // line index, bounded text (e.g. 7 chars MCU)
    pub faders: Vec<(ElementId, f32)>,        // motor position, only when motorized
    pub transport: TransportFeedback,         // playing, recording, loop, rate, position
}
pub enum LedState { Off, On, BlinkFast, BlinkSlow }
```

### E3.5 Adapter trait

```rust
// PROPOSED
pub trait ControlSurfaceAdapter: Send {
    fn descriptor(&self) -> DeviceDescriptor;
    fn poll(&mut self, budget: usize) -> Vec<SurfaceEvent>;   // bounded, never blocks
    fn send(&mut self, frame: &FeedbackFrame) -> Result<(), SurfaceError>;
    fn close(&mut self);
}
```

### E3.6 Manager and ownership

```rust
// PROPOSED
pub struct ControlSurfaceManager {
    adapters: Vec<Box<dyn ControlSurfaceAdapter>>,
    profiles: HashMap<String, SurfaceProfile>,
    feedback_generation: u64,
}

impl ControlSurfaceManager {
    pub fn open(&mut self, descriptor: &DeviceDescriptor, profile: SurfaceProfile) -> Result<(), SurfaceError>;
    pub fn close(&mut self, device_id: &str) -> Result<(), SurfaceError>;
    pub fn route(&mut self, event: SurfaceEvent) -> Option<SurfaceAction>;
    pub fn feedback(&self, transport: &TransportState, project: &Project) -> FeedbackFrame;
}
```

Ownership rules (PROPOSED):
- One adapter per physical port; a second `open` on the same port fails with `AlreadyOwned`.
- The manager lives behind one `Mutex` in `AppState`; MIDI I/O is performed on a dedicated thread, never while holding the store lock.
- Bindings are app-level preferences (a device is not a project property). Profile changes do not bump the project revision.

### E3.7 Protocol notes (external specs, not repo evidence)

Mackie Control and HUI are MIDI byte protocols (note-on/off for buttons, pitch-bend for faders, CC for LEDs/encoders, SysEx for displays and device queries). Their exact message tables come from published hardware documentation, not from this repository. Classification: `INFERRED` from general protocol knowledge; any implementation must be validated against a real device or a captured trace (`BLOCKED` without hardware).

---

## E4 · Integration path

### E4.1 Target architecture

```mermaid
flowchart LR
    subgraph Hardware
        DEV[MIDI/HID device]
    end
    subgraph Shell[Rust shell]
        IO[Device I/O thread<br/>bounded queue]
        ADP[Adapter: MCU / HUI / Generic]
        MAP[Mapping layer<br/>element -> ActionId]
        EXEC[Action executor]
        FB[Feedback builder + diff]
        MG[ControlSurfaceManager<br/>Mutex in AppState]
    end
    subgraph Editor[Editor internals]
        TR[transport_* methods<br/>state/transport.rs]
        ST[Store dispatch<br/>UPDATE_TRACK / master volume]
        CLK[playback clock events]
    end
    subgraph UI[Editor UI]
        CFG[Settings panel]
        BR[TS bridge]
    end
    DEV <-->|MIDI bytes| IO
    IO --> ADP --> MAP --> EXEC
    EXEC --> TR
    EXEC --> ST
    CLK --> FB
    TR --> FB
    ST --> FB
    FB --> ADP --> IO
    MG --- ADP
    CFG --> BR --> MG
```

### E4.2 Threading model

1. **I/O thread** owns the MIDI ports. MIDI backends commonly tie handles to the creating thread (the same class of constraint cpal documents for audio streams at `audio_sink.rs:20`), so the thread that opens a port should keep it. It reads bytes into a bounded queue and writes feedback frames.
2. **Mapping thread** drains the queue, maps elements to actions, and calls the existing transport/store methods exactly like an IPC command would.
3. **Feedback** is computed from the transport snapshot and project state, diffed against the last sent frame, and coalesced at 20-30 Hz. Motor fader writes must be suppressed while the user is touching the fader (touch-sensitive faders report this) to avoid a fight loop.

### E4.3 Phased path

1. **Phase A:** protocol codecs + golden-byte tests, no device.
2. **Phase B:** manager + fake adapter + mapping unit tests.
3. **Phase C:** one real protocol (Mackie) with discovery/open/close and transport feedback.
4. **Phase D:** settings UI + persisted bindings.
5. **Phase E:** HUI and generic MIDI learn; multiple devices.

Keep physical hardware control separate from desktop automation: this subsystem must not reuse the browser's `native_input.rs` hooks or the shortcut registry's DOM event objects, and it must not inject OS-level input.

---

## E5 · Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Discovering: user opens settings / auto-scan
    Discovering --> Discovered: ports enumerated
    Discovered --> Opening: open(port)
    Opening --> Handshaking: port acquired
    Handshaking --> Active: device query answered / timeout fallback
    Active --> Active: events in / feedback out
    Active --> Reconnecting: unplug / write error / timeout
    Reconnecting --> Opening: backoff 1s, 2s, 5s, 10s (cap)
    Reconnecting --> Closed: user disables / 5 failures
    Active --> Closed: user closes / app shutdown
    Opening --> Error: port busy / unsupported
    Error --> Closed: reported once
```

- On app shutdown the manager must release ports before the worker supervisor joins (`process_lifecycle.rs:321-526` is the existing supervision mechanism).
- On device unplug, bindings stay configured; only the connection state changes.
- On project switch, fader/LED feedback re-materializes from the new project; nothing about the device is saved into the project.

---

## E6 · Concurrency and performance

Existing constraints:

- The store lock is authoritative and must not be held across I/O (`state/core.rs:54-60`; `commands/dispatch.rs:183-204`).
- `playback` and `store` are separate locks, never held together (`state/core.rs:54-60`).
- The audio callback must never block or allocate (`audio_session.rs:1-64`).

Design rules:

1. MIDI reads are non-blocking with a bounded queue (PROPOSED 1024 events); overflow drops the oldest and increments a counter.
2. Feedback is diffed: only changed LEDs/display cells/fader targets are written. MCU SysEx display updates are the most expensive; rate-limit them to 10 Hz.
3. One lock acquisition per statement; never hold `control_surface` while taking `store` or `playback` (document this in the lock order comment next to `state/core.rs:612-624`).
4. No new polling thread if midir delivers callbacks; otherwise one thread with a 5-10 ms wait.
5. Latency budget (acceptance, PROPOSED): button press → transport change ≤ 10 ms p95 on the reference machine, measured from event receipt to `TransportState.sequence` bump.
6. Bounded memory: no per-event allocation after warm-up; display strings capped at the device width.

---

## E7 · Failure handling

| Failure | Behaviour | Basis |
|---|---|---|
| Port already opened by another app | `Error(PortBusy)`, shown once, no retry storm | Exclusive MIDI ports are normal |
| Malformed/unknown MIDI message | Drop, increment counter, never panic | Input is untrusted hardware data |
| SysEx too long | Reject at 1024 bytes, discard remainder | Bounded parser |
| Unplug mid-session | `Reconnecting` with backoff; transport unaffected | Device is an accessory, not an authority |
| Feedback write fails | Close and reconnect; log once per generation | No repeated errors |
| Binding references unknown action | Keep binding as `Unresolved`, show it in the UI | Same rule as unknown enum values elsewhere |
| Fader value out of range | Clamp at the codec boundary, log first occurrence | Transport already clamps rate (`engine.rs:35-41`) |
| Device sends garbage flood | Bounded queue + drop counter; no store dispatch storm | Rate-limit actions per 100 ms window |
| Two devices bound to the same action | Last event wins by `sequence`; feedback goes to both | Mirrors the transport sequence rule (`engine.rs:45-47`) |
| Historical preview active | Transport actions are refused exactly like IPC (`playback.rs:5-14`) | No bypass |
| App shutdown with device open | Close ports, then supervisor join | `process_lifecycle.rs:321-526` |

---

## E8 · Measurable tests and acceptance

1. **Codec golden tests:** for each supported control (transport button, fader, encoder, LED, display), encode → decode round-trip and exact byte vectors checked against captured device traces (traces are the blocker for `VERIFIED`).
2. **Mapping table tests:** every `ElementId` in a shipped profile maps to an existing `ActionId`; a test fails on an unknown action.
3. **Fake adapter end-to-end:** drive a synthetic event stream through the manager and assert the exact sequence of transport/store calls (no real IPC).
4. **Fader normalization:** 14-bit value → 0..1 monotonic, endpoints exact, round-trip within 1 LSB.
5. **Feedback diff:** two consecutive frames that differ in one LED produce exactly one LED message.
6. **Echo suppression:** while `Touch` is true, no motor fader write is emitted for that element.
7. **Unplug/replug:** disconnect notification → `Reconnecting` → reopen → state re-synced; no transport change and no panic.
8. **Fuzz:** 100,000 random byte sequences into the decoder: no panic, bounded memory, bounded queue.
9. **Latency:** p95 ≤ 10 ms from event receipt to transport sequence bump (benchmark).
10. **Real hardware acceptance (`BLOCKED` in this environment):** a Mackie Control (or MCU-compatible) device: play/pause/stop/record, jog seek, one fader to master volume, LED feedback follows play state, unplug/replug recovers.

---

## Unresolved decisions

1. **MIDI backend crate:** `midir` (cross-platform) vs direct WinMM (`winmm`) vs a Tauri plugin. No MIDI dependency exists today; `midir` keeps a future macOS path open. Decision needed before Phase A.
2. **First protocol:** Mackie Control is the widest precedent, but HUI is still used by older consoles. One adapter should ship first.
3. **Binding scope:** app-level (proposed) vs project-level. A device is arguably a workspace property, so app-level is simpler but not shareable across machines.
4. **Action registry ownership:** extract the shortcut registry into a shared `ActionId` catalog, or create a parallel control-surface catalog (risk: two names for one action).
5. **Fader targets:** master volume is the only honest global fader today (no `Track.volume` field). Do we add `Track.volume` to the model first, or map faders to selected-clip volume?
6. **Motorized faders:** requires device support and touch sensing; without it the fader is input-only and feedback must not fight the user.
7. **Multiple devices:** one manager with N adapters (proposed) vs one device at a time. Resource cost is small; UI complexity is not.
8. **Web build:** Web MIDI exists in Chromium-based browsers but the web build has no native transport (`native-authority.ts:12-15`), so device support there is likely meaningless. Confirm before writing any TS-side device code.
9. **Permissions:** MIDI access may prompt the OS/browser; the settings UI needs an explicit user gesture and an error state.
10. **HID (non-MIDI) surfaces:** keyboard-style devices can be HID; the design keeps `SurfaceEvent` protocol-neutral, but discovery/ownership differs. Defer.
