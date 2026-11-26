import fs from 'fs';
import path from 'path';
import crypto from 'crypto';

const RAW_ROOT = 'docs/70_ULTIMATE_STRESS_TEST/07_RAW';
const OUTPUT_FILE = 'docs/70_ULTIMATE_STRESS_TEST/05_CAPTURE/EVIDENCE_MANIFEST.md';

function getSha256(filePath) {
  const hash = crypto.createHash('sha256');
  const buffer = fs.readFileSync(filePath);
  hash.update(buffer);
  return hash.digest('hex').toUpperCase();
}

function walkDir(dir) {
  let results = [];
  const list = fs.readdirSync(dir);
  for (const file of list) {
    const full = path.join(dir, file);
    const stat = fs.statSync(full);
    if (stat.isDirectory()) {
      results = results.concat(walkDir(full));
    } else {
      results.push({ fullPath: full, size: stat.size, mtime: stat.mtime });
    }
  }
  return results;
}

console.log('Scanning files in 07_RAW...');
const allFiles = walkDir(RAW_ROOT);
console.log(`Found ${allFiles.length} files. Hashing...`);

// Canonical list of all expected artifacts for ULT-20261125-173600-TAURI
const requiredArtifacts = [
  'steps/P00-baseline.json',
  'steps/P01-gates.json',
  'steps/P02-media-inventory.json',
  'steps/P03-A-single.json',
  'steps/P03-B-batch.json',
  'steps/P03-C-repeated-drops.json',
  'steps/P03-D-search-grid.json',
  'steps/P04-A-fixture-inject.json',
  'steps/P04-B-tracks.json',
  'steps/P04-C-clips.json',
  'steps/P04-D-markers.json',
  'steps/P04-E-tools-edits.json',
  'steps/P04-F-inout-zoom.json',
  'steps/P04-G-screenshot.json',
  'steps/P05-A-video-effects.json',
  'steps/P05-B-audio-effects.json',
  'steps/P05-C-peak-effects.json',
  'steps/P05-D-bypass-enable-remove.json',
  'steps/P05-E-param-drags.json',
  'steps/P05-F-transitions.json',
  'steps/P05-G-keyframes.json',
  'steps/P05-H-curves.json',
  'steps/P05-I-masks.json',
  'steps/P05-J-text.json',
  'steps/P05-K-subtitles.json',
  'steps/P06-A-play-pause.json',
  'steps/P06-B-steps-scrub.json',
  'steps/P06-C-rate-quality.json',
  'steps/P06-D-panel-expansion.json',
  'steps/P06-E-workspaces.json',
  'steps/P07-A-source-monitor.json',
  'steps/P07-B-render-in-out.json',
  'steps/P07-C-auto-cut.json',
  'steps/P08-A-vcs-gate.json',
  'steps/P08-B-candidate-rule.json',
  'steps/P08-C-crash-recovery.json',
  'steps/P08-D-negatives.json',
  'steps/P09-A-work-area-export.json',
  'steps/P09-B-control-export.json',
  'steps/P09-C-ws-runtime.json',
  'steps/P09-D-connectors.json',
  'steps/P09-E-cancel-restart.json',
  'steps/P10-A-teardown.json',
  'steps/P10-B-traces-final.json',
  'steps/P10-C-restore-ck0.json',
  'snapshots/pre_test/acs_project_v1.json',
  'snapshots/CK0/project.json',
  'snapshots/CK1/project.json',
  'snapshots/CK2/project.json',
  'snapshots/CK3/project.json',
  'snapshots/CK4/project.json',
  'snapshots/CK5/project.json',
  'snapshots/CK6/project.json',
  'snapshots/CK7/project.json',
  'snapshots/final/perf_probe.json',
  'snapshots/final/presentation_trace.json',
  'snapshots/final/store.json',
  'captures/P01-editor-ready.png',
  'captures/P04-timeline-full.png',
  'captures/P05-subtitles-full.png',
  'exports/P09_work_area.mp4',
  'exports/P09_control.mp4',
  'exports/P09_connector_premiere.zip',
  'exports/P09_connector_davinci.zip',
  'exports/P09_restart.mp4'
];

let totalBytes = 0;
let mediaBytes = 0;
const rows = [];
const relativeMap = new Set();

for (let i = 0; i < allFiles.length; i++) {
  const item = allFiles[i];
  const rel = path.relative(RAW_ROOT, item.fullPath).replace(/\\/g, '/');
  relativeMap.add(rel);
  
  // Also strip the run id prefix if present for matching
  const parts = rel.split('/');
  const relWithoutRun = parts.slice(1).join('/');
  relativeMap.add(relWithoutRun);

  totalBytes += item.size;
  if (rel.includes('/media/')) {
    mediaBytes += item.size;
  }

  const hash = getSha256(item.fullPath);
  const isoTime = item.mtime.toISOString();
  
  // Infer step id
  let stepId = 'P00';
  const m = rel.match(/(P\d{2}[A-Za-z0-9_-]*)/);
  if (m) {
    stepId = m[1];
  } else if (rel.includes('media/')) {
    stepId = 'P02';
  } else if (rel.includes('CK0') || rel.includes('pre_test')) {
    stepId = 'P00';
  } else if (rel.includes('CK1')) {
    stepId = 'P04';
  } else if (rel.includes('CK2')) {
    stepId = 'P04';
  } else if (rel.includes('CK3')) {
    stepId = 'P05';
  } else if (rel.includes('CK4') || rel.includes('CK5') || rel.includes('CK6')) {
    stepId = 'P08';
  } else if (rel.includes('CK7')) {
    stepId = 'P09';
  } else if (rel.includes('final')) {
    stepId = 'P10';
  }

  const lane = 'TAURI';
  const committed = rel.includes('/media/') || rel.includes('/native_tmp/') ? 'no' : 'yes';

  rows.push({
    rel,
    bytes: item.size,
    hash,
    captured_utc: isoTime,
    step_id: stepId,
    lane,
    committed
  });
}

// Sort rows alphabetically by relative path
rows.sort((a, b) => a.rel.localeCompare(b.rel));

// Check missing
let missingCount = 0;
const missingList = [];
for (const req of requiredArtifacts) {
  if (!relativeMap.has(req)) {
    missingCount++;
    missingList.push(req);
  }
}

console.log(`Checked ${requiredArtifacts.length} required artifacts. Missing: ${missingCount}`);
if (missingCount > 0) {
  console.log('Missing items:', missingList);
}

// Format markdown
let md = `# Evidence manifest\n\n`;
md += `**Run id:** ULT-20261125-173600-TAURI  \n`;
md += `**Generated:** ${new Date().toISOString()}  \n`;
md += `**Artifacts Count:** ${rows.length}  \n`;
md += `**Missing Count:** ${missingCount}  \n`;
md += `**Media Bytes:** ${mediaBytes} (${(mediaBytes / (1024 * 1024)).toFixed(2)} MB)  \n`;
md += `**Total Bytes:** ${totalBytes} (${(totalBytes / (1024 * 1024)).toFixed(2)} MB)  \n\n`;

md += `## Summary Counts\n\n`;
md += `\`\`\`\n`;
md += `ARTIFACTS=${rows.length} MISSING=${missingCount} MEDIA_BYTES=${mediaBytes} TOTAL_BYTES=${totalBytes}\n`;
md += `\`\`\`\n\n`;

md += `## Manifest Table\n\n`;
md += `| Relative Path | Bytes | SHA-256 | Captured UTC | Step ID | Lane | Committed |\n`;
md += `|---|---|---|---|---|---|---|\n`;

for (const r of rows) {
  md += `| \`${r.rel}\` | ${r.bytes} | \`${r.hash}\` | ${r.captured_utc} | ${r.step_id} | ${r.lane} | ${r.committed} |\n`;
}

fs.writeFileSync(OUTPUT_FILE, md);
console.log(`Successfully generated ${OUTPUT_FILE}`);
