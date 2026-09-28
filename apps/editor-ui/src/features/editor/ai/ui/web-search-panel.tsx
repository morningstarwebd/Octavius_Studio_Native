"use client";

import { useState } from "react";
import { executeEditorTool } from "../tools/run-tool";

interface WebSearchCard {
	title: string;
	url: string;
	snippet?: string | null;
	domain: string;
	position: number;
}

/**
 * GATE 8: dedicated web-search surface. Renders the `web_search` tool result
 * (SearchCards) as cards — never as chat dumps. Every normal web result gets
 * exactly one action: Open in the owned browser. Preview/Download/Import
 * appear ONLY for media candidates (GATE 10), never here.
 */
export function WebSearchPanel({ invocation }: { invocation: any }) {
	const result = invocation?.result as
		| {
				ok?: boolean;
				error?: string;
				query?: string;
				engine?: string;
				results?: WebSearchCard[];
		  }
		| undefined;
	const [opening, setOpening] = useState<string | null>(null);

	if (!result) {
		return (
			<div className="rounded-lg border border-white/[0.07] bg-white/[0.02] px-2.5 py-1.5 text-[11.5px] text-[#A5A1B5]">
				Searching the web…
			</div>
		);
	}
	if (result.ok === false) {
		return (
			<div className="rounded-lg border border-white/[0.07] bg-white/[0.02] px-2.5 py-1.5 text-[11.5px] text-[#ff8a80]">
				Web search failed: {result.error ?? "unknown error"}
			</div>
		);
	}
	const cards = result.results ?? [];
	const onOpen = async (url: string) => {
		setOpening(url);
		try {
			await executeEditorTool("browser_navigate", { url }, { managed: true });
		} finally {
			setOpening(null);
		}
	};
	return (
		<div className="space-y-2 rounded-lg border border-white/[0.07] bg-white/[0.02] px-2.5 py-2">
			<div className="flex items-center gap-2 text-[11px] text-[#6E6A79]">
				<span className="font-medium text-[#A5A1B5]">
					{result.query ? `Web — ${result.query}` : "Web results"}
				</span>
				{result.engine ? <span>via {result.engine}</span> : null}
				<span className="ml-auto">
					{cards.length} result{cards.length === 1 ? "" : "s"} · untrusted
					web content
				</span>
			</div>
			{cards.map((card) => (
				<div
					key={`${card.position}-${card.url}`}
					className="rounded-md border border-white/[0.05] bg-black/20 px-2.5 py-2"
				>
					<div className="flex items-baseline gap-2">
						<span className="text-[10px] text-[#6E6A79]">
							{card.position}
						</span>
						<button
							type="button"
							onClick={() => void onOpen(card.url)}
							disabled={opening === card.url}
							className="text-left text-[12px] font-medium text-[#C9B8FF] hover:underline disabled:opacity-60"
						>
							{card.title}
						</button>
					</div>
					<div className="mt-0.5 text-[10.5px] text-[#6E6A79]">
						{card.domain}
					</div>
					{card.snippet ? (
						<div className="mt-1 text-[11.5px] leading-relaxed text-[#A5A1B5]">
							{card.snippet}
						</div>
					) : null}
					<button
						type="button"
						onClick={() => void onOpen(card.url)}
						disabled={opening === card.url}
						className="mt-1.5 rounded border border-white/10 px-2 py-0.5 text-[11px] text-[#D7D7DD] hover:bg-white/[0.06] disabled:opacity-60"
					>
						{opening === card.url ? "Opening…" : "Open"}
					</button>
				</div>
			))}
		</div>
	);
}
