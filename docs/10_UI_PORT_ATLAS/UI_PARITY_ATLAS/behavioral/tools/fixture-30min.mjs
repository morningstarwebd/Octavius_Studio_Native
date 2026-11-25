// Realistic 30-minute project fixture injected into the React editor's own
// localStorage project schema. Derived from the working
// UI_PARITY_ATLAS/tools/react_capture.mjs INJECT block (same storage quirks:
// non-blob details.src, mediaAssets/uploads as arrays, text:// and caption://
// tokens, transform fields present on every clip).
export const DURATION_MS = 30 * 60 * 1000;

export const INJECT_30M = String.raw`(async () => {
  const uid = (p, i) => p + '_' + String(i).padStart(4, '0');
  let j = {};
  try { j = JSON.parse(localStorage.getItem('acs_project_v1') || '{}'); } catch (e) { j = {}; }
  const SRC = 'http://127.0.0.1:3000/__audit/test-video.mp4';
  const TF = () => ({ x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
    flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 });
  const clip = (o) => Object.assign({ display: { from: 0, to: 5000 }, trim: { from: 0, to: 5000 },
    transform: TF(), appliedEffects: [], effectIds: [], keyframeIds: [], details: {} }, o);
  const fx = (i) => ({ id: 'fx_' + String(i).padStart(4, '0'), kind: 'lumetri-color', enabled: true,
    params: { 'basicCorrection.enabled': true, 'basicCorrection.light.exposure': (i % 7) / 10,
      'basicCorrection.light.contrast': i % 11, 'creative.intensity': 100, 'vignette.amount': -8 } });

  j.tracks = {};
  const trackIds = [];
  const videoTracks = [], audioTracks = [], textTracks = [];
  for (let i = 1; i <= 5; i++) {
    const id = uid('trackV', i);
    j.tracks[id] = { id, type: 'video', name: 'V' + i, clipIds: [], locked: false, hidden: false };
    videoTracks.push(id); trackIds.push(id);
  }
  for (let i = 1; i <= 3; i++) {
    const id = uid('trackA', i);
    j.tracks[id] = { id, type: 'audio', name: 'A' + i, clipIds: [], locked: false, hidden: false };
    audioTracks.push(id); trackIds.push(id);
  }
  for (let i = 1; i <= 2; i++) {
    const id = uid('trackT', i);
    j.tracks[id] = { id, type: 'text', name: 'T' + i, clipIds: [], locked: false, hidden: false };
    textTracks.push(id); trackIds.push(id);
  }

  j.clips = {};
  let n = 0;
  for (let t = 0; t < videoTracks.length; t++) {
    for (let c = 0; c < 24; c++) {
      const id = uid('clipV', ++n), from = c * 75000, to = from + 75000;
      const applied = (t === 0 && c === 0) ? [
        fx(n),
        { id: 'fx_blur_' + n, kind: 'gaussian-blur', enabled: true,
          params: { blurriness: 4, blurDimensions: 'Horizontal and Vertical', repeatEdgePixels: false } },
        { id: 'fx_crop_' + n, kind: 'crop', enabled: true, params: { left: 0, top: 0, right: 0, bottom: 0 } }
      ] : ((c % 5 === 0) ? [fx(n)] : []);
      j.clips[id] = clip({ id, trackId: videoTracks[t], type: 'video',
        name: 'shot_' + String(t + 1) + '_' + String(c + 1).padStart(2, '0') + '.mp4',
        display: { from, to }, trim: { from: 0, to: 75000 },
        details: { src: SRC, previewUrl: SRC },
        appliedEffects: applied, effectIds: applied.map((e) => e.id), keyframeIds: [] });
      j.tracks[videoTracks[t]].clipIds.push(id);
    }
  }
  n = 0;
  for (let t = 0; t < audioTracks.length; t++) {
    for (let c = 0; c < 30; c++) {
      const id = uid('clipA', ++n), from = c * 60000, to = from + 60000;
      j.clips[id] = clip({ id, trackId: audioTracks[t], type: 'audio',
        name: 'dialogue_' + String(t + 1) + '_' + String(c + 1).padStart(2, '0') + '.wav',
        display: { from, to }, trim: { from: 0, to: 60000 },
        details: { src: SRC, previewUrl: SRC } });
      j.tracks[audioTracks[t]].clipIds.push(id);
    }
  }
  n = 0;
  for (let t = 0; t < textTracks.length; t++) {
    for (let c = 0; c < 30; c++) {
      const id = uid('clipT', ++n), from = c * 60000, to = from + 60000;
      const wordStep = 60000 / 8;
      const words = Array.from({ length: 8 }, (_, k) => ({ text: 'word' + (k + 1),
        start: k * wordStep, end: (k + 1) * wordStep - 40 }));
      const text = t === 0 ? 'Chapter ' + (c + 1) : 'Lower third ' + (c + 1);
      j.clips[id] = clip({ id, trackId: textTracks[t], type: t === 0 ? 'caption' : 'text',
        name: t === 0 ? 'Caption ' + (c + 1) : 'Title ' + (c + 1),
        display: { from, to }, trim: { from: 0, to: 60000 },
        details: { src: (t === 0 ? 'caption://' : 'text://') + text, text, words,
          fontSize: t === 0 ? 48 : 80, color: '#ffffff', fontFamily: 'Inter', textAlign: 'center' } });
      j.tracks[textTracks[t]].clipIds.push(id);
    }
  }

  const seq = Object.values(j.sequences)[0] || { id: 'seq_main', name: 'Main' };
  seq.trackIds = trackIds;
  j.sequences = { [seq.id]: seq };

  j.mediaAssets = Array.from({ length: 12 }, (_, i) => ({
    id: 'asset_' + String(i).padStart(4, '0'),
    name: 'source_' + String(i + 1).padStart(2, '0') + '.mp4',
    type: i < 9 ? 'video' : 'audio', sourceUrl: SRC,
    nativePath: 'D:/media/source_' + String(i + 1).padStart(2, '0') + '.mp4',
    duration: 75, width: 1920, height: 1080 }));
  j.uploads = j.mediaAssets.map((m) => ({ id: m.id, fileName: m.name, filePath: m.sourceUrl,
    fileSize: 15728640, contentType: m.type === 'audio' ? 'audio/wav' : 'video/mp4',
    type: m.type, objectUrl: m.sourceUrl, nativePath: m.nativePath,
    status: 'completed', progress: 100, createdAt: Date.now(),
    duration: m.duration, width: m.width, height: m.height }));

  j.timelineMarkers = Array.from({ length: 30 }, (_, i) => ({
    id: 'marker_' + String(i).padStart(3, '0'), time: i * 60000,
    color: ['#EF4444', '#A78BFA', '#22C55E'][i % 3], name: 'Beat ' + (i + 1) }));
  j.markers = j.timelineMarkers;
  j.keyframes = {};
  j.ui = j.ui || {};
  j.ui.selection = [videoTracks[0] && j.tracks[videoTracks[0]].clipIds[0] || ''];
  j.ui.playheadTime = 900000;
  localStorage.setItem('acs_project_v1', JSON.stringify(j));
  return { durationMs: 1800000, tracks: Object.keys(j.tracks).length,
    clips: Object.keys(j.clips).length, markers: j.timelineMarkers.length,
    assets: j.mediaAssets.length, bytes: JSON.stringify(j).length,
    firstClipId: j.ui.selection[0], seqId: seq.id };
})()`;
