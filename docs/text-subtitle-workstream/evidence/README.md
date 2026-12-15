# Evidence conventions

Named `TXT-00X-Qn-<build12>.png` (e.g. `TXT-001-Q3-c6242f90c6d5.png`).
`<build12>` is the short identity from `../BUILD_IDENTITY.md` — verify it
first with `py tools/text-subtitle-qc/text_qc.py verify-build-id` (PASS
required). Each ledger note quoting an evidence file must also state the
observed behaviour (expected vs actual); the screenshot alone is not a
result. Fixture/test-project details worth keeping: app version/build used,
project name, display/canvas settings, and any manual steps that are not
obvious from the image.
