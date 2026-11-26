# Bucket 4 — audit before deciding

These look unnecessary, but a "safe to remove" verdict would be a guess. Each needs a
caller check or a real proof run before anyone touches it. None were changed.

---

## 1. `capabilities` export crate — `:1112`

72 lines, described as an **orphan member with no consumers**.

Likely removable, but the gate/config files may still name it as a workspace member.
Check `rust/export/Cargo.toml` and any CI or tooling references first, then remove it in
one small commit with a `cargo check`.

**Verdict:** candidate, not yet safe.

---

## 2. Duplicate `validate_snapshot` — `:1159`

Near-identical validators in `snapshot/src/validate.rs:108` and
`preflight/src/validator.rs:42`. Two authorities for one rule can drift.

Consolidation must preserve both call sites and their error behaviour. Blindly deleting
one creates a validation gap, which is exactly what the engineering standard forbids.

**Verdict:** needs a caller audit, then consolidate. Not safe to delete now.

---

## 3. Unused `num-rational` dependency — `:1498`

Listed in the export tech stack but described as unused.

A dependency removal is cheap, but it must be proven with `cargo check`/`cargo test` on
the export workspace — a transitive use may exist.

**Verdict:** likely safe, verify with the build.

---

## 4. Empty root `Cargo.toml` and root `package.json` — `:1507-1511`

A tracked 0-byte `Cargo.toml`, a root `package.json` with pass-through scripts, and two
`rust-toolchain.toml` pins.

These look like clutter, but IDEs and convenience scripts may rely on their mere
presence. Removing them changes developer tooling, not the shipped app.

**Verdict:** low value, audit tooling references before removing.

---

## 5. Export idle timeout and origin check — `:1151`

300 s in config vs 86,400 s from the CLI default actually used; the origin-check helper
exists but is deliberately not enforced.

This is a security/correctness gap in a live component. The fix is to enforce the check
and align the timeout, not to delete the component.

**Verdict:** fix, don't remove.

---

## 6. Synthetic transparent bake frame — `:1726`

The bake path can emit a synthetic transparent ProRes frame when the real render fails.

This is a fail-open risk for interchange output. The remedy is to make failure loud, not
to remove baking (which is a user feature).

**Verdict:** fix, don't remove.

---

## 7. Caption step numbering — `:1231-1233`

Docstring says "15-upgrade" but there are 16 steps; step 11 is deliberately never
called; steps 8 and 9 execute out of numeric order.

The code behaviour is intentional and documented. Only the docstring is wrong.

**Verdict:** fix the docstring; keep the behaviour.

---

## Also recorded, not actionable as removals

- `:1731-1732` — frame-identity consolidation and three GPU performance items are
  performance work, not correctness, and not dead code.
- `:1734` — shell test binary exits with heap corruption in a vendor GL driver after
  tests pass. This is an environment/test-harness issue, not removable code.
- `:1726`, `:1151` — already listed above because they are real risks to fix.

---

## Conclusion

Bucket 4 exists to prevent "looks dead" from becoming "deleted". In this repo, that
mistake has a history: the README itself records several cases where a file was claimed
removed but was still live, and several cases where a removed file was still described
as live. A caller check is cheaper than either error.
