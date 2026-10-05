import { browserService } from "@/features/browser-agent";
import { isStaleRefusal } from "@/features/browser-agent/types";
import { type Clip, engineStore } from "@/features/editor/engine";
import { tool, zodSchema } from "ai";
import { z } from "zod";
import { requiresApproval } from "./approval-policy";
import { resolvePlacementInput } from "./placement";
import { needsInputResult } from "./preconditions";

function failure(error: unknown) {
	return {
		ok: false,
		error: error instanceof Error ? error.message : String(error),
	};
}

function result(value: unknown) {
	return { ok: true, ...(value as Record<string, unknown>) };
}

/**
 * The universal ref tuple (Â§0.B.2), shared by all eleven ref-taking tools.
 *
 * `pageStateId` is **REQUIRED**, not `.optional()`. That single `.optional()` was
 * the defect: with it, a caller who omitted the field got a request that sailed
 * past the outer fence and acted on whatever happened to hold that ref. Â§0.B.2
 * makes `STALE_PAGE` a universal boundary rather than a per-tool convention, and
 * a boundary you can walk through by omitting a field is not a boundary.
 *
 * The ref itself is `ref`, not `elementId`. The elementId form could address an
 * element the model had never been shown, which is the thing the ref lifecycle
 * exists to prevent.
 */
const refSchema = z.object({
	ref: z
		.string()
		.min(1)
		.describe(
			"The element ref from your most recent browser_perceive. Refs die on ANY page change.",
		),
	pageStateId: z
		.string()
		.min(1)
		.describe(
			"The pageStateId from the same browser_perceive call. Must match exactly; a mismatch means the page changed and the ref is dead.",
		),
	authorizationToken: z
		.string()
		.min(32)
		.optional()
		.describe(
			"One-time token from browser_authorize_action, for a sensitive target.",
		),
});

/**
 * Shared description clause for every ref-taking tool.
 *
 * A model that does not know a ref dies on navigation will try to reuse it, get
 * `STALE_PAGE`, and try again. Saying it up front is cheaper than the retry.
 */
const REF_LIFECYCLE =
	"The ref and pageStateId must both come from your most recent browser_perceive. " +
	"Any navigation, click that changes the page, or form submit kills every ref from " +
	"the previous page state - if you get STALE_PAGE, perceive again rather than retrying.";

/**
 * Run an action with **exactly one** stale-recovery attempt.
 *
 * `maxRetriesPerAction: 1` is not a tuning knob. A React re-render usually settles
 * on the second look, so one retry recovers the common case. A page that does not
 * settle would loop forever, and a loop is strictly worse than an error: the user
 * watches a cursor move and nothing happens.
 *
 * The two stale codes are handled differently, and the difference matters:
 *
 *   - `STALE_ELEMENT` / `TAB_MISMATCH` -> the *element* moved. Re-perceive and
 *     retry **once**, with the same ref (the adapter re-acquires by fingerprint).
 *   - `STALE_PAGE` -> the whole document is new. Every ref is dead. Retrying the
 *     same ref is guaranteed to fail again, so this returns a directive telling the
 *     model to perceive. That is the difference between recovering and looping.
 */
async function withStaleRecovery(
	run: () => Promise<unknown>,
	options: {
		/** Re-run after a stale element. Called at most once. */
		retry?: () => Promise<unknown>;
		/** What the model should do instead, when retrying cannot help. */
		perceiveDirective?: string;
	} = {},
): Promise<unknown> {
	try {
		return await run();
	} catch (error) {
		const code = codeOf(error);
		if (!isStaleRefusal(code)) throw error;

		if (code === "STALE_PAGE" || !options.retry) {
			// A new document, or a refusal we have no second attempt for.
			throw new Error(
				`${code}: ${
					options.perceiveDirective ??
					"The page changed, so every ref from the previous page state is dead. " +
						"Call browser_perceive again and use a fresh ref from it."
				}`,
			);
		}

		// One retry, and only one. A second failure propagates.
		return await options.retry();
	}
}

/** Pull the wire code out of an adapter error message. */
function codeOf(error: unknown): string {
	const message = error instanceof Error ? error.message : String(error);
	const head = message.split(":")[0]?.trim() ?? "";
	return head;
}

export function buildBrowserTools() {
	return {
		browser_open: tool({
			description:
				"Open/ensure the embedded Agent X browser inside Octavius (persistent WebView2 child, same session the user sees). Never launches an external Chrome window. First step of any browser-first research run. On BROWSER_HOST_RUNTIME_BROKEN, stop and tell the user to restart Octavius â€” never retry-loop a broken runtime.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result({ status: await browserService.open() });
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_research_expand: tool({
			description:
				"Open the NEXT discovered research lead in its own persistent tab (multi-source expansion). One lead per call so a Cloudflare wall on one site cannot cost the others. Call browser_research_status between steps for the measured coverage. " +
				"stops: target_met (the breadth objective is satisfied - present the candidates), tab_ceiling (8 research tabs are open - close nothing, the tabs ARE the trail). " +
				"NOT a stop: no_leads_left. That only means this search's pool ran dry; the response then carries next_discovery, so call browser_research_discover and keep expanding. The run is only finished at target_met or discovery_exhausted - never stop just because one round found nothing new. " +
				"skipped: auth_required (a wall - call browser_research_takeover for the human; the domain stays blocked until a human clears it AND browser_research_resume verifies the live page, so never retry it yourself), no_media (read but no usable media), not_found (the page itself is missing - dead URL consumed, domain stays eligible for other URLs, tab recycled; never present a 404 as a candidate). The tab stays open in every case. " +
				"Read progress (usable_candidates, distinct_domains) from the response - never count the domains yourself. " +
				"When the response carries recycled_from_domain, say so plainly: you reused the tab because that domain's inspection was already committed, e.g. 'Reusing tab 4 (Getty committed), now inspecting Pixabay'. A tab changing sites without explanation reads as you wandering off." +
				" Each opened page is then scanned natively (bounded scroll + fresh reads in the SAME tab, new evidence folded into the SAME task): the response carries a scan block — batches, new_candidates, stopped_because — so per-source depth is measured, never hand-driven with extract/scroll loops.",
			inputSchema: zodSchema(
				z.object({
					taskId: z
						.string()
						.min(1)
						.describe("The task_id from browser_research_start."),
				}),
			),
			execute: async ({ taskId }) => {
				try {
					return result({
						report: await browserService.researchExpand(taskId),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_research_discover: tool({
			description:
				"Continue a research task when browser_research_expand returns next_discovery. Asks the NEXT RELATED question on the SAME search tab and folds any new domains into the SAME task_id, ledger and candidates - no new tab, no new search from scratch. " +
				"You do not choose the query: it is derived from what this task already asked, and the response echoes the query that actually ran. " +
				"Read new_domains in the response. If it is 0 the search genuinely found nothing new; call browser_research_expand again to spend the new leads it did return. " +
				"After a discovery round, go straight back to browser_research_expand - do not re-search by hand. " +
				"Stopping is decided by browser_research_expand's stop field: target_met means present the candidates, discovery_exhausted means report the measured coverage honestly rather than calling it a success at 10. " +
				"Discovery is bounded, so this call can also fail with RESEARCH_DISCOVERY_EXHAUSTED when the query family is spent. That is a genuine end, not a failure to work around.",
			inputSchema: zodSchema(
				z.object({
					taskId: z
						.string()
						.min(1)
						.describe("The task_id from browser_research_start."),
				}),
			),
			execute: async ({ taskId }) => {
				try {
					return result({
						round: await browserService.researchDiscover(taskId),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_research_status: tool({
			description:
				"Re-read one research task's MEASURED progress: sources inspected, distinct domains vs the 10 required, candidates found, blocked domains, leads remaining. The numbers are runtime counters, not your claims â€” never report a count you did not read from here.",
			inputSchema: zodSchema(
				z.object({
					taskId: z
						.string()
						.min(1)
						.describe("The task_id from browser_research_start."),
				}),
			),
			execute: async ({ taskId }) => {
				try {
					return result({
						status: await browserService.researchStatus(taskId),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_research_takeover: tool({
			description:
				"Hand an authentication/Cloudflare wall to the human WITHOUT losing the research task. Keeps the same tab, session, URL and the task's ledger â€” no new browser, no new tab, no restart, no re-search. " +
				"After they finish AND explicitly confirm they are done, call browser_research_resume on the SAME task_id: it re-reads the exact tab and only recovers the source when the live page proves the wall is gone. Then STOP and wait for that confirmation - never poll browser_research_resume to check whether they finished; resume verifies evidence, it does not wait for the human. Never resume a research wall with browser_resume + browser_perceive by hand, and never declare it cleared yourself — the verdict belongs to the resume report's wall_cleared field, not to your impression of what the user did. " +
				"Use this instead of browser_take_control when the wall happened during a research run, so the task knows which domain is finished.",
			inputSchema: zodSchema(
				z.object({
					taskId: z
						.string()
						.min(1)
						.describe("The task_id from browser_research_start."),
					reason: z
						.string()
						.min(1)
						.describe(
							"What the wall is (captcha, login, cloudflare). Shown to the user in the activity feed.",
						),
					tabId: z
						.string()
						.min(1)
						.optional()
						.describe("The tab with the wall. Defaults to the active tab."),
				}),
			),
			execute: async ({ taskId, reason, tabId }) => {
				try {
					return result({
						status: await browserService.researchTakeover(
							taskId,
							reason,
							tabId,
						),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_research_resume: tool({
			description:
				"Verify a research wall ONLY after the human explicitly confirms they finished with it. Re-reads the exact takeover tab and classifies the LIVE page: wall still present (or tab unreadable) changes nothing - the block, the ownership and the tab stay as they are. Wall gone lifts the block, returns the tab to you, and admits the recovered page like an expansion lead. " +
				"Never call this speculatively and never poll it to check on the human: every authentication and every verification challenge is solved by the human, never by you - this tool only verifies what they already did. " +
				"Read wall_cleared in the response, never decide it yourself: true means continue the same task_id with browser_research_expand; false means leave the domain alone and research other sites. " +
				"Takes the SAME task_id as the takeover. Pass the tabId from the takeover/expand report when you have it; omit it and the task's most recent unrecovered wall is used. " +
				"RESEARCH_NO_WALL_TO_RESUME means the task has no wall waiting — do not invent one, just continue expanding.",
			inputSchema: zodSchema(
				z.object({
					taskId: z
						.string()
						.min(1)
						.describe("The task_id from browser_research_start."),
					tabId: z
						.string()
						.min(1)
						.optional()
						.describe(
							"The wall tab. Omit it to resume the task's most recent unrecovered wall.",
						),
				}),
			),
			execute: async ({ taskId, tabId }) => {
				try {
					return result({
						resume: await browserService.researchResume(taskId, tabId),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_research_acquire: tool({
			description:
				"Acquire ONE ranked research candidate into the Media Library. Native does all of it: plan, human gate, provider, streaming download, byte validation, SHA-256, deduplication, provenance record, and the normal Octavius import. You pass evidence; you make no acquisition decisions. " +
				"sourceUrl must be a candidate URL that browser_research_expand already returned for this task. " +
				"directMediaUrl is the file's own URL ONLY when the page actually exposes one; NEVER pass a page URL, a preview/thumbnail URL, or a URL you guessed or assembled. If you have not seen a real media URL, omit it — an omitted URL returns unsupported, which is an honest answer, not a failure to work around. " +
				"Read terminal in the response, never decide it yourself: " +
				"imported = a validated asset is now in the Media Library (reused_asset_id set means those exact bytes were already stored, and nothing was duplicated); " +
				"requires_human = authentication, a paywall or a challenge stands in the way and only the human can clear it; " +
				"unsupported = no legitimate file mechanism exists yet; " +
				"acquisition_failed = the transfer failed (the URL, status and reason are in failure); " +
				"validation_failed = bytes were received but rejected at a named stage (magic_signature means it was not media at all, whatever the URL or Content-Type claimed). " +
				"A FAILED ACQUISITION IS NOT A FAILED RESEARCH RUN: the candidate pool, coverage and task all survive it. If the top candidate cannot be acquired, simply say so and try the next one — never end the task early because one source was blocked, and never retry an acquisition that returned requires_human." +
				"FULFILLMENT: when the user's request asks for N assets, first call browser_research_fulfill with that N. Every acquire report then carries a fulfillment block — read it, never compute it yourself: state fulfilled means present the assets; in_progress with next acquire_next means try the next candidate; in_progress with next discover_more means the pool cannot satisfy the request yet, so continue with browser_research_expand/browser_research_discover; exhausted means the bounded budget is genuinely spent, so report the honest partial ('2 of 3 clips were acquired') instead of inflating domain coverage into success. Never declare fulfillment yourself and never stop early while fulfillment says work remains.",
			inputSchema: zodSchema(
				z.object({
					taskId: z
						.string()
						.min(1)
						.describe("The task_id from browser_research_start."),
					sourceUrl: z
						.string()
						.min(1)
						.describe(
							"The candidate's provenance_url, exactly as browser_research_expand returned it.",
						),
					directMediaUrl: z
						.string()
						.min(1)
						.optional()
						.describe(
							"The media file's own https URL, only if the page exposed one. Omit rather than guessing.",
						),
					mediaKind: z
						.enum(["video", "image"])
						.describe("What the file is expected to be. Validation proves it."),
					requiresHuman: z
						.boolean()
						.optional()
						.describe(
							"Set true when you already know a wall, login or paywall stands in the way. Native adds its own evidence; this flag can only make the pipeline stop, never proceed.",
						),
				}),
			),
			execute: async ({
				taskId,
				sourceUrl,
				directMediaUrl,
				mediaKind,
				requiresHuman,
			}) => {
				try {
					return result({
						acquisition: await browserService.researchAcquire({
							taskId,
							sourceUrl,
							directMediaUrl,
							mediaKind,
							requiresHuman,
						}),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_research_fulfill: tool({
			description:
				"Declare how many imported assets fulfill a research task that asks for files (e.g. 'find me 3 clips'). Yield — not domain coverage — becomes the terminal objective: every browser_research_acquire report then carries a fulfillment block telling you whether to acquire the next candidate, discover more, present, or report an honest partial. Declaring a goal changes nothing about research itself; it only starts counting. Takes the SAME task_id as the research run.",
			inputSchema: zodSchema(
				z.object({
					taskId: z
						.string()
						.min(1)
						.describe("The task_id from browser_research_start."),
					requestedAssets: z
						.number()
						.int()
						.min(1)
						.describe("How many validated assets fulfill the request."),
				}),
			),
			execute: async ({ taskId, requestedAssets }) => {
				try {
					return result({
						fulfillment: await browserService.researchFulfill(
							taskId,
							requestedAssets,
						),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_close: tool({
			description:
				"Close the Agent X browser session without closing the editor.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					await browserService.close();
					return result({ closed: true });
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_research_start: tool({
			description:
				"Start a browser-first research run: ONE call opens (or reuses) a persistent research tab, loads the search-engine HOME page, visibly clicks the search box, types the query, submits, waits for results, and returns the tab + first result cards + measured ledger. " +
				"Call this FIRST for any web/media research task instead of hand-driving open/navigate/perceive/type — the recipe is deterministic and the tab stays open as a visible artifact. " +
				"The response carries taskId TOP-LEVEL (alongside state, tabId, url, title, results, coverage_line): read it from there and thread it into every later stage — expand, discover, status, takeover, resume, acquire, fulfill. If taskId is missing or empty the session handle was lost: treat it as RESEARCH_SESSION_HANDLE_UNAVAILABLE, report the failure, and STOP — never invent a task id and never continue the run by hand. " +
				"States: ready (continue from tabId with browser_research_expand), auth_required (STOP, browser_research_takeover, never retry this call), no_search_box (RESEARCH_START_INCOMPLETE and retryable: the engine home had no typable box yet — call browser_research_start again with the same query; never perceive/act on the live tab yourself), no_results (a measured outcome, not a failure to fix: the submit produced no results page — call browser_research_status on the SAME taskId and continue through expand/discover; never hand-drive a second search). " +
				"Result links are leads, not sources: admit them to your count only after opening and reading them.",
			inputSchema: zodSchema(
				z.object({
					query: z
						.string()
						.min(1)
						.max(300)
						.describe("The research query to visibly type into the engine."),
					count: z
						.number()
						.int()
						.min(1)
						.max(10)
						.optional()
						.describe("How many first-page cards to return. Defaults to 6."),
				}),
			),
			execute: async ({ query, count }) => {
				try {
					const report = (await browserService.researchStart(
						query,
						count,
					)) as Record<string, unknown>;
					// The handle is hoisted top-level so it cannot be lost inside
					// the report payload: a run without a task id cannot continue
					// through the coordinator, and must fail loudly instead of
					// degenerating into manual browser driving.
					const taskId =
						(typeof report?.task_id === "string" && report.task_id) ||
						(typeof report?.taskId === "string" && report.taskId) ||
						"";
					if (!taskId) {
						return failure(
							"RESEARCH_SESSION_HANDLE_UNAVAILABLE: research_start returned no task handle, so the run cannot continue through the coordinator. Report this and stop — do not hand-drive the browser.",
						);
					}
					return result({
						taskId,
						state: report.state,
						tabId: report.tab_id,
						url: report.url,
						title: report.title,
						results: report.results,
						coverage_line: report.coverage_line,
						report,
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_navigate: tool({
			description:
				"Navigate the visible browser to a public HTTPS URL. Local and private-network top-level navigations are blocked.",
			inputSchema: zodSchema(z.object({ url: z.string().url() })),
			execute: async ({ url }) => {
				try {
					return result(await browserService.navigate(url));
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_back: tool({
			description: "Go back in the visible browser.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result(await browserService.back());
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_forward: tool({
			description: "Go forward in the visible browser.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result(await browserService.forward());
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_reload: tool({
			description: "Reload the current visible browser page.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result(await browserService.reload());
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_observe: tool({
			description:
				"Observe compact structured state for the current visible page. Never returns a full DOM or credentials.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result(await browserService.observe());
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_perceive: tool({
			description:
				"Read the page as a structured model. This is the only source of refs - every other browser action takes one. " +
				"Levels: 0 = page identity and owner (no CDP calls), 1 = links and page meta (1 call), " +
				"2 = elements, refs, bounds and actions (3 calls, the workhorse), 3 = adds classification, entities and relations (no extra calls). " +
				"There is no level 4: deciding what the page MEANS is your job, not the browser layer's. " +
				"Pass an `intent` (search, media_research, auth, navigation) to get the controls that matter for it " +
				"instead of a flat list of everything on the page.",
			inputSchema: zodSchema(
				z.object({
					level: z
						.number()
						.int()
						.min(0)
						.max(3)
						.optional()
						.describe(
							"0-3. Defaults to 2. Escalate only when a lower level did not tell you enough.",
						),
					intent: z
						.enum(["generic", "search", "media_research", "auth", "navigation"])
						.optional()
						.describe(
							"What you are doing. Drives which controls are surfaced first.",
						),
					tabId: z
						.string()
						.min(1)
						.optional()
						.describe("Defaults to the active tab."),
				}),
			),
			execute: async ({ level, intent, tabId }) => {
				try {
					// Zod validates the 0-3 range; the cast narrows the `number` it
					// produces to the union, which is the same fact stated twice
					// rather than a claim the type system has to take on trust.
					const model = await browserService.perceive({
						level: level as 0 | 1 | 2 | 3 | undefined,
						intent,
						tabId,
					});
					return result({
						model,
						// The stateId is echoed at the top level because EVERY ref-taking
						// tool needs it and burying it inside the model is how callers
						// end up omitting it.
						pageStateId: model.page.stateId,
						refCount: model.interactive.length,
						coverage: model.budget.truncated
							? `truncated: ${model.budget.droppedElements} element(s) and ${model.budget.droppedEntities} entit(ies) were not shown`
							: "complete",
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_click: tool({
			description: `Click an element by ref. ${REF_LIFECYCLE} For a sensitive target, obtain a one-time token with browser_authorize_action first.`,
			inputSchema: zodSchema(refSchema),
			execute: async ({ ref, pageStateId, authorizationToken }) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.clickRef(ref, pageStateId, authorizationToken),
							{
								retry: () =>
									browserService.clickRef(ref, pageStateId, authorizationToken),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_type: tool({
			description: `Type into a text field by ref. ${REF_LIFECYCLE} Credential fields (password, one-time code, card, CVC) are REFUSED by the runtime - ask the user to fill those in rather than trying to type them.`,
			inputSchema: zodSchema(refSchema.extend({ text: z.string().max(10000) })),
			execute: async ({ ref, text, pageStateId, authorizationToken }) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.act("type", {
									ref,
									text,
									pageStateId,
									authorizationToken,
								}),
							{
								retry: () =>
									browserService.act("type", {
										ref,
										text,
										pageStateId,
										authorizationToken,
									}),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_double_click: tool({
			description: `Double-click an element by ref. ${REF_LIFECYCLE}`,
			inputSchema: zodSchema(refSchema),
			execute: async ({ ref, pageStateId, authorizationToken }) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.doubleClick(
									ref,
									pageStateId,
									authorizationToken,
								),
							{
								retry: () =>
									browserService.doubleClick(
										ref,
										pageStateId,
										authorizationToken,
									),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_hover: tool({
			description: `Move the pointer over an element without clicking it. ${REF_LIFECYCLE} Use this to open a menu or reveal a tooltip before clicking something inside it.`,
			inputSchema: zodSchema(refSchema),
			execute: async ({ ref, pageStateId }) => {
				try {
					return result(
						await withStaleRecovery(
							() => browserService.hover(ref, pageStateId),
							{ retry: () => browserService.hover(ref, pageStateId) },
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_select: tool({
			description: `Choose an option in a dropdown by ref. ${REF_LIFECYCLE} \`value\` is the option's value, which browser_perceive reports on the element.`,
			inputSchema: zodSchema(refSchema.extend({ value: z.string().min(1) })),
			execute: async ({ ref, pageStateId, value, authorizationToken }) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.selectOption(
									ref,
									pageStateId,
									value,
									authorizationToken,
								),
							{
								retry: () =>
									browserService.selectOption(
										ref,
										pageStateId,
										value,
										authorizationToken,
									),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_check: tool({
			description: `Tick or untick a checkbox or switch by ref. ${REF_LIFECYCLE} Omit \`checked\` to toggle. The runtime VERIFIES the control actually flipped and returns VERIFY_FAILED if it did not - something may be covering it.`,
			inputSchema: zodSchema(
				refSchema.extend({ checked: z.boolean().optional() }),
			),
			execute: async ({ ref, pageStateId, checked, authorizationToken }) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.setChecked(
									ref,
									pageStateId,
									checked,
									authorizationToken,
								),
							{
								retry: () =>
									browserService.setChecked(
										ref,
										pageStateId,
										checked,
										authorizationToken,
									),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_radio: tool({
			description: `Select a radio button by ref. ${REF_LIFECYCLE} The runtime asserts that EXACTLY ONE radio in the group ends up selected.`,
			inputSchema: zodSchema(refSchema),
			execute: async ({ ref, pageStateId, authorizationToken }) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.setRadio(ref, pageStateId, authorizationToken),
							{
								retry: () =>
									browserService.setRadio(ref, pageStateId, authorizationToken),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_set_slider: tool({
			description: `Move a slider to a value by ref. ${REF_LIFECYCLE} The value is snapped to the slider's step, and the applied value is reported back.`,
			inputSchema: zodSchema(refSchema.extend({ value: z.number() })),
			execute: async ({ ref, pageStateId, value, authorizationToken }) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.setSlider(
									ref,
									pageStateId,
									value,
									authorizationToken,
								),
							{
								retry: () =>
									browserService.setSlider(
										ref,
										pageStateId,
										value,
										authorizationToken,
									),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_set_date: tool({
			description: `Set a date field by ref. ${REF_LIFECYCLE} Pass year, month and day as numbers. The runtime reads the field back and fails rather than reporting a date the field does not actually hold.`,
			inputSchema: zodSchema(
				refSchema.extend({
					year: z.number().int(),
					month: z.number().int().min(1).max(12),
					day: z.number().int().min(1).max(31),
				}),
			),
			execute: async ({
				ref,
				pageStateId,
				year,
				month,
				day,
				authorizationToken,
			}) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.setDate(
									ref,
									pageStateId,
									{ year, month, day },
									authorizationToken,
								),
							{
								retry: () =>
									browserService.setDate(
										ref,
										pageStateId,
										{ year, month, day },
										authorizationToken,
									),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_drag: tool({
			description:
				"Drag one element onto another. Both refs must come from the same browser_perceive call. " +
				"The pointer genuinely travels between them, because drop targets track movement - " +
				"a jump is received as a click, not a drag.",
			inputSchema: zodSchema(
				z.object({
					sourceRef: z.string().min(1).describe("The element to drag."),
					targetRef: z.string().min(1).describe("Where to drop it."),
					pageStateId: z
						.string()
						.min(1)
						.describe("From the same browser_perceive call."),
					steps: z.number().int().min(2).max(200).optional(),
					authorizationToken: z.string().min(32).optional(),
				}),
			),
			execute: async ({
				sourceRef,
				targetRef,
				pageStateId,
				steps,
				authorizationToken,
			}) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.drag(
									sourceRef,
									targetRef,
									pageStateId,
									steps,
									authorizationToken,
								),
							{
								retry: () =>
									browserService.drag(
										sourceRef,
										targetRef,
										pageStateId,
										steps,
										authorizationToken,
									),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_upload: tool({
			description: `Attach a local file to a file input by ref. ${REF_LIFECYCLE} The path is checked against the outbound upload allowlist in Rust before anything is sent - an extension that is safe to download is NOT automatically safe to hand to a remote site. This needs user approval.`,
			inputSchema: zodSchema(refSchema.extend({ path: z.string().min(1) })),
			execute: async ({ ref, pageStateId, path, authorizationToken }) => {
				try {
					return result(
						await withStaleRecovery(
							() =>
								browserService.upload(
									ref,
									pageStateId,
									path,
									authorizationToken,
								),
							{
								retry: () =>
									browserService.upload(
										ref,
										pageStateId,
										path,
										authorizationToken,
									),
							},
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_keyboard: tool({
			description:
				"Press a key combination. The allowlist is CLOSED - nothing outside it is dispatchable. " +
				"Single keys: Enter, Tab, Escape, ArrowUp, ArrowDown, ArrowLeft, ArrowRight, PageUp, " +
				"PageDown, Home, End, Space, F1-F12. " +
				"Chords: Ctrl+A, Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+Z, Ctrl+Y, Ctrl+S, Shift+Tab, Ctrl+Enter, " +
				"Alt+ArrowLeft, Alt+ArrowRight. " +
				"DELIBERATELY REFUSED as browser-chrome shortcuts, because they would let the agent " +
				"escape the page or open an untracked tab: Ctrl+W, Ctrl+T, Ctrl+N, Ctrl+Shift+N, " +
				"Ctrl+Shift+T, Ctrl+L, F5. Use browser_new_tab / browser_switch_tab / browser_close_tab " +
				"or browser_navigate instead.",
			inputSchema: zodSchema(
				z.object({
					spec: z
						.string()
						.min(1)
						.describe('A single key ("Enter") or one chord ("Ctrl+V").'),
					authorizationToken: z.string().min(32).optional(),
				}),
			),
			execute: async ({ spec, authorizationToken }) => {
				try {
					return result(
						await browserService.keyboard(spec, authorizationToken),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_press: tool({
			description:
				"Press one allowlisted browser key in the current visible session.",
			inputSchema: zodSchema(
				z.object({
					key: z.enum([
						"Enter",
						"Tab",
						"Escape",
						"ArrowUp",
						"ArrowDown",
						"ArrowLeft",
						"ArrowRight",
						"PageUp",
						"PageDown",
						"Home",
						"End",
					]),
				}),
			),
			execute: async ({ key }) => {
				try {
					return result(await browserService.press(key));
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_scroll: tool({
			description: "Scroll the current visible page by a bounded delta.",
			inputSchema: zodSchema(
				z.object({
					deltaX: z.number().min(-2000).max(2000).default(0),
					deltaY: z.number().min(-2000).max(2000).default(0),
				}),
			),
			execute: async ({ deltaX, deltaY }) => {
				try {
					return result(await browserService.scroll(deltaX, deltaY));
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_wait: tool({
			description:
				"Wait briefly for a page transition without using an unbounded sleep.",
			inputSchema: zodSchema(
				z.object({ ms: z.number().int().min(50).max(10000).default(500) }),
			),
			execute: async ({ ms }) => {
				await new Promise((resolve) => setTimeout(resolve, ms));
				return { ok: true, waitedMs: ms };
			},
		}),
		browser_take_control: tool({
			description:
				"AUTH HARD-PAUSE: pause agent input so the user can complete Cloudflare/CAPTCHA/login visibly. KEEP the same tab, session, URL and browser state â€” do NOT navigate, refresh, retry, or open another tab while the user authenticates. After they finish, call browser_resume + browser_perceive and require evidence the challenge cleared.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result(await browserService.takeControl());
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_resume: tool({
			description:
				"Resume agent control after the user has interacted, forcing a fresh observation. Verify the auth/challenge state actually changed; if still blocked, mark that source unavailable and research other sites instead of retrying. Not for research walls: a tab holding an unrecovered research wall refuses this call, because ownership of a challenge returns through browser_research_resume after the human confirms, never through here.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result(await browserService.resume());
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_pause: tool({
			description:
				"Pause the browser action loop while preserving the visible session.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result(await browserService.pause());
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_stop: tool({
			description:
				"Stop the current browser work without closing the visible browser. Sets the native out-of-band cancel (research/scan/perception loops unwind at their next checkpoint) and cooperatively pauses the session; tabs, session and task survive.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					const stopped = await browserService.stop();
					return result({ stopped });
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_runtime_version: tool({
			description:
				"Report the installed WebView2 Runtime version without creating anything. Call this FIRST when browser_open fails: a version means the runtime is present (suspect the profile dir or a zombie browser process); no version means repair/reinstall the runtime. Report the exact error string, never paraphrase it.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result({
						version: await browserService.runtimeVersion(),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_new_tab: tool({
			description:
				"Open a persistent research tab in the same visible browser session (search tab + candidate tabs stay alive). NEVER use create->extract->close per source; keep tabs open so the user sees the research.",
			inputSchema: zodSchema(z.object({ url: z.string().url().optional() })),
			execute: async ({ url }) => {
				try {
					return result(await browserService.createTab(url));
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_switch_tab: tool({
			description: "Switch to a visible browser tab.",
			inputSchema: zodSchema(z.object({ tabId: z.string().min(1) })),
			execute: async ({ tabId }) => {
				try {
					return result(await browserService.switchTab(tabId));
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_close_tab: tool({
			description:
				"Close a visible browser tab. Do NOT close the search tab or candidate tabs during research â€” they stay alive until the user picks a candidate or the task ends.",
			inputSchema: zodSchema(z.object({ tabId: z.string().min(1) })),
			execute: async ({ tabId }) => {
				try {
					return result(await browserService.closeTab(tabId));
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_authorize_action: tool({
			description:
				"Request a one-time native authorization capability for a sensitive browser action. This does not execute the action.",
			needsApproval: requiresApproval("browser_authorize_action"),
			inputSchema: zodSchema(
				z.object({
					actionType: z.enum([
						"click",
						"submit",
						"download",
						"publish",
						"purchase",
					]),
					targetId: z.string().min(1),
				}),
			),
			execute: async ({ actionType, targetId }) => {
				try {
					return result({
						token: await browserService.authorize(actionType, targetId),
						actionType,
						targetId,
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_download: tool({
			description:
				"Request a real browser download from an explicit HTTPS URL. Approval is required; the runtime returns an opaque download id, never an arbitrary filesystem path. RESEARCH RULE: only call AFTER the user picks a candidate AND says download/import â€” never speculatively during SEARCH->FIND->SHOW.",
			needsApproval: requiresApproval("browser_download"),
			inputSchema: zodSchema(
				z.object({
					url: z.string().url(),
					filename: z.string().min(1).max(240),
					authorizationToken: z.string().min(32).optional(),
				}),
			),
			execute: async ({ url, filename, authorizationToken }) => {
				try {
					const token =
						authorizationToken ??
						(await browserService.authorize("download", url));
					return result(await browserService.download(url, filename, token));
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_import: tool({
			description:
				"Import an approved browser download into the Octavius media library. Approval is required. Only call AFTER the user picks a candidate AND says download/import.",
			needsApproval: requiresApproval("browser_import"),
			inputSchema: zodSchema(
				z.object({
					downloadId: z.string().min(1),
					expectedRevision: z.number().int().optional(),
				}),
			),
			execute: async ({ downloadId, expectedRevision }) => {
				try {
					return result({
						imported: await browserService.importDownload(
							downloadId,
							expectedRevision,
						),
					});
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_add_to_timeline: tool({
			description:
				'Import an approved browser download and place it on the timeline through the native one-transaction drop path. Approval is required. PLACEMENT: pass STRUCTURED intent, not English â€” targetTrackId (e.g. "V2"), placement: "playhead" | "end" | "time", and dropTimeMs (required only when placement is "time"). This tool never guesses a track or a position: if either is missing it returns needsInput and asks.',
			needsApproval: requiresApproval("browser_add_to_timeline"),
			inputSchema: zodSchema(
				z.object({
					downloadId: z.string().min(1),
					targetTrackId: z.string().optional(),
					// Structured placement (locked plan 05.3). Optional on the wire
					// for compatibility; enforced in execute().
					placement: z.enum(["playhead", "end", "time"]).optional(),
					dropTimeMs: z.number().min(0).optional(),
					expectedRevision: z.number().int().optional(),
				}),
			),
			execute: async ({
				downloadId,
				targetTrackId,
				placement,
				dropTimeMs,
				expectedRevision,
			}) => {
				try {
					// Resolve the real editor state at execute time so an
					// end/playhead placement reflects the CURRENT timeline.
					const state = engineStore.getState();
					const tracks = Object.values(state.tracks ?? {}).map((t) => ({
						id: t.id,
						kind: t.type,
					}));
					const playheadMs = state.ui?.playheadTime ?? 0;
					const ends: Record<string, number> = {};
					for (const clip of Object.values(state.clips ?? {})) {
						if (clip.type !== "video" && clip.type !== "audio") continue;
						const cur = ends[clip.trackId];
						const stop = clip.display?.to ?? 0;
						if (cur === undefined || stop > cur) ends[clip.trackId] = stop;
					}
					const resolved = resolvePlacementInput(
						{ targetTrackId, placement, dropTimeMs },
						tracks,
						playheadMs,
						ends,
					);
					if ("needsQuestion" in resolved) {
						// Nothing was imported and nothing was placed.
						return needsInputResult({
							tool: "browser_add_to_timeline",
							kind: resolved.kind,
							resolved: { downloadId },
							missing: resolved.missing,
							question: resolved.question,
							...(resolved.candidates
								? { candidates: resolved.candidates }
								: {}),
						});
					}
					// The native command returns the authoritative outcome AND the
					// post-mutation project, so verification reads real state.
					const placed = (await browserService.addToTimeline(
						downloadId,
						resolved.targetTrackId,
						resolved.dropTimeMs,
						expectedRevision,
					)) as {
						success?: boolean;
						error?: string | null;
						clip_id?: string | null;
						track_id?: string | null;
						project?: { clips?: Record<string, Clip> };
					} | null;
					if (placed?.success === false) {
						return {
							ok: false,
							error:
								placed.error ??
								"The native timeline drop did not succeed; nothing was placed.",
						};
					}
					// INVARIANT I: re-read the landed clip from the returned project
					// instead of trusting the success flag.
					const landed = placed?.clip_id
						? (placed.project?.clips?.[placed.clip_id] ?? null)
						: null;
					const landedTrack = landed?.trackId ?? placed?.track_id ?? null;
					const landedFrom = landed?.display?.from ?? null;
					return {
						ok: true,
						verified:
							landedTrack === resolved.targetTrackId &&
							typeof landedFrom === "number" &&
							Math.abs(landedFrom - resolved.dropTimeMs) <= 1,
						changed: Boolean(landed),
						clipId: placed?.clip_id ?? null,
						trackId: landedTrack,
						from: landedFrom,
						placement: placement ?? null,
					};
				} catch (error) {
					return failure(error);
				}
			},
		}),
	};
}
