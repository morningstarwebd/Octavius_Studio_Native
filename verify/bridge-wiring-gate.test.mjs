#!/usr/bin/env node
/**
 * Negative tests for `verify/bridge-wiring-gate.mjs`.
 *
 * A gate that has never failed is not a gate. Each case builds a scratch
 * fixture (fake shell + fake UI + fake allow-list) and asserts the gate's
 * verdict, so the tripwire is proven to fire rather than assumed to.
 *
 * The real `apps/editor-ui/src` is NEVER written to — Appendix I.6 freezes the
 * web editor, and a probe file there would be exactly the kind of change the
 * ledger forbids.
 *
 * RUN: node verify/bridge-wiring-gate.test.mjs
 */

import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join, dirname, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const GATE = join(HERE, 'bridge-wiring-gate.mjs');

let passed = 0;
let failed = 0;

function check(name, fn) {
  try {
    fn();
    passed += 1;
    console.log(`  ok   ${name}`);
  } catch (err) {
    failed += 1;
    console.log(`  FAIL ${name}\n       ${err.message}`);
  }
}

function assert(cond, msg) {
  if (!cond) throw new Error(msg);
}

/** Build a scratch fixture and return its paths. */
function fixture({ uiFiles, allowlist, contractTests = {} }) {
  const dir = mkdtempSync(join(tmpdir(), 'octavius-gate-'));
  const shellDir = join(dir, 'shell');
  const coreDir = join(dir, 'core');
  const uiDir = join(dir, 'ui');
  mkdirSync(shellDir, { recursive: true });
  mkdirSync(coreDir, { recursive: true });
  mkdirSync(uiDir, { recursive: true });

  const shellLib = join(shellDir, 'lib.rs');
  writeFileSync(
    shellLib,
    `fn octavius_ping() -> String { "ok".into() }
fn octavius_dispatch() -> bool { true }
fn octavius_orphan() -> bool { true }
fn run() {
    tauri::generate_handler![octavius_ping, octavius_dispatch]
}
`,
  );

  const coreCommands = join(coreDir, 'commands.rs');
  writeFileSync(
    coreCommands,
    `pub enum EditorCommand {
    Alpha,
    Beta { field: String },
    Gamma(f64),
    Delta,
}
`,
  );

  for (const [rel, body] of Object.entries(uiFiles)) {
    const full = join(uiDir, rel);
    mkdirSync(dirname(full), { recursive: true });
    writeFileSync(full, body);
  }

  // Contract tests are resolved against ROOT (see runGate), so they live at the
  // fixture root, mirroring `apps/editor-ui/tests/...` in the real repo.
  for (const [rel, body] of Object.entries(contractTests)) {
    const full = join(dir, rel);
    mkdirSync(dirname(full), { recursive: true });
    writeFileSync(full, body);
  }

  const allowPath = join(dir, 'allowlist.json');
  writeFileSync(allowPath, JSON.stringify(allowlist, null, 2));

  return { dir, shellLib, coreCommands, uiDir, allowPath };
}

function runGate(fx) {
  try {
    const stdout = execFileSync(process.execPath, [GATE, '--json'], {
      env: {
        ...process.env,
        // ROOT must be the fixture: an entry's `contractTest` is resolved
        // against it, and pointing that at the real repo would let a fixture
        // "prove" a surface using a file it never wrote.
        OCTAVIUS_ROOT: fx.dir,
        OCTAVIUS_SHELL_LIB: fx.shellLib,
        OCTAVIUS_CORE_COMMANDS: fx.coreCommands,
        OCTAVIUS_UI_SRC: fx.uiDir,
        OCTAVIUS_ALLOWLIST: fx.allowPath,
      },
      encoding: 'utf8',
    });
    return { code: 0, result: JSON.parse(stdout) };
  } catch (err) {
    // exit 1 => the gate failed the fixture (expected for negative cases)
    if (err.status === 1 && err.stdout) {
      return { code: 1, result: JSON.parse(err.stdout) };
    }
    throw new Error(`gate crashed (exit ${err.status}): ${err.stderr || err.message}`);
  }
}

function withFixture(spec, fn) {
  const fx = fixture(spec);
  try {
    fn(fx);
  } finally {
    rmSync(fx.dir, { recursive: true, force: true });
  }
}

const emptyAllow = { version: 1, wired: {} };

console.log('bridge-wiring-gate negative tests');

// ---------------------------------------------------------------------------

check('passes when the UI touches nothing', () => {
  withFixture({ uiFiles: { 'app.ts': 'export const x = 1;\n' }, allowlist: emptyAllow }, (fx) => {
    const { code, result } = runGate(fx);
    assert(code === 0, `expected pass, got exit ${code}: ${JSON.stringify(result.failures)}`);
    assert(result.counts.editorCommandVariants === 4, `variant count ${result.counts.editorCommandVariants}`);
    assert(result.counts.tauriCommandsRegistered === 2, 'registered count');
  });
});

check('FAILS when the UI invokes a registered-but-unwired command', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invoke('octavius_ping');\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('octavius_ping') && f.includes('allowlist')),
        `expected allow-list failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('PASSES once the surface is allow-listed with a reason', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invoke('octavius_ping');\n" },
      contractTests: { 'tests/ping.test.ts': 'assert.equal(cmd, "octavius_ping");\n' },
      allowlist: {
        version: 1,
        wired: {
          octavius_ping: {
            reason: 'transport probe',
            ledger: '§10.5',
            contractTest: 'tests/ping.test.ts',
            wiredOn: '2026-09-18',
          },
        },
      },
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 0, `expected pass, got ${JSON.stringify(result.failures)}`);
      assert(result.counts.bridgeCallers === 1, 'caller counted');
    },
  );
});

check('FAILS when the UI invokes a command the shell never registers', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invoke('octavius_nope');\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('octavius_nope') && f.includes('does not register')),
        `expected unregistered failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS on a stale allow-list entry', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': 'export const x = 1;\n' },
      allowlist: { version: 1, wired: { octavius_ghost: { reason: 'gone' } } },
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('octavius_ghost') && f.includes('stale')),
        `expected stale-entry failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS on an @tauri-apps import that is not allow-listed', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "import { invoke } from '@tauri-apps/api/core';\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('@tauri-apps/api/core')),
        `expected tauri-import failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS on an octavius:// event subscription that is not allow-listed', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "listen('octavius://preview-frame', cb);\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('octavius://preview-frame')),
        `expected url-scheme failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('WARNS (but passes) on a defined-but-unregistered endpoint', () => {
  withFixture({ uiFiles: { 'app.ts': 'export const x = 1;\n' }, allowlist: emptyAllow }, (fx) => {
    const { code, result } = runGate(fx);
    assert(code === 0, 'warning must not fail the gate');
    assert(
      result.warnings.some((w) => w.includes('octavius_orphan')),
      `expected orphan warning, got ${JSON.stringify(result.warnings)}`,
    );
  });
});

check('variant counter is brace-depth aware (struct payload commas ignored)', () => {
  withFixture({ uiFiles: { 'app.ts': 'export const x = 1;\n' }, allowlist: emptyAllow }, (fx) => {
    const { result } = runGate(fx);
    // Alpha, Beta { field: String }, Gamma(f64), Delta => 4
    assert(result.counts.editorCommandVariants === 4, `got ${result.counts.editorCommandVariants}`);
  });
});

// ---------------------------------------------------------------------------
// Tauri core plugin commands (added 2026-09-18 with GATE 1.2)
//
// Before this, a UI calling `plugin:event|listen` produced the misleading
// failure "the shell does not register it", and the command was truncated at
// the `|` so it could never be allow-listed. These cases pin the corrected
// behaviour in both directions.
// ---------------------------------------------------------------------------

check('FAILS on an un-allow-listed Tauri core plugin command', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invoke('plugin:event|listen', { event: 'e' });\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some(
          (f) => f.includes('plugin:event|listen') && f.includes('allowlist'),
        ),
        `expected plugin allow-list failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('PASSES once a Tauri core plugin command is allow-listed', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invoke('plugin:event|listen', { event: 'e' });\n" },
      contractTests: {
        'tests/event.test.ts': 'assert.equal(cmd, "plugin:event|listen");\n',
      },
      allowlist: {
        version: 1,
        wired: {
          'plugin:event|listen': {
            reason: 'subscribe',
            ledger: 'GATE 1.2',
            contractTest: 'tests/event.test.ts',
          },
        },
      },
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 0, `expected pass, got ${JSON.stringify(result.failures)}`);
      assert(result.counts.allowlistedSurfaces === 1, 'surface counted');
    },
  );
});

check('the plugin command is captured whole, not truncated at the pipe', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invoke('plugin:event|listen', {});\n" },
      allowlist: { version: 1, wired: { 'plugin:event': { reason: 'truncated key' } } },
    },
    (fx) => {
      const { code, result } = runGate(fx);
      // The truncated key must NOT satisfy the requirement.
      assert(code === 1, 'a truncated allow-list key must not count as a match');
      assert(
        result.failures.some((f) => f.includes('plugin:event|listen')),
        `expected the full command to be reported, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS on a malformed plugin command (missing the "|")', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invoke('plugin:event', {});\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('not a valid Tauri plugin command')),
        `expected malformed-plugin failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS on an allow-list entry no UI file references', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': 'export const x = 1;\n' },
      allowlist: {
        version: 1,
        wired: { 'octavius://never-wired': { reason: 'reserved but unused' } },
      },
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some(
          (f) => f.includes('octavius://never-wired') && f.includes('no UI file references it'),
        ),
        `expected unused-entry failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

// ---------------------------------------------------------------------------
// The project's own `invokeNative` wrapper (added 2026-09-18 with W7.1).
//
// The UI reaches native commands through `invokeNative`, not `invoke`. The gate
// scans source text, so it must know both names — otherwise a surface wired
// through the wrapper is invisible to the tripwire.
// ---------------------------------------------------------------------------

check('SEES invocations made through the invokeNative wrapper', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invokeNative('octavius_ping');\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'the wrapper must not hide the call from the tripwire');
      assert(
        result.failures.some((f) => f.includes('octavius_ping') && f.includes('allowlist')),
        `expected allow-list failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('SEES invokeNative with a generic type argument', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "invokeNative<Transport>('octavius_ping');\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('octavius_ping')),
        `expected the command to be seen, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('does NOT flag a non-command string passed to a helper', () => {
  // `invoke`-shaped calls whose argument is not a command must stay quiet, or
  // the tripwire becomes noise and gets ignored.
  withFixture(
    {
      uiFiles: { 'app.ts': "const fn = (invoke: any) => invoke(cmd, args);\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 0, `expected pass, got ${JSON.stringify(result.failures)}`);
      assert(result.counts.bridgeCallers === 0, 'a variable argument is not a call site');
    },
  );
});

// ---------------------------------------------------------------------------
// Comments are prose, not wiring (added 2026-09-18 with the GATE 1.3 consumer).
//
// The gate scans source text, so it used to count a surface *documented* in a
// doc comment as a call site. Every surface module documents its own event name,
// so the F.6 caller recount drifted upward with pure documentation (observed:
// one new doc comment moved it 19 → 20 while wiring nothing). These cases pin
// the corrected behaviour in both directions, plus the newline preservation that
// keeps the `file:line` in failures trustworthy.
// ---------------------------------------------------------------------------

check('does NOT count a surface mentioned only in a comment', () => {
  withFixture(
    {
      uiFiles: {
        'app.ts':
          '/** Subscribes to `octavius://preview-frame` — documented, not wired. */\n' +
          'export const x = 1;\n',
      },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 0, `expected pass, got ${JSON.stringify(result.failures)}`);
      assert(
        result.counts.bridgeCallers === 0,
        `a comment is not a call site; counted ${result.counts.bridgeCallers}`,
      );
    },
  );
});

check('does NOT treat commented-out code as wired', () => {
  withFixture(
    {
      uiFiles: { 'app.ts': "// invokeNative('octavius_ping');\nconst y = 1;\n" },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 0, `expected pass, got ${JSON.stringify(result.failures)}`);
      assert(result.counts.bridgeCallers === 0, 'commented-out code is not wired');
    },
  );
});

check('keeps failure line numbers accurate through a stripped block comment', () => {
  // Blanking a block comment to a single space would collapse its newlines and
  // silently shift every reported line after it.
  withFixture(
    {
      uiFiles: {
        'app.ts':
          '/**\n' +
          ' * A doc comment mentioning `octavius://not-real`.\n' +
          ' */\n' +
          "invokeNative('octavius_ping');\n",
      },
      allowlist: emptyAllow,
    },
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      const failure = result.failures.find((f) => f.includes('octavius_ping'));
      assert(
        failure,
        `expected a failure naming the command, got ${JSON.stringify(result.failures)}`,
      );
      assert(
        failure.includes('app.ts:4'),
        `the call is on line 4; stripping must preserve newlines — got "${failure}"`,
      );
    },
  );
});

// ---------------------------------------------------------------------------
// Allow-list provability (added 2026-09-18 with GATE 1.6 / 1.7).
//
// I.10.2 requires every wired surface to land "with contract tests + CI grep
// gate". The gate enforced the *grep* half and took the *test* half on trust: an
// entry could name any file — or no file at all — and still pass. That is an
// assertion, not an enforcement, so these cases pin the new rule in both
// directions. Note that every case here already satisfies the *wiring* rules, so
// a failure can only come from the provability rule itself.
// ---------------------------------------------------------------------------

/** A complete, valid entry; `over` replaces fields, `null` deletes them. */
function entry(over = {}) {
  const base = {
    reason: 'why the UI needs it',
    ledger: 'RUST_CONVERSION_LEDGER.md §10.5 / App. H.11',
    contractTest: 'tests/probe.test.ts',
    wiredOn: '2026-09-18',
  };
  for (const [k, v] of Object.entries(over)) {
    if (v === null) delete base[k];
    else base[k] = v;
  }
  return base;
}

const PROVABLE_TEST = 'assert.equal(cmd, "octavius_ping");\n';

/** A fixture whose UI wires `octavius_ping`, which is registered in the shell. */
function withEntry(spec) {
  return {
    uiFiles: { 'app.ts': "invoke('octavius_ping');\n" },
    contractTests: { 'tests/probe.test.ts': PROVABLE_TEST },
    ...spec,
  };
}

function allowPing(entryValue) {
  return { version: 1, wired: { octavius_ping: entryValue } };
}

check('PASSES when the entry is provable (reason + ledger + contract test)', () => {
  withFixture(withEntry({ allowlist: allowPing(entry()) }), (fx) => {
    const { code, result } = runGate(fx);
    assert(code === 0, `expected pass, got ${JSON.stringify(result.failures)}`);
  });
});

check('FAILS when an entry names no contract test', () => {
  withFixture(
    withEntry({ allowlist: allowPing(entry({ contractTest: null })) }),
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some(
          (f) => f.includes('octavius_ping') && f.includes('no "contractTest"'),
        ),
        `expected a missing-contractTest failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS when the named contract test does not exist', () => {
  withFixture(
    withEntry({
      contractTests: {},
      allowlist: allowPing(entry({ contractTest: 'tests/ghost.test.ts' })),
    }),
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some(
          (f) => f.includes('tests/ghost.test.ts') && f.includes('does not exist'),
        ),
        `expected a missing-file failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS when the contract test never references the surface', () => {
  withFixture(
    withEntry({
      contractTests: { 'tests/probe.test.ts': 'assert.equal(cmd, "octavius_other");\n' },
      allowlist: allowPing(entry()),
    }),
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some(
          (f) => f.includes('never references') && f.includes('octavius_ping'),
        ),
        `expected a no-reference failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS when the surface is named only inside a comment', () => {
  // Same rule as `scanUi`: prose is not proof. The key is QUOTED inside the
  // comment on purpose — otherwise the case would fail merely because the
  // literal was absent, and would pass even with comment-stripping removed.
  withFixture(
    withEntry({
      contractTests: {
        'tests/probe.test.ts':
          '/** Covers "octavius_ping" end to end. */\nexport const x = 1;\n',
      },
      allowlist: allowPing(entry()),
    }),
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('never references') && f.includes('comment')),
        `expected the comment mention to be rejected, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS when contractTest points at the module under test, not a test', () => {
  // The module always mentions its own command, so this is the cheapest way to
  // fake provability — and the one the test-file shape exists to block.
  withFixture(
    withEntry({
      contractTests: { 'probe.ts': 'export const cmd = "octavius_ping";\n' },
      allowlist: allowPing(entry({ contractTest: 'probe.ts' })),
    }),
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('not a test file')),
        `expected a non-test-file failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('does NOT accept a longer command that merely starts with the key', () => {
  withFixture(
    withEntry({
      contractTests: { 'tests/probe.test.ts': 'assert.equal(cmd, "octavius_ping_extra");\n' },
      allowlist: allowPing(entry()),
    }),
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'a prefix is not a reference');
      assert(
        result.failures.some((f) => f.includes('never references')),
        `expected the prefix to be rejected, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS when contractTest escapes the repo', () => {
  // "Provable" must mean "by one of this project's own tests" — otherwise an
  // entry could be certified by a file the repo does not contain or review.
  withFixture(
    withEntry({
      contractTests: {},
      allowlist: allowPing(entry({ contractTest: '../outside/probe.test.ts' })),
    }),
    (fx) => {
      const { code, result } = runGate(fx);
      assert(code === 1, 'gate must fail');
      assert(
        result.failures.some((f) => f.includes('resolves outside the repo')),
        `expected an escape failure, got ${JSON.stringify(result.failures)}`,
      );
    },
  );
});

check('FAILS when an entry has no reason', () => {
  withFixture(withEntry({ allowlist: allowPing(entry({ reason: null })) }), (fx) => {
    const { code, result } = runGate(fx);
    assert(code === 1, 'gate must fail');
    assert(
      result.failures.some((f) => f.includes('octavius_ping') && f.includes('no "reason"')),
      `expected a missing-reason failure, got ${JSON.stringify(result.failures)}`,
    );
  });
});

check('FAILS when an entry has no ledger anchor', () => {
  withFixture(withEntry({ allowlist: allowPing(entry({ ledger: null })) }), (fx) => {
    const { code, result } = runGate(fx);
    assert(code === 1, 'gate must fail');
    assert(
      result.failures.some((f) => f.includes('octavius_ping') && f.includes('no "ledger"')),
      `expected a missing-ledger failure, got ${JSON.stringify(result.failures)}`,
    );
  });
});

// ---------------------------------------------------------------------------

console.log(`\n${passed} passed, ${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
