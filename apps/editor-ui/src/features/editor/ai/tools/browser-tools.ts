import { browserService } from "@/features/browser-agent";
import { type Clip, engineStore } from "@/features/editor/engine";
import { tool, zodSchema } from "ai";
import { z } from "zod";
import { requiresApproval } from "./approval-policy";
import { needsInputResult } from "./preconditions";
import { resolvePlacementInput } from "./placement";

function failure(error: unknown) {
	return {
		ok: false,
		error: error instanceof Error ? error.message : String(error),
	};
}

function result(value: unknown) {
	return { ok: true, ...(value as Record<string, unknown>) };
}

export function buildBrowserTools() {
	return {
		browser_open: tool({
			description:
				"Open the real Agent X browser session. The user sees the same Chromium window that the agent controls.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					return result({ status: await browserService.open() });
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
		browser_click: tool({
			description:
				"Click a current semantic browser element reference returned by browser_observe. Stale references are rejected by the runtime. For a sensitive target, obtain a one-time token with browser_authorize_action first.",
			inputSchema: zodSchema(
				z.object({
					elementId: z.string().min(1),
					pageStateId: z.string().min(1).optional(),
					authorizationToken: z.string().min(32).optional(),
				}),
			),
			execute: async ({ elementId, pageStateId, authorizationToken }) => {
				try {
					return result(
						await browserService.click(
							elementId,
							authorizationToken,
							pageStateId ? { pageStateId } : undefined,
						),
					);
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_type: tool({
			description:
				"Type into a current text field reference returned by browser_observe. Credential fields are blocked by the runtime.",
			inputSchema: zodSchema(
				z.object({
					elementId: z.string().min(1),
					text: z.string().max(10000),
					pageStateId: z.string().min(1).optional(),
					authorizationToken: z.string().min(32).optional(),
				}),
			),
			execute: async ({ elementId, text, pageStateId, authorizationToken }) => {
				try {
					return result(
						await browserService.type(
							elementId,
							text,
							authorizationToken,
							pageStateId ? { pageStateId } : undefined,
						),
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
				"Pause agent input so the user can interact with the visible browser.",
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
				"Resume agent control after the user has interacted, forcing a fresh observation.",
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
				"Stop the current browser action without closing the visible browser.",
			inputSchema: zodSchema(z.object({})),
			execute: async () => {
				try {
					await browserService.pause();
					return { ok: true, stopped: true };
				} catch (error) {
					return failure(error);
				}
			},
		}),
		browser_new_tab: tool({
			description: "Create a tab in the same visible browser session.",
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
			description: "Close a visible browser tab.",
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
				"Request a real browser download from an explicit HTTPS URL. Approval is required; the runtime returns an opaque download id, never an arbitrary filesystem path.",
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
				"Import an approved browser download into the Octavius media library. Approval is required.",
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
				"Import an approved browser download and place it on the timeline through the native one-transaction drop path. Approval is required. PLACEMENT: pass STRUCTURED intent, not English — targetTrackId (e.g. \"V2\"), placement: \"playhead\" | \"end\" | \"time\", and dropTimeMs (required only when placement is \"time\"). This tool never guesses a track or a position: if either is missing it returns needsInput and asks.",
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
							...(resolved.candidates ? { candidates: resolved.candidates } : {}),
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
