# TXT-033 — Discrepancy matrix (post-TXT-032 backlog)

Dimensions kept separate. PASS = evidenced correct; FAIL = evidenced
wrong; PARTIAL = evidenced with stated limits; NOT TESTED = no runtime
evidence; UNSUPPORTED = claim without evidence either way.

| ID | Item | Origin | Source | Unit | Contract | Browser runtime | Native (lib) | Visual | Export | Perf | GUI | Severity | Decision needed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| B1 | Font-size/fill controls not driven | TXT-029 | PASS (wired end-to-end) | PASS (reducer/dispatch coverage) | PASS | NOT TESTED (harness accessibility proven) | NOT TESTED | NOT TESTED | n/a | n/a | NOT TESTED | Medium-low | No |
| B2 | Browser monitor shows no caption text | TXT-029 | PASS (by-design `no-shell`, proven) | n/a (no surface) | PASS | FAIL-as-parity / by-design-as-dev (decision-dependent) | PASS (library renders timed text) | FAIL in browser (black monitor) | PASS | n/a | NOT TESTED | Decision-dependent (info ↔ High) | **Yes: browser build supported?** |
| N2 | Timed active colour vs dock base colour | TXT-030 | PASS (intentional semantics, port-proven) | PASS (word_resolve pins) | PASS | PARTIAL (dock static by design) | PASS | PASS (measured both) | PASS | n/a | NOT TESTED | Low | **Yes: confirm dock-static intent** |
| N3 | libclang absent → shell unbuildable | TXT-030 | FAIL (env) | n/a | n/a | n/a | n/a | n/a | n/a | n/a | NOT TESTED (blocked) | High (qualification) | Env authorisation |
| N4 | Embedded frontend staleness | TXT-030 | RESOLVED-BY-REBUILD (marker present TXT-033) | n/a | PASS | PASS (current build) | n/a | n/a | n/a | n/a | NOT TESTED | Low (process) | No (rebuild per session) |
| CARDS | Card-scale stroke visual proof | TXT-029/032E | PASS (copies render) | PASS | PASS | PARTIAL (subpixel by construction) | n/a | PARTIAL | n/a | PARTIAL (frame parity) | NOT TESTED | Low | No (accept PARTIAL) |
| PERF | App-level temporal before/after | TXT-032E | n/a | n/a | n/a | NOT REPRODUCIBLE (artifact overwritten) | n/a | n/a | n/a | PARTIAL (component-level measured) | NOT TESTED | Low-medium | No (protocol fix) |

## Reading notes

- B2's row is the only product-decision-dependent severity: the same
  evidence is FAIL (unsupported runtime) or by-design (dev-only build).
  No further evidence can settle it — only the supported-runtime ruling.
- N2 is the only item whose "discrepancy" is fully explained as intended
  semantics; remaining action is confirmation, not correction.
- B1 is the only item closable cheaply with no decision and no code
  change (correct harness driving).
- N3 is the only hard blocker; everything GUI-shaped queues behind it.
- PERF temporal baseline for TXT-032D is permanently unavailable as an
  artifact; component-level measurements stand as the only evidence.
