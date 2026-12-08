const fs = require('fs');
const log = fs.readFileSync(process.env.TEMP + '/opencode/fourpanel/integration_full.log', 'utf8');
const line = log.split(/\r?\n/).find((l) => l.startsWith('RESULTS='));
const r = JSON.parse(line.slice(8));
for (const s of r.steps) {
  const v = s.value;
  let brief = v;
  if (v && typeof v === 'object') {
    if (v.clips) brief = { clips: v.clips, v1: v.v1 };
    else if (v.tracks && v.sequences) brief = { project: v.name, tracks: Object.values(v.tracks).map((t) => t.name) };
    else if (v.mediaAssets) brief = { assets: v.mediaAssets.length, uploads: v.uploads.length };
  }
  const text = s.ok ? String(JSON.stringify(brief) ?? String(brief)) : s.error;
  console.log((s.ok ? 'OK   ' : 'FAIL ') + s.name + ' (' + s.ms + 'ms) ' + text.slice(0, 260));
}
console.log('asset=' + JSON.stringify(r.asset));
console.log('playback=' + JSON.stringify(r.playback));
