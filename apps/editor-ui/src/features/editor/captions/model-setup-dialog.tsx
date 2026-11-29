/**
 * In-editor caption setup. One short, calm step: pick the suggested option,
 * watch a simple progress bar, and continue. Model internals never reach the
 * screen — filenames, hashes, error codes and engine states stay native.
 */
"use client";

import { useCallback, useEffect, useState } from "react";
import { createPortal } from "react-dom";

import {
	cancelCaptionDownload,
	downloadCaptionModels,
	importCaptionModel,
	isProfileInstalled,
	listenCaptionModelEvents,
	probeCaptions,
	type CaptionModelEvent,
	type CaptionProfileId,
	type CaptionProbe,
} from "@/features/editor/bridge/native-captions-client";
import { CAPTION_COPY, friendlyCaptionError, friendlyModelUpdate } from "./caption-copy";

interface Props {
	open: boolean;
	onClose: () => void;
	onReady: (profile: CaptionProfileId) => void;
}

type Phase = "idle" | "finalizing";

export default function ModelSetupDialog({ open, onClose, onReady }: Props) {
	const [probe, setProbe] = useState<CaptionProbe | null>(null);
	const [selected, setSelected] = useState<CaptionProfileId>("lite");
	const [event, setEvent] = useState<CaptionModelEvent | null>(null);
	const [busy, setBusy] = useState(false);
	const [error, setError] = useState("");
	const [importPath, setImportPath] = useState("");
	const [phase, setPhase] = useState<Phase>("idle");
	const [offline, setOffline] = useState(false);

	const refresh = useCallback(async () => {
		try {
			const next = await probeCaptions();
			setProbe(next);
			setOffline(next === null);
			if (next) {
				const recommended = next.capabilities.recommendedProfile;
				const ready = next.profiles.find((p) => p.id === recommended && isProfileInstalled(p));
				setSelected(ready ? recommended : next.capabilities.recommendedProfile);
			}
		} catch (e) {
			setError(friendlyCaptionError(e));
		}
	}, []);

	useEffect(() => {
		if (!open) return;
		setEvent(null);
		setError("");
		setPhase("idle");
		setOffline(false);
		void refresh();
		const unlisten = listenCaptionModelEvents(setEvent);
		return () => { unlisten?.(); };
	}, [open, refresh]);

	if (!open) return null;

	const profiles = probe?.profiles ?? [];
	const active = profiles.find((p) => p.id === selected);
	const installed = isProfileInstalled(active);
	const downloading = event?.state === "Downloading";
	const percent = downloading ? Math.max(0, Math.min(100, event.percent)) : 0;
	const statusLine = phase === "finalizing" ? CAPTION_COPY.verifying : friendlyModelUpdate(event);

	async function finish(profile: CaptionProfileId) {
		setPhase("finalizing");
		// Give the completion state a beat so the user sees a finished step
		// instead of the dialog vanishing the instant bytes stop arriving.
		await new Promise<void>((resolve) => setTimeout(resolve, 420));
		// The parent owns closing: if the resumed run needs setup again, its
		// "open" wins over the parent's synchronous "close".
		onReady(profile);
	}

	const doDownload = async () => {
		setBusy(true);
		setError("");
		setPhase("idle");
		try {
			const models = await downloadCaptionModels(selected);
			if (!models) {
				setError(CAPTION_COPY.offline);
				return;
			}
			await refresh();
			if (!models.length || !models.every((m) => m.state === "Installed")) {
				setError(CAPTION_COPY.failure);
				return;
			}
			await finish(selected);
		} catch (e) {
			setError(friendlyCaptionError(e));
		} finally {
			setBusy(false);
		}
	};

	const doImport = async () => {
		if (!importPath.trim()) {
			setError(CAPTION_COPY.importMissing);
			return;
		}
		setBusy(true);
		setError("");
		setPhase("idle");
		try {
			const models = await importCaptionModel(selected, "transcription", importPath.trim());
			if (!models) {
				setError(CAPTION_COPY.offline);
				return;
			}
			await refresh();
			if (!models.length || !models.every((m) => m.state === "Installed")) {
				setError(CAPTION_COPY.failure);
				return;
			}
			await finish(selected);
		} catch (e) {
			setError(friendlyCaptionError(e));
		} finally {
			setBusy(false);
		}
	};

	return createPortal(
		<div className="fixed inset-0 z-[10060] flex items-center justify-center"
			style={{ background: "rgba(0,0,0,0.62)", backdropFilter: "blur(10px)" }}>
			<div className="relative flex flex-col overflow-hidden text-white"
				style={{ width: "min(560px, calc(100vw - 48px))", borderRadius: 16, background: "#101014", border: "1px solid rgba(255,255,255,0.10)" }}>
				<div className="px-6 pt-5 pb-4" style={{ borderBottom: "1px solid rgba(255,255,255,0.07)" }}>
					<div className="text-[17px] font-semibold">{CAPTION_COPY.setupTitle}</div>
					<div className="mt-1 text-[12px] text-[#92929B]">{CAPTION_COPY.setupIntro}</div>
				</div>

				<div className="flex-1 px-6 py-5 flex flex-col gap-4">
					{offline ? (
						<div className="rounded-lg px-4 py-3 text-[12px]" style={{ color: "#F0B46B" }}>
							{CAPTION_COPY.offline}
						</div>
					) : probe ? (
						<div className="rounded-lg px-4 py-3 text-[12px] text-[#B9B9C2]"
							style={{ background: "rgba(255,255,255,0.04)", border: "1px solid rgba(255,255,255,0.06)" }}>
							{CAPTION_COPY.recommended}: <span className="font-medium text-[#C6A0FF]">
								{probe.capabilities.recommendedProfile === "quality" ? "Quality" : "Lite"}
							</span>
						</div>
					) : (
						<div className="text-[12px] text-[#92929B]">{CAPTION_COPY.readingCapabilities}</div>
					)}

					{profiles.map((p) => {
						const activeCard = p.id === selected;
						const ready = isProfileInstalled(p);
						return (
							<button key={p.id} onClick={() => { setSelected(p.id); setEvent(null); }}
								className="text-left rounded-xl px-4 py-3 transition-colors"
								style={{
									background: activeCard ? "rgba(155,92,255,0.12)" : "rgba(255,255,255,0.03)",
									border: `1px solid ${activeCard ? "rgba(155,92,255,0.55)" : "rgba(255,255,255,0.07)"}`,
								}}>
								<div className="flex items-center justify-between">
									<span className="text-[14px] font-semibold">{p.displayName}</span>
									<span className="text-[11px]" style={{ color: ready ? "#8BE28B" : "#92929B" }}>
										{ready ? CAPTION_COPY.ready : CAPTION_COPY.download}
									</span>
								</div>
								{p.id === probe?.capabilities.recommendedProfile && (
									<div className="mt-1 text-[11px] text-[#92929B]">{CAPTION_COPY.recommended}</div>
								)}
							</button>
						);
					})}

					{(busy || phase === "finalizing") && (
						<div className="w-full h-1.5 rounded-full overflow-hidden bg-white/10">
							<div className="h-full transition-[width] rounded-full"
								style={{ width: `${phase === "finalizing" ? 100 : Math.max(2, percent)}%`, background: "#9B5CFF" }} />
						</div>
					)}
					{statusLine && <div className="text-[11px] text-[#92929B]">{statusLine}</div>}
					{error && <div className="text-[11px]" style={{ color: "#FF7B7B" }}>{error}</div>}

					<div className="flex items-center gap-2">
						<input value={importPath} onChange={(e) => setImportPath(e.target.value)}
							placeholder={CAPTION_COPY.importHint}
							className="flex-1 rounded-md px-3 py-2 text-[12px] outline-none"
							style={{ background: "rgba(255,255,255,0.04)", border: "1px solid rgba(255,255,255,0.08)" }} />
						<button disabled={busy || offline || !importPath.trim()} onClick={() => void doImport()}
							className="rounded-md px-3 py-2 text-[12px] disabled:opacity-40"
							style={{ background: "rgba(255,255,255,0.08)" }}>{CAPTION_COPY.importAction}</button>
					</div>
				</div>

				<div className="flex items-center justify-end gap-2 px-6 py-4"
					style={{ borderTop: "1px solid rgba(255,255,255,0.07)" }}>
					{busy && downloading && (
						<button onClick={() => { void cancelCaptionDownload().catch((e) => setError(friendlyCaptionError(e))); }}
							className="rounded-md px-3 py-2 text-[12px] text-[#B9B9C2]">Cancel</button>
					)}
					<button disabled={busy} onClick={onClose} className="rounded-md px-3 py-2 text-[12px] text-[#B9B9C2]">
						{installed ? CAPTION_COPY.done : CAPTION_COPY.notNow}
					</button>
					<button disabled={busy || offline || installed || !active} onClick={() => void doDownload()}
						className="rounded-md px-4 py-2 text-[12px] font-medium disabled:opacity-40"
						style={{ background: "#9B5CFF", color: "white" }}>
						{installed ? CAPTION_COPY.ready : `${CAPTION_COPY.download} ${active?.displayName ?? ""}`}
					</button>
				</div>
			</div>
		</div>,
		document.body,
	);
}
