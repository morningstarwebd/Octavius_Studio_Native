/**
 * In-editor model setup. The model is NOT bundled in the installer: the user
 * picks a tier that matches their machine and downloads it here, once, with
 * live progress and cancel. No browser, no external installer, no Python.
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

interface Props {
	open: boolean;
	onClose: () => void;
	onReady: (profile: CaptionProfileId) => void;
}

function mb(bytes: number): string {
	return `${(bytes / (1024 * 1024)).toFixed(0)} MB`;
}

export default function ModelSetupDialog({ open, onClose, onReady }: Props) {
	const [probe, setProbe] = useState<CaptionProbe | null>(null);
	const [selected, setSelected] = useState<CaptionProfileId>("lite");
	const [event, setEvent] = useState<CaptionModelEvent | null>(null);
	const [busy, setBusy] = useState(false);
	const [error, setError] = useState("");
	const [importPath, setImportPath] = useState("");

	const refresh = useCallback(async () => {
		const next = await probeCaptions();
		setProbe(next);
		if (next) {
			const recommended = next.capabilities.recommendedProfile;
			const ready = next.profiles.find((p) => p.id === recommended && isProfileInstalled(p));
			setSelected(ready ? recommended : next.capabilities.recommendedProfile);
		}
	}, []);

	useEffect(() => {
		if (!open) return;
		void refresh();
		const unlisten = listenCaptionModelEvents(setEvent);
		return () => { unlisten?.(); };
	}, [open, refresh]);

	if (!open) return null;

	const profiles = probe?.profiles ?? [];
	const active = profiles.find((p) => p.id === selected);
	const installed = isProfileInstalled(active);
	const percent = event?.state === "Downloading"
		? event.percent
		: event?.state === "Installed" ? 100 : 0;

	const doDownload = async () => {
		setBusy(true);
		setError("");
		try {
			const models = await downloadCaptionModels(selected);
			await refresh();
			if (models && models.every((m) => m.state === "Installed")) {
				onReady(selected);
				onClose();
			}
		} catch (e) {
			setError(e instanceof Error ? e.message : String(e));
		} finally {
			setBusy(false);
		}
	};

	const doImport = async () => {
		if (!importPath.trim()) {
			setError("Enter the full path to a verified GGUF model file.");
			return;
		}
		setBusy(true);
		setError("");
		try {
			await importCaptionModel(selected, "transcription", importPath.trim());
			await refresh();
			onReady(selected);
			onClose();
		} catch (e) {
			setError(e instanceof Error ? e.message : String(e));
		} finally {
			setBusy(false);
		}
	};

	return createPortal(
		<div className="fixed inset-0 z-[10060] flex items-center justify-center"
			style={{ background: "rgba(0,0,0,0.62)", backdropFilter: "blur(10px)" }}>
			<div className="relative flex flex-col overflow-hidden text-white"
				style={{ width: "min(640px, calc(100vw - 48px))", borderRadius: 16, background: "#101014", border: "1px solid rgba(255,255,255,0.10)" }}>
				<div className="px-6 pt-5 pb-4" style={{ borderBottom: "1px solid rgba(255,255,255,0.07)" }}>
					<div className="text-[17px] font-semibold">Caption model setup</div>
					<div className="mt-1 text-[12px] text-[#92929B]">
						Models are downloaded once into the app and stay fully offline afterwards.
						Nothing is bundled in the installer.
					</div>
				</div>

				<div className="flex-1 px-6 py-5 flex flex-col gap-4">
					{probe ? (
						<div className="rounded-lg px-4 py-3 text-[12px] text-[#B9B9C2]"
							style={{ background: "rgba(255,255,255,0.04)", border: "1px solid rgba(255,255,255,0.06)" }}>
							Your machine: <span className="text-white">{probe.capabilities.totalRamGb} GB RAM</span>
							{" · "}<span className="text-white">{probe.capabilities.availableDiskGb} GB free</span>.
							{" "}Recommended: <span className="font-medium text-[#C6A0FF]">
								{probe.capabilities.recommendedProfile === "quality" ? "Quality" : "Lite"}
							</span>. You can choose either — we never downgrade silently.
						</div>
					) : (
						<div className="text-[12px] text-[#92929B]">Reading your machine capabilities…</div>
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
										{ready ? "Installed" : mb(p.approxDownloadBytes)}
									</span>
								</div>
								<div className="mt-1 text-[11px] text-[#92929B]">
									Needs {p.minRamGb} GB RAM · {p.models.map((m) => m.filename).join(", ")}
								</div>
							</button>
						);
					})}

					{probe && probe.capabilities.totalRamGb > 0 &&
						probe.capabilities.totalRamGb < (active?.minRamGb ?? 0) && (
							<div className="text-[11px]" style={{ color: "#F0B46B" }}>
								This tier asks for {active?.minRamGb} GB RAM; your machine has
								{" "}{probe.capabilities.totalRamGb} GB. Generation may fail — Lite is the safer choice.
							</div>
						)}

					{(busy || event?.state === "Downloading") && (
						<div className="w-full h-1.5 rounded-full overflow-hidden bg-white/10">
							<div className="h-full transition-[width] rounded-full"
								style={{ width: `${Math.max(2, percent)}%`, background: "#9B5CFF" }} />
						</div>
					)}
					{event?.message && <div className="text-[11px] text-[#92929B]">{event.message}</div>}
					{error && <div className="text-[11px]" style={{ color: "#FF7B7B" }}>{error}</div>}

					<div className="flex items-center gap-2">
						<input value={importPath} onChange={(e) => setImportPath(e.target.value)}
							placeholder="Or import a local GGUF (full path)"
							className="flex-1 rounded-md px-3 py-2 text-[12px] outline-none"
							style={{ background: "rgba(255,255,255,0.04)", border: "1px solid rgba(255,255,255,0.08)" }} />
						<button disabled={busy || !importPath.trim()} onClick={() => void doImport()}
							className="rounded-md px-3 py-2 text-[12px] disabled:opacity-40"
							style={{ background: "rgba(255,255,255,0.08)" }}>Import</button>
					</div>
				</div>

				<div className="flex items-center justify-end gap-2 px-6 py-4"
					style={{ borderTop: "1px solid rgba(255,255,255,0.07)" }}>
					{busy && event?.state === "Downloading" && (
						<button onClick={() => void cancelCaptionDownload()}
							className="rounded-md px-3 py-2 text-[12px] text-[#B9B9C2]">Cancel</button>
					)}
					<button onClick={onClose} className="rounded-md px-3 py-2 text-[12px] text-[#B9B9C2]">
						{installed ? "Done" : "Not now"}
					</button>
					<button disabled={busy || installed || !active} onClick={() => void doDownload()}
						className="rounded-md px-4 py-2 text-[12px] font-medium disabled:opacity-40"
						style={{ background: "#9B5CFF", color: "white" }}>
						{installed ? "Ready" : `Download ${active?.displayName ?? ""}`}
					</button>
				</div>
			</div>
		</div>,
		document.body,
	);
}
