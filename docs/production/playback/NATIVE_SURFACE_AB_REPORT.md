# Native Surface A/B — NOT STARTED

Existing path identified: `render.rs:88` `set_readback_enabled(!preview_surface::active_for(...))` and `preview_surface/`. It skips readback and ORPV IPC when active. It is off by default.

No A/B test has been executed in this assignment. It will not be enabled by default without measured composite/gate/IPC, memory, A/V sync and visual-correctness evidence.
