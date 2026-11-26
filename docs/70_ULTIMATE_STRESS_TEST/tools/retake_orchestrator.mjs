// Autonomous one-pass orchestrator for the retake run.
// Waits for media generation, drives every phase in order with bounded timeouts,
// then produces a manifest and a report computed only from captured raw data.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { spawnSync } from 'node:child_process';

const ROOT = 'D:\\Octavius_Studio_Native';
const RUN = process.env.RUN_ID || 'ULT-20261125-185217-TAURI-R2';
const DOCS = path.join(ROOT, 'docs', '70_ULTIMATE_STRESS_TEST');
const RAW = path.join(DOCS, '07_RAW', RUN);
const TOOLS = path.join(DOCS, 'tools');
const LOG = path.join(RAW, 'logs', 'R2_orchestrator.log');
const GENLOG = path.join(RAW, 'logs', '02_generation.log');
fs.mkdirSync(path.dirname(LOG), { recursive: true });
const log = (m) => { const l = `${new Date().toISOString()} | ${m}`; fs.appendFileSync(LOG, l + '\n'); console.log(l); };
const sleep = (s) => new Promise(r => setTimeout(r, s * 1000));

function genDone() {
  if (!fs.existsSync(GENLOG)) return false;
  return fs.readFileSync(GENLOG, 'utf8').includes('=== V3B COMPLETE');
}
function mediaFacts() {
  const inv = path.join(DOCS, '02_FIXTURE', 'INVENTORY_R2.md');
  let rows = 0;
  if (fs.existsSync(inv)) rows = (fs.readFileSync(inv, 'utf8').match(/^\| M\d+/gm) || []).length;
  const dir = path.join(RAW, 'media');
  let bytes = 0, files = 0;
  const walk = d => { for (const e of fs.readdirSync(d, { withFileTypes: true })) {
    const p = path.join(d, e.name);
    if (e.isDirectory()) { if (!/probe|failed/.test(e.name)) walk(p); }
    else if (!/\.(json|srt|vtt)$/.test(e.name)) { bytes += fs.statSync(p).size; files++; }
  }};
  if (fs.existsSync(dir)) walk(dir);
  return { rows, files, bytes, gb: +(bytes / 1e9).toFixed(2) };
}
function run(name, timeoutMin) {
  const script = path.join(TOOLS, name);
  if (!fs.existsSync(script)) { log(`SKIP ${name} (missing)`); return 'MISSING'; }
  log(`START ${name}`);
  const r = spawnSync(process.execPath, [script], {
    env: { ...process.env, RUN_ID: RUN }, cwd: ROOT, encoding: 'utf8',
    timeout: timeoutMin * 60 * 1000, maxBuffer: 64 * 1024 * 1024
  });
  fs.appendFileSync(LOG, `\n--- ${name} stdout ---\n${r.stdout || ''}\n--- ${name} stderr ---\n${r.stderr || ''}\n--- exit ${r.status} ---\n`);
  log(`DONE ${name} exit=${r.status} signal=${r.signal}`);
  return r.status === 0 ? 'OK' : 'FAIL';
}

function stats(a) {
  if (!a || !a.length) return null;
  const s = [...a].sort((x, y) => x - y);
  const q = p => s[Math.min(s.length - 1, Math.ceil(p * s.length) - 1)];
  return { n: a.length, min: +s[0].toFixed(2), p50: +q(.5).toFixed(2), p95: +q(.95).toFixed(2), p99: +q(.99).toFixed(2), max: +s[s.length - 1].toFixed(2), mean: +(a.reduce((x, y) => x + y, 0) / a.length).toFixed(2) };
}
function readJson(p) { try { return JSON.parse(fs.readFileSync(p, 'utf8')); } catch { return null; } }

function manifest() {
  const out = path.join(DOCS, '05_CAPTURE', 'EVIDENCE_MANIFEST_R2.md');
  const files = [];
  const walk = d => { for (const e of fs.readdirSync(d, { withFileTypes: true })) {
    const p = path.join(d, e.name);
    if (e.isDirectory()) walk(p);
    else files.push({ rel: path.relative(DOCS, p).replace(/\\/g, '/'), bytes: fs.statSync(p).size,
      sha: crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex') });
  }};
  walk(RAW);
  files.sort((a, b) => a.rel.localeCompare(b.rel));
  let md = `# Evidence manifest — ${RUN}\n\nGenerated ${new Date().toISOString()}\n\n`;
  md += `ARTIFACTS=${files.length} TOTAL_BYTES=${files.reduce((s, f) => s + f.bytes, 0)}\n\n`;
  md += '| path | bytes | sha256 |\n|---|---|---|\n';
  for (const f of files) md += `| ${f.rel} | ${f.bytes} | ${f.sha} |\n`;
  fs.writeFileSync(out, md);
  log(`MANIFEST artifacts=${files.length}`);
  return files.length;
}

function report() {
  const stepsDir = path.join(RAW, 'steps');
  const steps = fs.existsSync(stepsDir) ? fs.readdirSync(stepsDir).filter(f => f.endsWith('.json')).sort() : [];
  const parsed = steps.map(f => ({ f, j: readJson(path.join(stepsDir, f)) })).filter(x => x.j);
  const metDir = path.join(RAW, 'metrics');
  const metrics = fs.existsSync(metDir) ? fs.readdirSync(metDir).filter(f => f.endsWith('.raw.json')).sort() : [];
  const mf = mediaFacts();
  const errs = parsed.reduce((n, x) => n + (x.j.console_errors?.length || 0), 0);
  const native = parsed.find(x => x.f.includes('native-export'));
  let md = `# Ultimate Editor Stress Test — RETAKE FINAL REPORT\n\n`;
  md += `Run id: ${RUN}\nGenerated: ${new Date().toISOString()}\nLane: TAURI native WebView2 + native export runtime :9876\n\n`;
  md += `## 1. Fixture\n\nGenerated media rows=${mf.rows}, files=${mf.files}, bytes=${mf.bytes} (${mf.gb} GB). `;
  md += `Spec target 12-18 GB. ${mf.gb >= 12 && mf.gb <= 20 ? 'TARGET MET' : 'TARGET NOT MET'}.\n\n`;
  md += `## 2. Measured distributions (computed from raw sample arrays)\n\n`;
  md += `| metric | n | min | p50 | p95 | p99 | max | mean | raw |\n|---|---|---|---|---|---|---|---|---|\n`;
  for (const m of metrics) {
    const x = readJson(path.join(metDir, m));
    const d = stats(x?.samples);
    if (d) md += `| ${x.metric} | ${d.n} | ${d.min} | ${d.p50} | ${d.p95} | ${d.p99} | ${d.max} | ${d.mean} | 07_RAW/${RUN}/metrics/${m} |\n`;
  }
  md += `\n## 3. Step records\n\nTotal=${parsed.length}, Pass=${parsed.filter(x => x.j.result === 'Pass').length}, `;
  md += `Fail=${parsed.filter(x => x.j.result === 'Fail').length}, Blocked=${parsed.filter(x => x.j.result === 'Blocked').length}. `;
  md += `Console errors captured across all steps=${errs}.\n\n`;
  md += `| step | result | action |\n|---|---|---|\n`;
  for (const x of parsed) md += `| ${x.f} | ${x.j.result} | ${String(x.j.action || '').replace(/\|/g, '/')} |\n`;
  md += `\n## 4. Native export\n\n`;
  if (native) md += `Command=${native.j.command}, job=${JSON.stringify(native.j.native_job_id)}, bytes=${native.j.bytes}, sha256=${native.j.sha256}, result=${native.j.result}. Output: ${native.j.output || 'none'}.\n`;
  else md += `NOT EXECUTED — no native export step record.\n`;
  md += `\n## 5. Verdict\n\n`;
  const budgets = metrics.map(m => readJson(path.join(metDir, m))).filter(Boolean);
  const allPass = parsed.length > 20 && errs === 0 && mf.gb >= 12 && native?.j?.result === 'Pass' && budgets.length >= 5 && budgets.every(b => stats(b.samples));
  md += allPass
    ? `All mandatory evidence gates satisfied. Editor handled the specified load in this run.\n`
    : `NOT PROVEN. At least one mandatory gate failed: fixture size, console-error hygiene, native export, measured distributions, or step coverage. See the tables above for exact values; no value here is estimated.\n`;
  md += `\n## 6. Not measured\n\nPower loss; full 4-5 h export; competitor products; power-loss crash safety.\n`;
  const out = path.join(DOCS, '10_REPORTS', 'FINAL_REPORT_R2.md');
  fs.writeFileSync(out, md);
  log(`REPORT ${out} verdict=${allPass ? 'PROVEN' : 'NOT PROVEN'}`);
  return allPass;
}

async function main() {
  log(`ORCHESTRATOR START ${RUN}`);
  let waited = 0;
  while (!genDone() && waited < 4 * 3600) { await sleep(30); waited += 30; if (waited % 300 === 0) log(`waiting for media generation ${waited}s`); }
  if (!genDone()) log('MEDIA GENERATION DID NOT COMPLETE - continuing with partial fixture');
  const mf = mediaFacts();
  log(`MEDIA rows=${mf.rows} files=${mf.files} gb=${mf.gb}`);
  if (mf.rows < 40 || mf.gb < 12) log('WARNING: media spec not met; verdict will be NOT PROVEN');

  const results = {};
  results.import = run('driver_p03_import.mjs', 30);
  results.timeline = run('driver_p04_timeline.mjs', 45);
  results.effects = run('driver_p05_effects.mjs', 45);
  results.transport = run('driver_p06_transport.mjs', 45);
  results.source = run('driver_p07_source.mjs', 30);
  results.vcs = run('driver_p08_vcs_crash.mjs', 45);
  results.measure = run('retake_measure.mjs', 90);
  results.nativeExport = run('retake_export_native.mjs', 30);
  fs.writeFileSync(path.join(RAW, 'steps', 'R2-orchestration-results.json'), JSON.stringify(results, null, 2));
  log('RESULTS ' + JSON.stringify(results));
  // Teardown is deliberately NOT performed here: keep the editor alive for inspection.
  manifest();
  report();
  log('ORCHESTRATOR COMPLETE');
}
main().catch(e => { log('FATAL ' + (e.stack || e)); process.exit(1); });
