# TXT-039 — Reproduction matrix

Browser production build (BUILD_ID `nWT_lcJBA7sdkj8EZ5D5-`), CDP
input, fresh profile. Each row: fixture → drive → expected vs actual.
Full values in `evidence/TXT-039-audit-probe.json` (+ supplementary).

| # | Fixture / drive | Expected | Actual | Verdict |
|---|---|---|---|---|
| A0 | Control seed B1/80/red/normal/400/Inter | dock baseline | storage+dock agree (28px red normal) | PASS |
| A1 | Text Box: replace `B1`→`B2 X9`, playhead unmoved, no reload | dock shows B2 X9 immediately | storage text/words sync; dock `["B2","X9"]` | PASS |
| A2a | Type size 96, stationary | dock rescales | storage 96, dock 34px | PASS |
| A2b | Italic toggle (Format) | dock italic | storage italic, dock italic | PASS |
| A2c | Align right | row right-aligned | storage right, rowJustify flex-end | PASS |
| B | Absent props fixture (no family/weight/decor/align keys) | no phantom formatting | computed Inter/400/none/normal/center-justify; **no italic** | PARTIAL (D039-05) |
| C | Long line, no breaks, 8 words @80 | 1 authored line in render width | **3 visual lines** in dock panel width | FAIL D039-01 |
| D | Authored break `AAA BBB\nCCC DDD`, lineBreaks=[2] | 2 rows | 2 rows (Y 242/280) | PASS |
| D2 | Delete line via Text Box → `AAA BBB` | words/lineBreaks re-sync | storage+dock sync, 1 row | PASS |
| S | Supp: `text=HELLO WORLD`, `words=[]` | both words render | dock `["HELLO"]` only | FAIL D039-02 |
| ISO | 2 clips; edit A size+1 | B unchanged | A 80→81, B 61→61 | PASS |
| U | Ctrl+Z after size edit | revert | 81→80 | PASS |
| U2 | Ctrl+Shift+Z, then Ctrl+Y | redo 81 | stays 80 both | FAIL D039-03 |
| ANIM | Play transport, sample dock word 0–900ms | (dock expectation per N2: static) | transform none ×4, static | PARTIAL-by-design D039-08 |
| P | Reload project | exact state | both clips identical | PASS |
| N-MON | (TXT-035 carried) native monitor after seeded edit | current B1 frame | stale `New Text` frame, 0 green px | PARTIAL D039-04 |
| EXP | Export frames for 039 fixtures | parity check | not run (probe fixtures pre-039 hardcoded) | NOT TESTED |
