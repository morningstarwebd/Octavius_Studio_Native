# Fast Path Optimization — NOT STARTED

Existing infrastructure identified for Phase 3 (no changes made):

- `preview_loop/render.rs:93` `FastPathCache`; `:717-773` `render_frame_fast`.
- `preview_pipeline/render.rs:228-266` fast-path plan warm requests.
- `renderer/timeline/clips.rs:80-118` `try_get_frame_for` with `media.local_time_ms` — must remain the frame source for every selected frame.
- `render.rs:82-88` GPU→CPU readback; `frame_stream.rs:209-241` ORPV full-frame copy.

Any extension must preserve trim, speed, reverse, PTS ordering, consumer identity, window epoch and segment epoch. No pixel-parity evidence exists yet.
