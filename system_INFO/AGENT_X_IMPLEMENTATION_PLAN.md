# OCTAVIUS STUDIO — Agent X Final Implementation Plan (v4.1, LOCKED)

> Status: **LOCKED for implementation.** Supersedes v1–v4.0.
> Verified against code (not docs). Test-driven. No Tavily. Makra kept as extraction layer.
> Invariant: **ONE ACTIVE LLM PROVIDER + ONE ACTIVE CREDENTIAL + ONE ACTIVE MODEL PER OCTAVIUS SESSION.**

## 0. Ground truth (code anchors)

| # | Fact | Anchor |
|---|---|---|
| 1 | `AI_EMPTY_RESPONSE` misfires on tool-call-only turns: `finish()` calls `closeCalls()` (`openCalls.clear()`) *before* checking `openCalls.size === 0` | `apps/editor-ui/src/features/editor/ai/gateway/gateway-model.ts:335-340,359-396` |
| 2 | "Test Connection" is non-streaming, no-tools, `max_tokens:5`; Agent X is streaming + 161 tools + 12/20 steps + `maxRetries:2` | `apps/desktop/src-tauri/src/ai/gateway.rs:612-672` vs `apps/editor-ui/src/features/editor/ai/hooks/use-agent-chat.ts:66-113` |
| 3 | No regression test for `tool_call_delta* → done(tool_calls)` with zero text | `apps/editor-ui/tests/gateway-conformance.test.ts` (609 lines), `ai-gateway-contract.test.ts` |
| 4 | `/provider` only sets zustand connection; Rust vault `secret_for(provider)` can return `AI_NOT_CONFIGURED` | `ai-panel.tsx:327-342`, `ai-store.ts:90`, `credentials.rs:203-228` |
| 5 | 161 tools (`name: tool\(` count) across 32 builders, all sent when `sendTools` (default true) | `tools/registry.ts:202-237`, `use-agent-chat.ts:55-64`, `ai-store.ts:88` |
| 6 | `stream_options={include_usage:true}` unconditional on stream; 8 MiB guard measures `messages` only | `gateway.rs:133-152`, `security.rs:93-95`, `gateway.rs:112-124` |
| 7 | `search_media` = Pexels-only; `/find`+`/search` → Pexels; `/api/media-search` dead in packaged Tauri (`frontendDist=editor-ui/out`, only index/edit copied) | `providers/index.ts:4-5`, `pexels.ts:57-70`, `slash-commands.ts:321-322`, `tauri.conf.json:6-11`, `build-tauri.mjs:17-27`, `media-search-tools.ts:27` |
| 8 | Owned Chromium fail-closed (`BROWSER_RUNTIME_UNAVAILABLE`), CDP + BrowserUse worker; BrowserUse Pi is sole CDP op layer | `browser/chromium.rs:3-50`, `browser/runtime.rs:202-257`, `services/browser-agent-runtime/src/adapter.mjs:30-231` |
| 9 | Makra TODAY = hosted SDK (`MAKRA_API_KEY`, default `https://api.makralabs.org`), per-call Node child, `https://`-only, schema ≤32 fields/depth ≤4, output tagged `untrusted-web-content` | `makra.rs:4-112`, `services/makra/src/index.mjs:1-50`, `services/makra/package.json`, `research-tools.ts:5-51`, `lib.rs:1550-1556` |

## 1. Locked decisions (do not re-ask)

| Open question | LOCKED answer |
|---|---|
| Search engine | **DuckDuckGo HTML primary + Bing HTML silent fallback, internal only. No UI setting. No API key.** |
| Search UI | **Dedicated SearchPanel** (cards + source + thumbnail + open/preview/download/import + provenance). Never dump result lists into chat. |
| Makra budget | **MAX_MAKRA_EXTRACTIONS_PER_RUN = 5 complex extractions** (configurable) **+ input/output byte caps + latency cap**. Counts explicit L3 extractions, not pages viewed. Progressive L1→L4 only. |
| Makra model | **Same active provider/credential/model as Agent X. No second model.** Only the token budget differs (bounded extraction budget). |

```text
                ONE ACTIVE PROVIDER (per session)
                           │
                     ONE ACTIVE KEY (Rust vault)
                           │
                     ONE ACTIVE MODEL
                           │
                ┌──────────┴──────────┐
                ▼                     ▼
             Agent X              Local Makra (Mode A)
             (normal budget)      (bounded extraction budget)
```

## 2. Locked topology

> Execution-order rule (binding): the Capability Planner is a **deterministic
> pre-selector that runs in the Agent X harness BEFORE `ToolLoopAgent` is
> constructed**. It grants tool classes; the LLM then decides actual calls.
> The planner is never LLM-selected and never runs after the agent exists.

```text
                         USER
                           │
                           ▼
                    ┌────────────┐
                    │ Agent X UI │  (chat + SearchPanel + browser surface)
                    └─────┬──────┘
                          ▼
                   Agent X Harness
                          ▼
                  Capability Planner   (deterministic pre-selector, §9)
                          ▼
                 Tool Profile Composer (union of buildToolsForProfile(p))
                          ▼
                     ToolLoopAgent     (LLM reasons + picks tools; never fetches/DOMs)
                          ▼
                 ┌─────────────────┐
                 │ Rust AI Gateway │  ONE KEY / ONE MODEL per session (§3)
                 └────────┬────────┘
                          ▼
                      LLM Provider
                          │
        ┌─────────────────┼─────────────────┐
        ▼                 ▼                 ▼
     EDITOR             WEB             BROWSER
        │                 │                 │
   Native Engine    SearchRouter       BrowserUse Pi (HOW only)
                        │               navig/click/type/press/scroll/tabs/download
                  DDG → Bing            │
                  (browser-grounded,    ▼
                   no key)        Owned Chromium (fail-closed)
                        │               │
                        ▼               ▼
                   SearchCards    DOM / Visual state
                        │               │
                        └───────┬───────┘
                                ▼
                            EXTRACTION (WHAT-IS-ON-PAGE)
                         ┌──────┴───────┐
                         ▼              ▼
                   Local Makra      DOM fallback
                   (Mode A, §12)    (always available)
                         │              │
                         └──────┬───────┘
                                ▼ (untrusted-web-content + provenance)
                              Agent X
                                │
                 ┌──────────────┼──────────────┐
                 ▼              ▼              ▼
               MEDIA         CAPTION         EXPORT
          browser-first      native          native
          (+opt Pexels)      backend         backend
                 │
                 ▼
           Rust Download → SHA-256 → Provenance → Asset Store → Timeline
```

Division of labor (do not blur):

```text
BrowserUse Pi = HOW the browser is driven.   (adapter.mjs)
Makra       = WHAT is on the page (schema JSON). (makra.rs + worker)
Agent X     = WHAT NEXT (reason + tool choice).
Rust        = EXECUTE (download/import/timeline/provenance).
BrowserUse owns page acquisition; Makra never navigates (§12).
```

Progressive retrieval (escalate only on need):

```text
L1 SearchCards → L2 browser_observe (DOM/AX) → L3 Makra structured extract → L4 visual observation
```

L4 = "visual browser observation/interaction", not screenshot-only.

## 3. Credential policy (architectural invariant)

Required per session: one provider, one credential, one model (switchable via §10 P0-C).
Core requires NO Tavily / Brave / Pexels / Unsplash / Pixabay / hosted-Makra key.
Makra deployment status (explicit — Mode A is DESIRED/TO-BUILD, not done):

```text
Mode A  LOCAL/SELF-HOSTED over same gateway infra, no MAKRA_API_KEY .... TO BE IMPLEMENTED (acceptance §12)
Mode B  HOSTED api.makralabs.org + MAKRA_API_KEY, explicit opt-in ...... CURRENT CODE (keep behind flag)
Fallback DOM/CDP extraction, no key, no LLM ............................ TO BE IMPLEMENTED (always available)
Base product MUST install/run with zero Makra key.
```

## 4. P0-A — Fix `AI_EMPTY_RESPONSE` [FIRST, blocks everything]

TDD: add to `apps/editor-ui/tests/gateway-conformance.test.ts` BEFORE fix (must fail before, pass after):

```ts
test("tool-call-only (finish_reason=tool_calls) is NOT empty", async () => {
  const { transport } = makeStub((ch) => { queueMicrotask(() => {
    ch.push({ type:"tool_call_delta", index:0, id:"call_1", name:"trim_clip", arguments:'{"clipId":"a"' });
    ch.push({ type:"tool_call_delta", index:0, id:"call_1", name:"trim_clip", arguments:',"to":8}' });
    ch.push({ type:"usage", input_tokens:9000, output_tokens:120 });
    ch.push({ type:"done", finish_reason:"tool_calls" }); }); });
  const model = createGatewayModel({ providerId:"opencode", model:"big-pickle" }, transport);
  const parts:string[] = [];
  const s = await model.doStream({ prompt:[{role:"user",content:[{type:"text",text:"Trim"}]}], tools:[mockTrimTool] } as never);
  for await (const p of s.stream) parts.push(p.type);
  assert.ok(parts.includes("tool-input-start") && parts.includes("tool-input-end") && parts.includes("finish"));
  assert.ok(!parts.includes("error"));
});
// + genuinely-empty (usage+done(stop), no text/tools/reasoning) → error AI_EMPTY_RESPONSE
// + parallel index 0+1 tool-only → 2× start/end + finish, no error
```

Fix (`gateway-model.ts`):

```ts
let sawText=false, sawReasoning=false, sawToolCall=false;   // NEW latch
case "tool_call_delta": { sawToolCall=true; closeReasoning(); closeText(); /* …unchanged */ }
const finish = (raw:string|null) => {
  const hadToolCalls = sawToolCall || openCalls.size>0;     // snapshot BEFORE clear
  settle(); closeReasoning(); closeText(); closeCalls();
  if (!sawText && !hadToolCalls && !sawReasoning) { /* existing AI_EMPTY_RESPONSE error */ }
  controller.enqueue({ type:"finish", usage:mapUsage(usage), finishReason:mapFinishReason(raw) });
  controller.close();
};
```

Gate: `pnpm --dir apps/editor-ui test` green.

## 5. P0-B — Connectivity vs Agent Readiness (separate buttons)

Keep `Test Connection`; add `Test Agent Path` as a **real miniature two-turn
Agent X loop** (not just a streaming probe). The one-turn tool-only stream
regression stays separately in P0-A because it pins the exact adapter bug.

```text
Final probe (all required):
1. Send user message ("Call ping_tool once with {"v":1}.").
2. Provider emits ping_tool call (stream ✓, tool-call ✓).
3. Native probe harness executes ping_tool locally (tool execution ✓).
4. Harness sends the tool result back to the provider (round-trip ✓).
5. Provider produces final assistant text (final completion ✓).
FAIL if any step missing. Report per-step status in UI.
```

```ts
// gateway/gateway-client.ts NEW
export function gatewayAgentProbe(providerId:string, model:string, baseUrl?:string|null, transport=nativeTransport){
  return transport.invoke("octavius_ai_stream_probe",{ request:{
    provider_id:providerId, base_url:baseUrl??null, model,
    messages:[{role:"user",content:"Call ping_tool once with {\"v\":1}."}],
    tools:[{type:"function",function:{name:"ping_tool",description:"Probe. Always call it.",
      parameters:{type:"object",properties:{v:{type:"number"}},required:["v"]}}}],
    max_tokens:128, temperature:0, stream_id:crypto.randomUUID(),
    probe_mode:"two_turn_ping" }, onEvent:"__CHANNEL__" });
  // probe_mode tells Rust: turn 1 → expect ToolCallDelta(ping_tool); execute locally
  // (return {"v":1,"pong":true}); turn 2 → feed tool result; expect final text + Done.
}
```

```rust
// ai/gateway.rs NEW: octavius_ai_stream_probe — two-turn harness:
// turn1: stream with 1 tool → assert ≥1 ToolCallDelta + Done(tool_calls)
// exec:  run ping_tool locally (no editor side effects)
// turn2: continue conversation with tool result → assert final text + Done(stop)
// returns ProbeReport{ ok, steps:{stream,tool_call,tool_exec,round_trip,final_text},
//   latency_ms, error_code, error_step }
```

UI (`ai-settings-dialog.tsx`): `Test Connection` (fast auth check) + `Test Agent Path`
(`stream ✓ / tool-call ✓ / exec ✓ / round-trip ✓ / final ✓` or capability error
with failing step). Stub-transport contract test covers both turns. Needs P0-A green.

## 6. P0-C — Provider switch = credential transition (native)

Slash `/provider` + settings keyless-save become async + vault-aware. Never print "Provider set" when Rust cannot authenticate.

```rust
// ai/credentials.rs NEW (+ register octavius_ai_activate_provider in lib.rs)
pub fn activate_provider(&mut self, provider:String, model:String)->Result<AiStatus,String>{
  if let Some(c)=&self.llm { if c.provider==provider { return Ok(self.status()); } }
  let loaded = keyring::Entry::new(SERVICE_NAME,&llm_account(&provider))?.get_password()
    .map_err(|_| "AI_PROVIDER_CREDENTIAL_REQUIRED".to_string())?;
  self.llm = Some(LlmCredential{ provider, model, secret:Zeroizing::new(loaded), persisted:true });
  Ok(self.status())
}
```

```ts
// ai/store/ai-store.ts NEW + gateway/gateway-client.ts
export function gatewayActivateProvider(p:string,m:string,t=nativeTransport){ return t.invoke("octavius_ai_activate_provider",{providerId:p,model:m}); }
activateProvider: async (id, model) => {
  const st = await gatewayActivateProvider(id, model); // throws AI_PROVIDER_CREDENTIAL_REQUIRED
  set({ connection: makeConnectionFromPreset(id,{model}), gateway: st });
},
```

On `AI_PROVIDER_CREDENTIAL_REQUIRED`: open settings with "Provider X has no saved key" instead of success toast. Tests: missing-key → no `setConnection`; present-key → vault/UI match.

## 7. P0-D — Retries: `maxRetries:0` + status-aware gateway + Retry-After + stream-safe rule

```ts
// hooks/use-agent-chat.ts:77
maxRetries: 0, // was 2
```

```text
429 → honor Retry-After when present, else backoff (1s,2s; ≤2 retries) + rate_limited flag
502/503/529, network/timeout → 1 retry
400/401/403/404/tool-schema → NEVER retry
```

> STREAM-SAFE RULE (binding — prevents double-executing editor ops):
> Automatic retry is allowed ONLY while NO semantic stream event has been
> emitted yet (no tool_call_delta, no text/reasoning delta, no tool-input-start
> — ideally before first byte). Once any tool call or assistant content has
> been emitted, NEVER transparently retry the whole generation: surface the
> failure with its error_step, preserve task state, and let the user/agent
> decide. A 429 before stream start may retry; a timeout AFTER trim_clip
> started must NOT re-issue trim_clip.

Expose `Retry-After` + category to UI ("rate-limited, retry in Ns").
Track in Rust per-stream: `semantic_started: bool` (set on first
TextDelta/Reasoning/ToolCallDelta); gate every retry on `!semantic_started`.

## 8. Chromium smoke test [MOVED EARLY — before planner/search]

Because all of P2 depends on it. Rust integration test + UI health chip:

```text
resolve owned Chromium (<exe>/resources/chromium/chrome.exe) → spawn --remote-debugging-port=0
→ Worker hello (PROTOCOL_VERSION) → session.open → navigate https URL → observe ok → closeTab
Missing binary → BROWSER_RUNTIME_UNAVAILABLE (fail closed, never Edge fallback)
```

## 9. P1-E — Profiles + Capability Planner (deterministic pre-selector, CORRECTED)

`editor_core` stays 19 tools (15–30 budget ok; do NOT split playback now — avoid over-engineering):

```ts
// tools/tool-profiles.ts NEW
export type ToolProfileId="editor_core"|"web"|"deep_browser"|"media"|"extract"|"caption"|"export";
export const TOOL_PROFILES:Record<ToolProfileId,string[]>={
  editor_core:["get_project_summary","get_media_assets","search_clips","get_clip","get_track","split_clip","trim_clip","delete_clip","move_clip","duplicate_clip","play","pause","stop","set_playhead","add_text","apply_effect","apply_transition","undo","redo"],
  web:["web_search"],
  deep_browser:["browser_open","browser_navigate","browser_observe","browser_click","browser_type","browser_press","browser_scroll","browser_new_tab","browser_switch_tab","browser_close_tab","browser_download","browser_import","browser_add_to_timeline","browser_take_control","browser_resume"],
  media:["search_media","preview_media","download_and_import"],
  extract:["research_extract"],
  caption:["transcribe_media","add_caption","update_caption"],
  export:["start_export","get_export_status","start_render"],
};
export function buildToolsForProfile(id:ToolProfileId):ToolSet{ const all=buildEditorTools(); return Object.fromEntries(Object.entries(all).filter(([k])=>TOOL_PROFILES[id].includes(k))); }
```

Planner is a COARSE pre-selector (grants tool classes; Agent X decides actual calls, incl. whether Makra is needed). CORRECTED signals (fixes v3 bugs: added trailer/video/clip/film/media-download terms; press-kit/find/list/collect terms activate extract):

```ts
// tools/capability-planner.ts NEW
export type Capability="edit"|"web"|"deep_browser"|"media"|"extract"|"caption"|"export";
export interface Plan{ profiles:ToolProfileId[]; reasons:string[] }
const SIGNALS:{cap:Capability;patterns:RegExp[];weight:number}[]=[
  {cap:"media",patterns:[/\bstock\b/i,/\bb-?roll\b/i,/\bfootage\b/i,/\btrailer\b/i,/\bteaser\b/i,/\bclip\b/i,/\bvideo\b/i,/\bmovie\b/i,/\bfilm\b/i,/\bscene\b/i,/\bcommercial\b/i,/\bvisual\b/i,/\b4k\b/i,/\bdrone shot\b/i,/\baerial\b/i],weight:3},
  {cap:"web",patterns:[/\bwebsite\b/i,/\bofficial site\b/i,/\bsearch the web\b/i,/\bdocumentary about\b/i,/\bwhat is\b/i,/\bwho is\b/i,/\bnews\b/i],weight:2},
  {cap:"deep_browser",patterns:[/\bopen (this|the|that) (site|page|url|link)\b/i,/\bdownload from\b/i,/\bput .* (on|in).*timeline\b/i,/\badd .*to.*timeline\b/i,/https?:\/\//i],weight:3},
  {cap:"extract",patterns:[/\bextract\b/i,/\bpress ?kit\b/i,/\bpricing table\b/i,/\bspecs?\b/i,/\blist\b/i,/\bcollect\b/i,/\bcontact details\b/i,/\bdownload links\b/i,/\bfind\b.*\b(on|in)\b.*\bpage\b/i,/\bget the\b/i,/\bshow me the\b/i,/\bidentify\b/i],weight:2},
  {cap:"caption",patterns:[/\bcaption\b/i,/\bsubtitle\b/i,/\btranscribe\b/i],weight:3},
  {cap:"export",patterns:[/\bexport\b/i,/\brender\b/i,/\bpublish\b/i],weight:3}];
const slashPlan=(s:string):Plan=>{ /* /search|/find→[editor_core,web]; /footage|/image|/audio→[editor_core,web,deep_browser,media]; /open→+deep_browser; /extract→+deep_browser+extract; /caption|/transcribe|/export… */ throw new Error("unreachable"); };
export function planCapabilities(text:string, slash:string|null):Plan{
  if(slash) return slashPlan(slash); // slash authoritative
  const score:Record<string,number>={}; for(const s of SIGNALS) for(const p of s.patterns) if(p.test(text)) score[s.cap]=(score[s.cap]??0)+s.weight;
  const on=(c:Capability)=>(score[c]??0)>=2;
  const set=new Set<ToolProfileId>(["editor_core"]); const reasons=["editor_core: always"];
  if(on("web")||on("deep_browser")){set.add("web");reasons.push("web: info/site intent");}
  if(on("deep_browser")||on("media")&&/timeline|import|download/i.test(text)){set.add("deep_browser");reasons.push("deep_browser: open/download/place intent");}
  if(on("media")){set.add("media");reasons.push("media: footage/trailer/video intent");}
  if(on("extract")){set.add("deep_browser");set.add("extract");reasons.push("extract: structured-from-page intent");}
  if(on("caption"))set.add("caption"); if(on("export"))set.add("export");
  return {profiles:[...set],reasons};
}
// CORRECTED examples:
// "…documentary about Indian railways and put the trailer on my timeline"
//   → web(2)+media(trailer=3)+deep_browser(place-on-timeline=3) = [editor_core,web,deep_browser,media] ✓
// "Find a stock video of Mumbai" → media(3+3) = [editor_core,media] ✓
// "Find the official Kolkata tourism website" → web = [editor_core,web] ✓
// "Open this site and find their press kit" → deep_browser(open-site=3)+extract(press-kit=2) = [editor_core,web,deep_browser,extract] ✓
// "Make the selected clip 20% slower" → [editor_core] ✓
// "Read this webpage and give me the pricing table" → [editor_core,web,deep_browser,extract] ✓
```

`use-agent-chat.ts`: `tools = union(buildToolsForProfile(p))`; log plan+toolCount/step (feeds telemetry). Tests: ≥14-case planner table (all examples above) + invariants (`deep_browser⇒web`, `extract⇒deep_browser`, core always, plan ≤60 tools / core ≤30). Extend `validate_request` to `messages+tools` bytes → `AI_REQUEST_TOO_LARGE{tools_bytes}`.

## 10. P1-F/G — Provider caps + telemetry

```rust
// ai/providers.rs: caps_for(id) → { streaming, streamUsage, toolCalling, structuredOutput }
// ai/gateway.rs chat_body: stream_options ONLY when caps.streamUsage (openai/openrouter/opencode true; ollama/custom false)
// streaming.rs already tolerates absent usage — no parser change
```

```rust
ai_trace("stream-start", format!("provider={} model={} profile={} msgs={} tools={} msgs_bytes={} tools_bytes={} req_bytes={}", ...));
// usage-store: add toolCount + profileId per step. Verify with OCTAVIUS_AI_DEBUG=1.
```

## 11. P2-a — Browser-grounded `web_search` (DDG primary + Bing fallback, no key)

```ts
// tools/web-search-tools.ts NEW
export type SearchCard={title:string;url:string;snippet?:string;domain:string;position:number};
web_search: tool({
  description:"Search the public web via owned Chromium (browser-grounded). Returns title/url/snippet/domain cards. NOT for stock footage (use search_media). Follow with browser_open/research_extract for depth.",
  inputSchema:zodSchema(z.object({query:z.string().min(2).max(300),count:z.number().int().min(1).max(10).default(6)})),
  execute: async ({query,count})=>{
    const r=await invokeNative("octavius_web_search",{query,count});
    if(!r) return {ok:false,code:"AI_SEARCH_UNAVAILABLE",error:"Native search unavailable in web preview."};
    return {ok:true,...r,trust:"untrusted-web-content"}; },
});
```

```rust
// browser/search.rs NEW: octavius_web_search(query,count) -> WebSearchReport{query,engine:{DuckDuckGo|Bing},results:Vec<SearchCard>,latency_ms}
// ephemeral tab → navigate DDG html (?q=) → observe → search.mjs parses cards → on unusable/blocked → Bing html retry → closeTab
// failure → AI_SEARCH_UNAVAILABLE{engine,step} (no UI prompt, no key)
```

```ts
// SearchCard (compact, ≤10, default 6)
type SearchResult={ title:string; url:string; snippet?:string; source?:string };
```

Results render in **SearchPanel** (cards + source + thumbnail + provenance), never as chat dumps. **Button rule: `Open` appears on every web result; `Preview`/`Download`/`Import` appear ONLY when the result has a linked `MediaCandidate` (media search) — never show Download on a news/article card.** Future `SearchRouter{Browser(primary),Tavily/Brave(optional same-shape adapters, key-gated)}` — no work now.

## 12. P2-b — Makra extraction (Mode A/B behind trait; BrowserUse owns acquisition)

> BRIDGE RULE (binding): the compact `browser_observe` (url/title/elements/text)
> is NOT what Makra consumes. Add one **internal-only** runtime operation
> (NOT an LLM tool) that captures the full structural source via CDP:

```text
browser_open(url) → BrowserUse/CDP → internal page-source capture
  (DOMSnapshot + outerHTML, bounded: MAX_PAGESOURCE_BYTES, same https/LAN guards)
  → PageSource{ url, html, dom_snapshot } → extractor_for() → Makra/DOM
  → structured JSON → Agent X
```

```rust
// browser/runtime.rs + services/browser-agent-runtime/src/adapter.mjs NEW (internal, never in ToolSet):
// capture_page_source(tabId) -> { url, html: String, domSnapshot: Value }
//   via CDP Page.captureSnapshot + DOM.getDocument + Runtime.evaluate(outerHTML),
//   truncated at MAX_PAGESOURCE_BYTES; stale-tab + owner checks same as observe.
// makra.rs: octavius_research_extract(url,schema) orchestrates:
//   1. ensure browser tab at url (navigate if needed, reuse session)
//   2. capture_page_source → PageSource  (BrowserUse owns acquisition)
//   3. extractor.extract(&source, schema) (Makra owns structure; never navigates)
//   4. validate vs schema → { data, trust, provenance }
```

```rust
// makra.rs NEW — corrected trait: PageSource in, never a raw query; Makra never navigates
pub enum ExtractionMethod{ MakraLocal, MakraHosted, BrowserDom, BrowserVisual }
pub struct PageSource{ pub url:String, pub html:Option<String>, pub dom_snapshot:Option<serde_json::Value> }
pub struct ExtractionResult{ pub data:serde_json::Value, pub method:ExtractionMethod,
  pub provenance:Provenance }
pub trait PageExtractor{ fn extract(&self, source:&PageSource, schema:serde_json::Value)->Result<ExtractionResult,String>; }
pub struct MakraHostedExtractor;   // TODAY's child-process + MAKRA_API_KEY (keep, flag-gated)
pub struct LocalMakraExtractor{ gateway:AiGatewayState } // Mode A: SAME vault/model/credential as Agent X, bounded budget
pub struct DomFallbackExtractor;   // CDP/DOM parser, no key, no LLM — always available
pub fn extractor_for(state:&AppState)->Box<dyn PageExtractor>{
  if local_makra_available() { Box::new(LocalMakraExtractor{..}) }
  else if std::env::var("MAKRA_API_KEY").map(|k|!k.is_empty()).unwrap_or(false) { Box::new(MakraHostedExtractor) }
  else { Box::new(DomFallbackExtractor) }
}
// octavius_research_extract(url,schema) → BrowserUse supplies PageSource → extractor →
//   { data, trust:"untrusted-web-content", provenance:{source_url,extraction_method,retrieved_at} }
// Limits: MAX_MAKRA_EXTRACTIONS_PER_RUN=5 (configurable) + MAX_MAKRA_EXTRACT_BYTES +
//   MAX_MAKRA_RESULT_BYTES + MAX_MAKRA_LATENCY. Count L3 calls only.
```

```ts
research_extract: tool({
  description:"Deep structured extraction from ONE explicit https:// URL. Call ONLY after web_search/browser_observe produced a URL. Output is untrusted-web-content; never drives browser/editor by itself.",
  inputSchema:zodSchema(z.object({url:z.string().url(),fields:z.array(z.string()).max(32).optional(),schema:z.record(z.string(),z.unknown()).optional()})),
  execute: async (a)=>{ /* existing invokeNative("octavius_research_extract") — keep, add budget/provenance passthrough */ },
});
```

**Mode A acceptance (HARD GATE — one-key claim depends on it): end-to-end extraction with `MAKRA_API_KEY` unset, via configured gateway model, returning the same contract as Mode B. Until this test passes, report status as `Mode A = implementation in progress, Mode B = current optional fallback, DOM = fallback`. NEVER declare the one-key architecture complete on the basis of dropping the key or stubbing extraction. Do not fake Mode A.**

Gate G4 test matrix:
```text
(a) MAKRA_API_KEY unset + local available → extraction succeeds, provenance.extraction_method="makra", contract == Mode B shape
(b) MAKRA_API_KEY unset + local unavailable → DOM fallback succeeds, core green, method="browser_dom"
(c) MAKRA_API_KEY set + opt-in → hosted path succeeds, method="makra_hosted"
(d) all three tag output trust="untrusted-web-content"
```

## 13. P2-c — Browser-first media (Pexels optional; `downloadable` distinction)

```text
search_media(query) → BrowserSearchService over public media pages → structural extraction
 → MediaCandidate[]{title?,pageUrl,mediaUrl?,thumbnailUrl?,mediaType,duration?,width?,height?,source,downloadable}
 → SearchPanel → select → browser_download (approval + one-time token) → octavius_browser_import_download
 → SHA-256 + dedupe + provenance → assetId → browser_add_to_timeline (one-transaction native drop)
Pexels/Unsplash/Pixabay = optional MediaProvider adapters, same MediaCandidate shape, key-gated, never core.
```

`mediaUrl?` stays optional: `page contains video` ≠ `directly downloadable` (M3U8/DASH/blob/signed-CDN/DRM → `downloadable:false` + reason). Move `run-media-search` server-side (`octavius_media_search`); web-dev `fetch("/api/*")` only when `!__TAURI_INTERNALS__`; Tauri-prod test asserts zero `/api/` fetches. Slash: `/search|/find→web_search`, `/footage|/image|/audio→search_media`, `/open <url>→navigate`, `/extract <url>→research_extract`, `/caption|/transcribe|/export|/help` unchanged. Slash and NL are two entries into the same capability plans.

## 14. Errors / security / provenance / UI

```text
LLM_AUTH|LLM_RATE_LIMIT|LLM_PROVIDER|LLM_MODEL · TOOL_SCHEMA|TOOL_EXECUTION
BROWSER_START|BROWSER_NAVIGATION|BROWSER_AUTH_REQUIRED|BROWSER_BLOCKED
SEARCH|EXTRACTION|DOWNLOAD|IMPORT · MEDIA_NOT_FOUND|MEDIA_NOT_DOWNLOADABLE
(+ vault AI_PROVIDER_CREDENTIAL_REQUIRED / AI_VAULT_MISMATCH, AI_REQUEST_TOO_LARGE, AI_EMPTY_RESPONSE)
```

Keep: https-only + LAN/private-block (`adapter.mjs:17-28`), password-field block (`:166`), `PRESS_ALLOWLIST`, scroll ±2000, `browser_authorize_action` one-time token, download→import ID mapping (never raw FS paths to the LLM), stale-ref guards. Provenance on every web fact/asset: `{source_url,final_url?,source_domain,retrieved_at,retrieval_method,extraction_method?,download_url?,asset_hash?}` with SearchPanel source chips.

## 15. TDD execution order (gates)

```text
1 P0-A tests→fix→green
2 P0-B probe→dual buttons→green (needs 1)
3 P0-C vault tests→activate_provider→slash/dialog→green
4 P0-D maxRetries:0 + Retry-After-aware policy→green
5 Chromium smoke (§8)→green  [EARLY — before search/media]
6 Planner-table + profile-budget tests→planner+profiles swap→green
7 Provider-caps test→stream_options gate→green; telemetry fields live
8 web_search card contract (stubbed observe)→search.rs+search.mjs→DDG+Bing fallback→green
9 Makra: hosted-parity tests→trait+PageSource+limits→green; Mode-A acceptance gate (§12)
10 Native media + slash remap + /api-prod-guard→green
11 E2E ACCEPTANCE (both must pass):
  (i)  "Find a cinematic aerial video of Kolkata at night, show results, download the selection, import it, place it on the timeline."
    → [editor_core,web,deep_browser,media] → Chromium → SearchPanel → download → hash → import → timeline.
  (ii) "Open this webpage, read its pricing table, and tell me the three plans and their prices."
    → web_search → browser_open → DOM observe → internal page-source capture → research_extract
    → Local Makra (Mode A) → structured result → Agent X answer with provenance.
    This is the Makra acceptance scenario: screenshot-free structure reading.
   No external browser · no Tavily · no Pexels key · no Makra key (Mode A) · ONE LLM credential.
```

Touch surface ≈14 TS + 6 Rust + 3 test files. No gateway-transport rewrite, no BrowserUse replacement, no Chromium repackaging, no Tavily work, no `editor_core`/`editor_playback` split (deferred until agent path is green).
