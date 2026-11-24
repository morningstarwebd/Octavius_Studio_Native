// Autonomous implementation loop driver.
//   node autonomous_loop.mjs --init
//   node autonomous_loop.mjs --step
//   node autonomous_loop.mjs --gate
//   node autonomous_loop.mjs --mark-implement <elementId> <file>...
//
// Scans evidence artifacts, computes per-element completeness and indicative parity,
// persists AUTONOMOUS_STATE.json, prints the next element, and decides ACCEPTED.
// Exit codes: 0 = keep looping, 2 = ACCEPTED, 1 = driver error.

import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ATLAS = path.resolve(HERE, '..');
const REPO = path.resolve(ATLAS, '..', '..');
const STATE = path.join(ATLAS, 'AUTONOMOUS_STATE.json');
const LEDGER = path.join(REPO, 'docs', 'all-about-front-end', 'PARITY_LEDGER.md');
const CHECKLIST = path.join(REPO, 'GPUI_PORT_CHECKLIST.md');

// Work units = registry 06 rows (R01–R32). wp = owning work package; native = Deferred.
const ELEMENTS = [
  ['R01', 0, 'Window shell / 3-column split / seams', 'Near'],
  ['R02', 0, 'Navbar + menus + pills', 'Near'],
  ['R03', 0, 'Window menu dropdown + 9 items', 'Near'],
  ['R04', 0, '9 menu rails / submenus / stubs', 'Placeholder'],
  ['R05', 0, 'Export popover', 'Near'],
  ['R06', 0, 'Keyboard Shortcuts dialog', 'Near'],
  ['R07', 9, 'Source Monitor', 'Near'],
  ['R08', 9, 'Program Monitor + transport (native preview)', 'Deferred', true],
  ['R09', 0, 'Media/Project panel + Create New', 'Near'],
  ['R10', 6, 'Media toolbar (10 icon buttons)', 'Wrong geometry'],
  ['R11', 6, 'Editing rail (8 tools + 2 separators)', 'Near'],
  ['R12', 1, 'Effect Controls tab', 'Near'],
  ['R13', 1, 'Text tab', 'Placeholder'],
  ['R14', 1, 'Subtitle Edit tab', 'Placeholder'],
  ['R15', 2, 'Subtitle Animations (12 cards)', 'Missing'],
  ['R16', 2, 'Subtitle Presets (24+ templates)', 'Missing'],
  ['R17', 1, 'Recording tab', 'Placeholder'],
  ['R18', 3, 'Transitions panel (112 entries)', 'Wrong model'],
  ['R19', 4, 'Keyframes panel (7 lanes)', 'Wrong model'],
  ['R20', 4, 'Curve panel', 'Missing'],
  ['R21', 7, 'Expansion / scrim / FLIP (approximation)', 'Missing'],
  ['R22', 0, 'Timeline header / ruler / playhead', 'Near'],
  ['R23', 6, 'Keyframe Editor strip default hidden', 'Wrong model'],
  ['R24', 5, 'Clip context menu (29 rows)', 'Missing'],
  ['R25', 5, 'Label submenu (14 swatches, z re-measure)', 'Missing'],
  ['R26', 5, 'Track-header menu (4 rows)', 'Missing'],
  ['R27', 0, 'Video Scopes floating window', 'Partial'],
  ['R28', 8, 'Effects catalogues + custom panels', 'Placeholder'],
  ['R29', 9, 'Real media import / thumbnails / waveforms', 'Deferred', true],
  ['R30', 9, 'Real preview frames', 'Deferred', true],
  ['R31', 9, 'Auto Cut Silence analysis result', 'Deferred', true],
  ['R32', 9, 'VCS / export runner / screen capture', 'Deferred', true],
].map(([id, wp, surface, klass, native]) => ({ id, wp, surface, klass, native: !!native }));

// Work-package priority: WP-1..8 are the real gaps; WP-0 shell is near-correct
// verification; WP-10 is bookkeeping. Inside a WP, worst class first.
const WP_RANK = (wp) => (wp >= 1 && wp <= 8 ? wp : wp === 0 ? 100 : 101);
const CLASS_RANK = { Missing: 0, 'Wrong model': 1, Placeholder: 2, 'Wrong geometry': 3, Partial: 4, Near: 5, Deferred: 6 };

const STAGES = ['check', 'implement', 'verify', 'superimpose', 'register'];

const exists = (p) => fs.existsSync(p);
const read = (p) => (exists(p) ? fs.readFileSync(p, 'utf8') : '');

function fingerprint() {
  // Cheap source fingerprint: mtimes+size of all GPUI rust files.
  const files = [];
  const walk = (dir) => {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      const p = path.join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else if (e.name.endsWith('.rs')) {
        const s = fs.statSync(p);
        files.push(`${path.relative(REPO, p)}:${s.mtimeMs}:${s.size}`);
      }
    }
  };
  walk(path.join(REPO, 'apps', 'native-gpui', 'src'));
  return crypto.createHash('sha1').update(files.sort().join('|')).digest('hex');
}

function emptyState() {
  return {
    schema: 1,
    startedAt: new Date().toISOString(),
    updatedAt: new Date().toISOString(),
    iteration: 0,
    currentWp: 1,
    currentElement: null,
    elements: {},
    parityHistory: [{
      iteration: 0,
      overall: 30,
      shell: 90,
      panels: 20,
      source: 'baseline — honest 25–35% from DEEP_UI_AUDIT_AND_GPUI_GAP.md §4',
    }],
    sourceFingerprint: fingerprint(),
    accepted: false,
  };
}

function loadState() {
  if (!exists(STATE)) return emptyState();
  try { return JSON.parse(read(STATE)); }
  catch { return emptyState(); }
}

function saveState(s) {
  s.updatedAt = new Date().toISOString();
  s.sourceFingerprint = fingerprint();
  const tmp = STATE + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(s, null, 2));
  fs.renameSync(tmp, STATE);
}

function artifactStatus(el, state) {
  const id = el.id;
  const st = state.elements[id] || {};
  const ledger = read(LEDGER);
  const checkP = path.join(ATLAS, 'measurements', `${id}_check.json`);
  const verifyP = path.join(REPO, 'verify', `${id}_test.txt`);
  // A surface may have several labelled crops (e.g. R13_textbox_compare.json).
  // Accept any id-prefixed artifact, not only the bare id filename.
  const matches = (dir, suffix) => {
    if (!exists(dir)) return [];
    return fs.readdirSync(dir).filter((f) => f.startsWith(`${id}_`) && f.endsWith(suffix));
  };
  const compares = matches(path.join(ATLAS, 'measurements'), '_compare.json');
  const blends = matches(path.join(ATLAS, 'captures', 'superimpose'), '_blend.png');

  const out = {};
  out.check = exists(checkP) ? 'pass' : 'pending';
  out.implement = st.stages?.implement?.status === 'pass' ? 'pass' : 'pending';
  out.verify = exists(verifyP) && /test result: ok/.test(read(verifyP)) ? 'pass' : 'pending';
  out.superimpose = compares.length > 0 && blends.length > 0 ? 'pass' : 'pending';
  out.register = ledger.includes(id) ? 'pass' : 'pending';
  return {
    stages: out,
    attempts: st.attempts || 0,
    lastError: st.lastError || null,
    blockedReason: el.native ? 'Native-only surface — requires real Tauri shell import/preview' : (st.blockedReason || null),
  };
}

function measurable(stages) {
  return STAGES.filter((s) => stages[s] === 'pass').length;
}

function pickNext(state) {
  const evaluated = ELEMENTS.map((el) => {
    const a = artifactStatus(el, state);
    return { el, a, done: STAGES.every((s) => a.stages[s] === 'pass'), native: el.native };
  });
  const candidates = evaluated.filter((x) => !x.done && !x.native && !x.a.blockedReason);
  candidates.sort((a, b) => {
    const wa = WP_RANK(a.el.wp), wb = WP_RANK(b.el.wp);
    if (wa !== wb) return wa - wb;                  // WP-1..8 before shell verification
    const ca = CLASS_RANK[a.el.klass] ?? 9, cb = CLASS_RANK[b.el.klass] ?? 9;
    if (ca !== cb) return ca - cb;                   // Missing/Wrong model/Placeholder first
    const ma = measurable(a.a.stages), mb = measurable(b.a.stages);
    if (ma !== mb) return ma - mb;                   // least complete first
    return a.el.id.localeCompare(b.el.id);           // registry/DOM order
  });
  return candidates[0] || null;
}

function parityFromCompare() {
  const measDir = path.join(ATLAS, 'measurements');
  const vals = [];
  if (exists(measDir)) {
    for (const f of fs.readdirSync(measDir)) {
      if (!f.endsWith('_compare.json')) continue;
      try {
        const d = JSON.parse(read(path.join(measDir, f)));
        const v = d?.metrics?.indicative_pixel_parity_percent;
        if (typeof v === 'number') vals.push(v);
      } catch { /* ignore malformed */ }
    }
  }
  return vals;
}

function progressNumbers(state) {
  const evalAll = ELEMENTS.map((el) => ({ el, a: artifactStatus(el, state) }));
  const applicable = evalAll.filter((x) => !x.el.native);
  const totalStages = applicable.length * STAGES.length;
  const passedStages = applicable.reduce((n, x) => n + measurable(x.a.stages), 0);
  const greenElements = applicable.filter((x) => STAGES.every((s) => x.a.stages[s] === 'pass')).length;
  const vals = parityFromCompare();
  const indicative = vals.length
    ? vals.reduce((a, b) => a + b, 0) / vals.length
    : null;
  return {
    iteration: state.parityHistory.length,
    evidenceCoveragePercent: +(100 * passedStages / totalStages).toFixed(2),
    greenElements,
    applicableElements: applicable.length,
    indicativeParityFromCrops: indicative === null ? null : +indicative.toFixed(2),
    note: 'evidenceCoverage = artifact completeness; indicativeParityFromCrops = mean of crop MAE parities (triage only, not proof of ≤1px geometry)',
  };
}

function gate(state, numbers) {
  const reasons = [];
  const allArtifacts = ELEMENTS.filter((e) => !e.native).every((el) => {
    const a = artifactStatus(el, state);
    return STAGES.every((s) => a.stages[s] === 'pass');
  });
  if (!allArtifacts) reasons.push('not all applicable elements have 5 stage artifacts');
  if (numbers.greenElements !== numbers.applicableElements) reasons.push('not all elements green');
  if (numbers.evidenceCoveragePercent < 100) reasons.push('evidence coverage < 100%');
  // Parity thresholds require independent measurement; crop parity is triage only.
  const p = numbers.indicativeParityFromCrops;
  if (p !== null && p < 85) reasons.push(`indicative crop parity ${p}% < 85%`);
  const checklist = read(CHECKLIST);
  if (/Implemented/.test(checklist)) reasons.push('checklist still contains unverified Implemented marks');
  const passed = reasons.length === 0;
  return { passed, reasons };
}

function report(state, next, numbers, gateResult) {
  console.log('=== AUTONOMOUS LOOP STATUS ===');
  console.log(`iteration: ${state.iteration}`);
  console.log(`evidence coverage: ${numbers.evidenceCoveragePercent}%`);
  console.log(`green elements: ${numbers.greenElements}/${numbers.applicableElements}`);
  console.log(`indicative crop parity: ${numbers.indicativeParityFromCrops ?? 'n/a'}% (triage only)`);
  console.log(`source fingerprint: ${state.sourceFingerprint.slice(0, 12)}`);
  if (next) console.log(`NEXT: ${next.el.id} [WP-${next.el.wp}] ${next.el.surface} — stages: ${JSON.stringify(next.a.stages)}`);
  else console.log('NEXT: none (all applicable elements green)');
  console.log(`GATE: ${gateResult.passed ? 'ACCEPTED' : 'not passed'}`);
  if (!gateResult.passed) gateResult.reasons.forEach((r) => console.log(`  - ${r}`));
}

function main() {
  const [cmd, idArg, ...files] = process.argv.slice(2);
  const state = loadState();

  if (cmd === '--mark-implement') {
    if (!idArg || !files.length) throw new Error('usage: --mark-implement <id> <file>...');
    state.elements[idArg] = state.elements[idArg] || {};
    state.elements[idArg].stages = state.elements[idArg].stages || {};
    state.elements[idArg].stages.implement = {
      status: 'pass',
      files,
      at: new Date().toISOString(),
      sourceFingerprint: fingerprint(),
    };
    saveState(state);
    console.log(`marked IMPLEMENT pass for ${idArg}: ${files.join(', ')}`);
    return 0;
  }

  if (cmd === '--init') {
    const fresh = emptyState();
    saveState(fresh);
    console.log('initialized AUTONOMOUS_STATE.json from baseline');
    return 0;
  }

  if (cmd === '--step' || cmd === '--gate' || !cmd) {
    state.iteration += 1;
    const next = pickNext(state);
    state.currentElement = next ? next.el.id : null;
    state.currentWp = next ? next.el.wp : 10;
    const numbers = progressNumbers(state);
    state.parityHistory.push({
      iteration: numbers.iteration,
      overall: numbers.indicativeParityFromCrops,
      evidenceCoverage: numbers.evidenceCoveragePercent,
      source: 'driver --step',
    });
    const gateResult = gate(state, numbers);
    state.accepted = gateResult.passed;
    saveState(state);
    report(state, next, numbers, gateResult);
    return gateResult.passed ? 2 : 0;
  }

  throw new Error(`unknown command: ${cmd}`);
}

try { process.exit(main()); }
catch (e) { console.error('DRIVER ERROR:', e.message); process.exit(1); }
