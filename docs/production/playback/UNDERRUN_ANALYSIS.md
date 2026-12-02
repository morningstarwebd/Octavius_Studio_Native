# Underrun Analysis — NOT STARTED

Underrun sites: `render.rs:886-924` and `:995-1037`. These fire when the provider has no frame; they preserve "hold previous image". The new `decode_complete_at` and existing `take_for` miss detail (`gstreamer_provider.rs:261-268`) will be used in Phase 4 to distinguish decoder starvation from compositor cost.

No raw decoded frame may be published to the ring. No tuning applied.
