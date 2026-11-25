// Authoritative REAL-MEDIA fixture for the 30-minute session.
// Every media layer points at an actual encoded file served from the same
// origin as the deployed React build (apps/editor-ui/out/__behavioral/media).
// No placeholder URLs, no fabricated sources: loop_A/loop_B are real H.264
// encodes of two repo videos, tone_60s is a real WAV encode of a repo tone,
// still_banner.png is a real image. All clips carry real measured durations.
// Layers: 5 video tracks, 1 image track, 3 audio tracks (linked companions),
// 2 text/caption tracks, 1 adjustment layer, 1 color matte = 13 tracks.
export const DURATION_MS = 30 * 60 * 1000;

export const REAL_MEDIA = {
  videoA: { name: 'loop_a_60s.mp4', durMs: 60000, w: 320, h: 240, fps: 30 },
  videoB: { name: 'loop_b_60s.mp4', durMs: 60000, w: 1280, h: 720, fps: 24 },
  audio: { name: 'tone_60s.wav', durMs: 60000 },
  still: { name: 'still_banner.png', w: 512, h: 512 },
};

export const INJECT_30M_REAL = String.raw`(async () => {
  const BASE = 'http://127.0.0.1:3000/__behavioral/media/';
  const V = BASE + 'loop_a_60s.mp4', B = BASE + 'loop_b_60s.mp4';
  const A = BASE + 'tone_60s.wav', I = BASE + 'still_banner.png';
  const uid = (p, i) => p + '_' + String(i).padStart(3, '0');
  let j = {};
  try { j = JSON.parse(localStorage.getItem('acs_project_v1') || '{}'); } catch (e) { j = {}; }
  const TF = () => ({ x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1,
    flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 });
  const clip = (o) => Object.assign({ display: { from: 0, to: 60000 }, trim: { from: 0, to: 60000 },
    transform: TF(), appliedEffects: [], effectIds: [], keyframeIds: [], details: {} }, o);
  const fx = (n, i) => ({ id: 'fx_' + String(n).padStart(4, '0'), kind: 'lumetri-color', enabled: true,
    params: { 'basicCorrection.enabled': true, 'basicCorrection.light.exposure': (i % 7) / 10,
      'basicCorrection.light.contrast': i % 11, 'creative.intensity': 100, 'vignette.amount': -8 } });

  j.tracks = {}; j.clips = {};
  const vids = [], imgs = [], auds = [], texts = [], adjs = [], mattes = [];
  const mkTrack = (prefix, i, type, name) => { const id = uid(prefix, i);
    j.tracks[id] = { id, type, name, clipIds: [], locked: false, hidden: false }; return id; };
  for (let i = 1; i <= 5; i++) vids.push(mkTrack('trackV', i, 'video', 'V' + i));
  imgs.push(mkTrack('trackI', 1, 'video', 'V6 (stills)'));
  for (let i = 1; i <= 3; i++) auds.push(mkTrack('trackA', i, 'audio', 'A' + i));
  for (let i = 1; i <= 2; i++) texts.push(mkTrack('trackT', i, 'text', i === 1 ? 'T1 captions' : 'T2 titles'));
  adjs.push(mkTrack('trackAdj', 1, 'video', 'ADJ'));
  mattes.push(mkTrack('trackMatte', 1, 'video', 'MATTE'));

  let n = 0;
  for (let t = 0; t < vids.length; t++) {
    for (let c = 0; c < 30; c++) {
      const id = uid('clipV', ++n), from = c * 60000;
      const src = (t + c) % 2 === 0 ? V : B;
      const applied = (t === 0 && c === 0) ? [
        fx(n, c),
        { id: 'fx_blur_' + n, kind: 'gaussian-blur', enabled: true,
          params: { blurriness: 4, blurDimensions: 'Horizontal and Vertical', repeatEdgePixels: false } },
        { id: 'fx_crop_' + n, kind: 'crop', enabled: true, params: { left: 0, top: 0, right: 0, bottom: 0 } }
      ] : ((c % 5 === 0) ? [fx(n, c)] : []);
      const linkGroupId = t === 0 ? 'link_' + String(c).padStart(3, '0') : undefined;
      j.clips[id] = clip({ id, trackId: vids[t], type: 'video',
        name: (src === V ? 'loop_a_60s' : 'loop_b_60s') + '_shot_' + String(c + 1).padStart(2, '0') + '.mp4',
        display: { from, to: from + 60000 }, trim: { from: 0, to: 60000 },
        details: { src, previewUrl: src }, appliedEffects: applied,
        effectIds: applied.map(e => e.id), keyframeIds: [], linkGroupId });
      j.tracks[vids[t]].clipIds.push(id);
    }
  }
  n = 0;
  for (let c = 0; c < 30; c++) {
    const id = uid('clipI', ++n), from = c * 60000;
    j.clips[id] = clip({ id, trackId: imgs[0], type: 'image', name: 'still_banner_' + String(c + 1).padStart(2, '0') + '.png',
      display: { from, to: from + 60000 }, trim: { from: 0, to: 60000 },
      details: { src: I, previewUrl: I } });
    j.tracks[imgs[0]].clipIds.push(id);
  }
  n = 0;
  for (let t = 0; t < auds.length; t++) {
    for (let c = 0; c < 30; c++) {
      const id = uid('clipA', ++n), from = c * 60000;
      const linkGroupId = t === 0 ? 'link_' + String(c).padStart(3, '0') : undefined;
      j.clips[id] = clip({ id, trackId: auds[t], type: 'audio', name: 'tone_60s_' + String(c + 1).padStart(2, '0') + '.wav',
        display: { from, to: from + 60000 }, trim: { from: 0, to: 60000 },
        details: { src: A, previewUrl: A }, linkGroupId });
      j.tracks[auds[t]].clipIds.push(id);
    }
  }
  n = 0;
  for (let t = 0; t < texts.length; t++) {
    for (let c = 0; c < 30; c++) {
      const id = uid('clipT', ++n), from = c * 60000;
      const words = Array.from({ length: 8 }, (_, k) => ({ text: 'word' + (k + 1),
        start: k * 7500, end: (k + 1) * 7500 - 40 }));
      const text = t === 0 ? 'Chapter ' + (c + 1) + ': real caption layer' : 'Lower third ' + (c + 1);
      j.clips[id] = clip({ id, trackId: texts[t], type: t === 0 ? 'caption' : 'text',
        name: t === 0 ? 'Caption ' + (c + 1) : 'Title ' + (c + 1),
        display: { from, to: from + 60000 }, trim: { from: 0, to: 60000 },
        details: { src: (t === 0 ? 'caption://' : 'text://') + text, text, words,
          fontSize: t === 0 ? 48 : 80, color: '#ffffff', fontFamily: 'Inter', textAlign: 'center' } });
      j.tracks[texts[t]].clipIds.push(id);
    }
  }
  const adjId = uid('clipAdj', 1);
  j.clips[adjId] = clip({ id: adjId, trackId: adjs[0], type: 'adjustment', name: 'Global adjustment layer',
    display: { from: 0, to: 1800000 }, trim: { from: 0, to: 1800000 },
    appliedEffects: [fx(n, 3)], effectIds: ['fx_' + String(n).padStart(4, '0')] });
  j.tracks[adjs[0]].clipIds.push(adjId);
  for (let c = 0; c < 2; c++) {
    const id = uid('clipMatte', c + 1);
    j.clips[id] = clip({ id, trackId: mattes[0], type: 'colormatte', name: 'Color matte ' + (c + 1),
      display: { from: c * 900000, to: (c + 1) * 900000 }, trim: { from: 0, to: 900000 },
      details: { color: c === 0 ? '#101820' : '#202830' } });
    j.tracks[mattes[0]].clipIds.push(id);
  }

  const trackIds = Object.keys(j.tracks);
  const seq = Object.values(j.sequences || {})[0] || { id: 'seq_main', name: 'Main' };
  seq.trackIds = trackIds; j.sequences = { [seq.id]: seq };

  const assets = [
    { id: 'asset_video_a', name: 'loop_a_60s.mp4', type: 'video', sourceUrl: V,
      nativePath: 'apps/editor-ui/out/__behavioral/media/loop_a_60s.mp4', duration: 60, width: 320, height: 240, fps: 30 },
    { id: 'asset_video_b', name: 'loop_b_60s.mp4', type: 'video', sourceUrl: B,
      nativePath: 'apps/editor-ui/out/__behavioral/media/loop_b_60s.mp4', duration: 60, width: 1280, height: 720, fps: 24 },
    { id: 'asset_audio', name: 'tone_60s.wav', type: 'audio', sourceUrl: A,
      nativePath: 'apps/editor-ui/out/__behavioral/media/tone_60s.wav', duration: 60 },
    { id: 'asset_still', name: 'still_banner.png', type: 'image', sourceUrl: I,
      nativePath: 'apps/editor-ui/out/__behavioral/media/still_banner.png', duration: 60, width: 512, height: 512 },
  ];
  j.mediaAssets = assets;
  j.uploads = assets.map((m) => ({ id: m.id, fileName: m.name, filePath: m.sourceUrl,
    fileSize: 1, contentType: m.type === 'audio' ? 'audio/wav' : (m.type === 'image' ? 'image/png' : 'video/mp4'),
    type: m.type, objectUrl: m.sourceUrl, nativePath: m.nativePath, status: 'completed', progress: 100,
    createdAt: Date.now(), duration: m.duration, width: m.width, height: m.height, fps: m.fps }));
  j.timelineMarkers = Array.from({ length: 30 }, (_, i) => ({ id: 'marker_' + String(i).padStart(3, '0'),
    time: i * 60000, color: ['#EF4444', '#A78BFA', '#22C55E'][i % 3], name: 'Minute ' + (i + 1) }));
  j.markers = j.timelineMarkers;
  j.keyframes = {};
  j.ui = j.ui || {};
  j.ui.selection = [j.tracks[vids[0]].clipIds[0]];
  j.ui.playheadTime = 900000;
  localStorage.setItem('acs_project_v1', JSON.stringify(j));
  return { durationMs: 1800000, tracks: Object.keys(j.tracks).length, clips: Object.keys(j.clips).length,
    markers: 30, assets: assets.length, bytes: JSON.stringify(j).length,
    firstClipId: j.ui.selection[0], seqId: seq.id,
    media: { videoA: V, videoB: B, audio: A, still: I } };
})()`;
