const fs = require('fs');
const path = process.env.TEMP + '/opencode/fourpanel/integration_full_utf8.json';
const r = JSON.parse(fs.readFileSync(path, 'utf8'));
for (const s of r.steps) {
  let b = s.value;
  if (b && typeof b === 'object') {
    if (Array.isArray(b.clips)) b = { clips: b.clips.map((c) => `${c.id}:${c.from}-${c.to}`), v1: b.v1 };
    else if (b.tracks && b.sequences) b = { project: b.name };
    else if (Array.isArray(b.mediaAssets)) b = { assets: b.mediaAssets.length, uploads: b.uploads.length };
  }
  const text = s.ok ? (JSON.stringify(b) ?? String(b)) : s.error;
  console.log((s.ok ? 'OK   ' : 'FAIL ') + s.name + ' (' + s.ms + 'ms) ' + text.slice(0, 240));
}
console.log('asset=' + JSON.stringify(r.asset));
console.log('playback=' + JSON.stringify(r.playback));
