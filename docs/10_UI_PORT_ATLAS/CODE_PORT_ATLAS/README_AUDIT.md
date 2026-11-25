# Independent audit template and P01 checklist

The implementing session must not audit its own work. This file holds the checklist a second
session runs; the verdict fields below are intentionally left unanswered until then.

## P01 audit checklist

| # | Question | Verdict | Evidence to inspect |
|---|---|---|---|
| 1 | Does every GPUI media-bin handler reach the engine Store without duplicating reducer logic? | pending | `ui/panels.rs::add_asset_to_timeline`, `bridge.rs::drop_media`, `octavius-app/timeline_ops/drop.rs` |
| 2 | Can `AddUpload` order diverge from the React fixture order? | pending | reducer `insert(0, upload)`; seed dispatch order in `panels.rs` |
| 3 | Are all user-visible strings sourced from the built export, not memory? | pending | `S201_media_bin_dataset.json`, `media_bin_model.rs` tests |
| 4 | Does the mutation check actually assert a discriminating invariant? | pending | `verify/P01_media_bin_test.txt` RED tail |
| 5 | Could a failed engine drop leave the UI showing an added clip that the engine declined? | pending | `drop_media` return value is currently ignored in `panels.rs` — **known risk** |
| 6 | Are native-only surfaces honestly Deferred rather than claimed implemented? | pending | ledger row, `MISSED_AND_STUBS.md` |
| 7 | Is the superimposition result labelled indicative, with the client offset recorded? | pending | `measurements/p01_media_bin_final_compare.json` |

### Finding recorded and remediated by the implementing session (risk 5)

`InteractivePanel::add_asset_to_timeline` initially discarded `DropOutcome`, so a declined engine
drop was silent. It now stores `DropOutcome.error` in `media_error` and renders it in the bin with
the destructive text token — the GPUI equivalent of React's `toast.error(result.error)`. The second
session should still verify the failure path with a forced decline, because no negative test drives
it yet.

## Audit handoff

- Run from a fresh session without the implementing conversation: read source, then verify each row.
- Record verdict + evidence path; only then flip ledger `Independently audited` to yes.
