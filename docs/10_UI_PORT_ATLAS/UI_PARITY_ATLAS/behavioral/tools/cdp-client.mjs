// Minimal raw-CDP client for the behavioral parity program.
// No Playwright/Selenium; matches repo policy (raw CDP only).
// Usage: import { openPage, sleep } from './cdp-client.mjs';
import fs from 'node:fs';
import path from 'node:path';

export const CDP = 'http://127.0.0.1:9222';
export const SITE = 'http://127.0.0.1:3000/';
export const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function openPage({ width = 1600, height = 900 } = {}) {
  const page = await (await fetch(`${CDP}/json/new?about:blank`, { method: 'PUT' })).json();
  if (!page?.webSocketDebuggerUrl) throw new Error('no CDP page target');
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
  let seq = 0;
  const pending = new Map();
  const events = [];
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id).resolve(m); pending.delete(m.id); return; }
    events.push({ t: Date.now(), method: m.method, params: m.params });
  };
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, { resolve, reject });
    ws.send(JSON.stringify({ id, method, params }));
    setTimeout(() => {
      if (pending.has(id)) { pending.delete(id); reject(new Error(`CDP timeout: ${method}`)); }
    }, 60000);
  });
  const evaluate = async (expression, awaitPromise = true) => {
    const r = await send('Runtime.evaluate', {
      expression, awaitPromise, returnByValue: true, timeout: 45000,
    });
    if (r.result?.exceptionDetails) {
      throw new Error(`page exception: ${JSON.stringify(r.result.exceptionDetails).slice(0, 1200)}`);
    }
    return r.result?.result?.value;
  };
  const screenshot = async (outDir, name) => {
    fs.mkdirSync(outDir, { recursive: true });
    const shot = await send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
    const file = path.join(outDir, `${name}.png`);
    fs.writeFileSync(file, Buffer.from(shot.result.data, 'base64'));
    return file;
  };
  await send('Page.enable');
  await send('Runtime.enable');
  await send('Log.enable');
  await send('Network.enable');
  await send('Network.setCacheDisabled', { cacheDisabled: true });
  await send('Emulation.setDeviceMetricsOverride', {
    width, height, screenWidth: width, screenHeight: height, deviceScaleFactor: 1, mobile: false,
  });
  const close = async () => {
    try { ws.close(); } catch { /* best effort */ }
    try { await fetch(`${CDP}/json/close/${page.id}`); } catch { /* best effort */ }
  };
  return { send, evaluate, screenshot, events, close, targetId: page.id, width, height };
}

export function writeJson(file, value) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify(value, null, 2));
}

export function appendLog(file, line) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.appendFileSync(file, line + '\n');
}

export async function waitForSelector(page, selector, timeoutMs = 20000) {
  const started = Date.now();
  while (Date.now() - started < timeoutMs) {
    const ok = await page.evaluate(`!!document.querySelector(${JSON.stringify(selector)})`, false);
    if (ok) return Date.now() - started;
    await sleep(250);
  }
  throw new Error(`timeout waiting for ${selector}`);
}
