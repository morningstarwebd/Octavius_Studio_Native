"use client";

import { Dialog, DialogContent, DialogTitle, DialogDescription } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Loader2 } from "lucide-react";
import type { PendingCaptionImport } from "../hooks/use-caption-import";

function hhmmss(ms: number): string {
	const total = Math.round(ms / 1000);
	const h = Math.floor(total / 3600);
	const m = Math.floor((total % 3600) / 60);
	const s = total % 60;
	const pad = (n: number) => String(n).padStart(2, "0");
	return `${pad(h)}:${pad(m)}:${pad(s)}`;
}

export default function CaptionImportDialog({
	pending,
	isImporting,
	error,
	onApply,
	onCancel,
}: {
	pending: PendingCaptionImport;
	isImporting: boolean;
	error: string | null;
	onApply: () => void;
	onCancel: () => void;
}) {
	const first = pending.specs[0];
	const last = pending.specs[pending.specs.length - 1];
	return (
		<Dialog open onOpenChange={(open) => { if (!open && !isImporting) onCancel(); }}>
			<DialogContent className="max-w-md">
				<DialogTitle>Import subtitles</DialogTitle>
				<DialogDescription>
					{pending.fileName} · {pending.format.toUpperCase()} · {pending.specs.length} caption
					{pending.specs.length === 1 ? "" : "s"}
				</DialogDescription>
				<div className="flex flex-col gap-3 text-xs">
					<div className="rounded-lg border border-border/40 px-3 py-2 text-muted-foreground">
						{hhmmss(first.from)} → {hhmmss(last.to)} · word timings are derived (no speech alignment in subtitle files)
					</div>
					{pending.warnings.length > 0 && (
						<div className="max-h-40 overflow-y-auto rounded-lg border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-amber-200">
							<div className="mb-1 font-medium">Warnings</div>
							<ul className="list-disc pl-4">
								{pending.warnings.map((w, i) => (
									<li key={i}>{w}</li>
								))}
							</ul>
						</div>
					)}
					{error && (
						<div role="alert" className="rounded-lg border border-red-500/40 bg-red-500/10 px-3 py-2 text-red-200">
							{error}
						</div>
					)}
					<div className="flex justify-end gap-2 pt-1">
						<Button variant="outline" size="sm" onClick={onCancel} disabled={isImporting}>
							Cancel
						</Button>
						<Button size="sm" onClick={onApply} disabled={isImporting}>
							{isImporting ? (
								<>
									<Loader2 className="mr-2 h-4 w-4 animate-spin" />
									Importing...
								</>
							) : (
								"Import"
							)}
						</Button>
					</div>
				</div>
			</DialogContent>
		</Dialog>
	);
}
