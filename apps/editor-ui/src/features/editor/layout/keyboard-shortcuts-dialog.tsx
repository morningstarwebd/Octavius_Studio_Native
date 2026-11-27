"use client";

/**
 * Registry-driven Keyboard Shortcuts dialog with in-place rebinding.
 *
 * Rows come from the live registry, so a shortcut exists here only if it is
 * actually wired to a handler. Only entries registered with a stable id offer
 * "Change"; every edit is persisted by `setShortcutBinding`.
 */

import React, { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { comboFromKeyEvent, formatCombo, normalizeCombo } from "../hooks/shortcut-bindings";
import { download } from "../../../utils/download";
import {
	getShortcutOverrides,
	getRegisteredShortcuts,
	setShortcutBinding,
	subscribeShortcuts,
	suspendShortcuts,
	type ShortcutDef,
} from "../hooks/use-shortcuts";

export interface KeyboardShortcutsDialogProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
}

export function KeyboardShortcutsDialog({
	open,
	onOpenChange,
}: KeyboardShortcutsDialogProps) {
	const [capturing, setCapturing] = useState<string | null>(null);
	const [error, setError] = useState<string | null>(null);
	const [, bump] = useState(0);

	useEffect(() => subscribeShortcuts(() => bump((v) => v + 1)), []);

	useEffect(() => {
		suspendShortcuts(capturing !== null);
		return () => suspendShortcuts(false);
	}, [capturing]);

	useEffect(() => {
		if (!open) {
			setCapturing(null);
			setError(null);
		}
	}, [open]);

	const capture = (shortcut: ShortcutDef, combo: string) => {
		const result = setShortcutBinding(shortcut.id, combo);
		if (result.ok) {
			setCapturing(null);
			setError(null);
			return;
		}
		setError(
			result.conflict
				? `Already used by “${result.conflict.description}”.`
				: "That combination cannot be used.",
		);
	};

	const fileRef = useRef<HTMLInputElement>(null);

	const exportPreset = () => {
		const payload = JSON.stringify({ version: 1, overrides: getShortcutOverrides() }, null, 2);
		const url = URL.createObjectURL(new Blob([payload], { type: "application/json" }));
		download(url, "octavius-shortcuts.json");
		requestAnimationFrame(() => URL.revokeObjectURL(url));
	};

	const importPreset = async (file: File | undefined) => {
		if (!file) return;
		try {
			const parsed = JSON.parse(await file.text());
			const values: Record<string, unknown> = parsed?.overrides ?? parsed;
			if (!values || typeof values !== "object" || Array.isArray(values)) throw new Error("Invalid preset");
			const token = /^(mod|ctrl|alt|shift|meta|[a-z0-9]|f\d{1,2}|arrow(up|down|left|right)|space|escape|enter|backspace|delete|tab|home|end)$/;
			let applied = 0;
			const problems: string[] = [];
			for (const shortcut of getRegisteredShortcuts()) {
				const raw = values[shortcut.id];
				if (raw === undefined) continue; // absent ids keep their current binding
				const combo = raw === null ? null : normalizeCombo(String(raw));
				if (combo && !combo.split("+").every((t) => token.test(t))) {
					problems.push(`${shortcut.id}: invalid combo "${combo}"`);
					continue;
				}
				const result = setShortcutBinding(shortcut.id, combo);
				if (result.ok) applied += 1;
				else problems.push(result.conflict ? `${shortcut.id}: already used by ${result.conflict.description}` : `${shortcut.id}: could not bind`);
			}
			setError([
				applied ? `Imported ${applied} shortcut binding${applied === 1 ? "" : "s"}.` : "No bindings were imported.",
				...problems,
			].join(" "));
		} catch (e) {
			setError(e instanceof Error ? e.message : "Could not read that preset.");
		}
	};

	if (!open || typeof document === "undefined") return null;

	const shortcuts = getRegisteredShortcuts();

	return createPortal(
		<div
			className="fixed inset-0 z-[10060] flex items-center justify-center bg-black/40"
			onClick={() => onOpenChange(false)}
		>
			<div
				className="bg-popover border border-border rounded-lg shadow-2xl w-[420px] max-h-[70vh] flex flex-col"
				onClick={(e) => e.stopPropagation()}
			>
				<div className="flex items-center justify-between px-4 pt-4 pb-2">
					<div className="text-xs font-medium">Keyboard Shortcuts</div>
					<div className="flex items-center gap-1">
						<button onClick={exportPreset} className="text-[10px] px-2 py-1 rounded border border-border hover:bg-white/10">Export…</button>
						<button onClick={() => fileRef.current?.click()} className="text-[10px] px-2 py-1 rounded border border-border hover:bg-white/10">Import…</button>
						<input ref={fileRef} type="file" accept=".json,application/json" className="hidden" onChange={(e) => { void importPreset(e.target.files?.[0]); e.target.value = ""; }} />
					</div>
				</div>
				<div className="flex-1 overflow-y-auto px-4 pb-2">
					{shortcuts.map((shortcut) => (
						<div
							key={shortcut.id}
							className="flex items-center justify-between gap-2 py-1.5 border-b border-border/40 last:border-0"
						>
							<span className="text-xs text-muted-foreground">
								{shortcut.description}
							</span>
							<div className="flex items-center gap-2">
								{capturing === shortcut.id ? (
									<input
										// biome-ignore lint/a11y/noAutofocus: the capture field exists only while rebinding
										autoFocus
										readOnly
										value=""
										placeholder="Press keys…"
										aria-label={`New shortcut for ${shortcut.description}`}
										onKeyDown={(e) => {
											e.preventDefault();
											e.stopPropagation();
											if (e.key === "Escape") {
												setCapturing(null);
												setError(null);
												return;
											}
											const combo = comboFromKeyEvent(e);
											if (combo) capture(shortcut, combo);
										}}
										className="w-32 h-6 px-1.5 rounded bg-background border border-primary text-[10px] font-mono"
									/>
								) : (
									<kbd className="px-1.5 py-0.5 rounded bg-background border border-border text-[10px] font-mono">
										{formatCombo(shortcut.keys)}
									</kbd>
								)}
								{shortcut.bindable && capturing !== shortcut.id ? (
									<button
										type="button"
										onClick={() => {
											setCapturing(shortcut.id);
											setError(null);
										}}
										className="text-[10px] text-muted-foreground hover:text-foreground"
									>
										Change
									</button>
								) : null}
								{shortcut.bindable &&
								capturing !== shortcut.id &&
								shortcut.keys !== shortcut.defaultKeys ? (
									<button
										type="button"
										onClick={() => setShortcutBinding(shortcut.id, null)}
										className="text-[10px] text-muted-foreground hover:text-foreground"
									>
										Reset
									</button>
								) : null}
							</div>
						</div>
					))}
					{shortcuts.length === 0 ? (
						<div className="text-xs text-muted-foreground py-2">
							No shortcuts registered yet.
						</div>
					) : null}
					{error ? (
						<div className="py-2 text-[10px] text-destructive">{error}</div>
					) : null}
				</div>
				<div className="flex justify-end px-4 py-3">
					<button
						type="button"
						onClick={() => onOpenChange(false)}
						className="h-7 px-3 rounded bg-primary text-primary-foreground text-xs hover:bg-primary/90"
					>
						Close
					</button>
				</div>
			</div>
		</div>,
		document.body,
	);
}

export default KeyboardShortcutsDialog;
