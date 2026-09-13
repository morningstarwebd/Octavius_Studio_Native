import { test } from "node:test";
import assert from "node:assert/strict";

import { transcribeViaProvider } from "../src/features/editor/ai/utils/provider-transcribe";
import type { AIConnectionConfig } from "../src/features/editor/ai/types";

const CFG: AIConnectionConfig = {
  id: "openai",
  label: "OpenAI",
  baseUrl: "https://api.openai.com/v1",
  apiKey: "sk-test",
  model: "gpt-test",
  transport: "browser",
};

test("provider transcription: word granularities path is preferred and power words are marked", async (t) => {
  const calls: string[] = [];
  const originalFetch = globalThis.fetch;
  t.after(() => {
    globalThis.fetch = originalFetch;
  });
  globalThis.fetch = (async (input: any) => {
    const url = typeof input === "string" ? input : input.url;
    calls.push(String(url));
    assert.ok(String(url).includes("audio/transcriptions"), "should call the audio endpoint");
    return new Response(
      JSON.stringify({
        words: [
          { word: "This", start: 0, end: 0.2 },
          { word: "is", start: 0.2, end: 0.35 },
          { word: "100%", start: 0.35, end: 0.6 },
          { word: "free", start: 0.6, end: 0.9 },
        ],
      }),
      { status: 200, headers: { "Content-Type": "application/json" } },
    );
  }) as typeof fetch;

  const res = await transcribeViaProvider(CFG, new File(["x"], "a.wav"), { intensity: "medium" });
  assert.equal(res.ok, true);
  assert.equal(res.words?.length, 4);
  // "100%" and "free" get power-marked; plain words don't.
  assert.equal(res.words?.[2].is_power, true);
  assert.equal(res.words?.[3].is_power, true);
  assert.equal(res.words?.[0].is_power, undefined);
  assert.equal(calls.length, 1, "no fallback second call when words already returned");
});

test("provider transcription: derives word timings from segments when granularity is rejected", async (t) => {
  const originalFetch = globalThis.fetch;
  t.after(() => {
    globalThis.fetch = originalFetch;
  });
  let attempt = 0;
  globalThis.fetch = (async () => {
    attempt++;
    if (attempt === 1) {
      // Gateway rejects the timestamp_granularities param.
      return new Response(JSON.stringify({ error: "unsupported" }), { status: 400 });
    }
    return new Response(
      JSON.stringify({
        segments: [{ text: "hello amazing world", start: 1.0, end: 2.0 }],
      }),
      { status: 200, headers: { "Content-Type": "application/json" } },
    );
  }) as typeof fetch;

  const res = await transcribeViaProvider(CFG, new File(["x"], "a.wav"), {});
  assert.equal(res.ok, true, JSON.stringify(res));
  assert.equal(attempt, 2, "should retry without the granularity param");
  const words = res.words ?? [];
  assert.equal(words.length, 3);
  assert.ok(Math.abs(words[0].start - 1.0) < 0.2);
  assert.ok(Math.abs(words[2].end - 2.0) < 0.2);
});

test("provider transcription: 404 fails fast with a clear reason (backend fallback follows)", async (t) => {
  const originalFetch = globalThis.fetch;
  t.after(() => {
    globalThis.fetch = originalFetch;
  });
  globalThis.fetch = (async () => new Response("nope", { status: 404 })) as typeof fetch;

  const res = await transcribeViaProvider(CFG, new File(["x"], "a.wav"), {});
  assert.equal(res.ok, false);
  assert.match(res.reason ?? "", /no audio transcription endpoint/);
});

test("provider transcription: no baseUrl fails immediately", async () => {
  const res = await transcribeViaProvider({ ...CFG, baseUrl: "" }, new File(["x"], "a.wav"), {});
  assert.equal(res.ok, false);
  assert.match(res.reason ?? "", /No AI provider configured/);
});
