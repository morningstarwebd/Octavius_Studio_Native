// Part 2 of the split module (mechanical; logic unchanged).
import type { WordSelectorPanelProps } from "./part_01";
import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";


export const WordSelectorPanel: React.FC<WordSelectorPanelProps> = ({
	words,
	selectedIndices,
	onSelectionChange,
}) => {
	const lastClickedIndex = useRef<number | null>(null);

	const handleWordClick = (index: number, e: React.MouseEvent) => {
		e.stopPropagation();
		if (e.shiftKey && lastClickedIndex.current !== null) {
			const start = Math.min(lastClickedIndex.current, index);
			const end = Math.max(lastClickedIndex.current, index);
			const rangeIndices = Array.from({ length: end - start + 1 }, (_, i) => start + i);
			const newSelection = [...new Set([...selectedIndices, ...rangeIndices])];
			onSelectionChange(newSelection);
		} else if (e.ctrlKey || e.metaKey) {
			const has = selectedIndices.includes(index);
			const next = has
				? selectedIndices.filter((x) => x !== index)
				: [...selectedIndices, index];
			onSelectionChange(next);
		} else {
			const has = selectedIndices.includes(index);
			if (has) {
				onSelectionChange(selectedIndices.filter((x) => x !== index));
			} else {
				onSelectionChange([...selectedIndices, index]);
			}
		}
		lastClickedIndex.current = index;
	};

	return (
		<div
			className="relative w-full rounded overflow-hidden"
			style={{
				minHeight: 64,
				backgroundColor: "#171a21",
			}}
		>
			<div
				className="absolute inset-0 flex items-center justify-center"
				style={{ padding: "8px" }}
			>
				{words.length > 0 ? (
					<div
						style={{
							display: "flex",
							flexWrap: "wrap",
							gap: "4px",
							justifyContent: "center",
							alignItems: "center",
							width: "100%",
						}}
					>
						{words.map((w, i) => {
							const isSelected = selectedIndices.includes(i);
							return (
								<button
									key={i}
									type="button"
									style={{
										display: "inline-block",
										padding: "2px 4px",
										fontSize: 12,
										fontWeight: 600,
										color: "#ffffff",
										cursor: "pointer",
										border: isSelected ? "1px solid #4ea1ff" : "1px solid transparent",
										borderRadius: "4px",
										background: isSelected ? "rgba(78, 161, 255, 0.15)" : "transparent",
										transition: "border-color 0.1s ease, box-shadow 0.1s ease, background-color 0.1s ease",
										userSelect: "none",
										lineHeight: "normal",
									}}
									onClick={(e) => handleWordClick(i, e)}
								>
									{w}
								</button>
							);
						})}
					</div>
				) : (
					<p className="text-[9px] text-muted-foreground text-center">
						No text
					</p>
				)}
			</div>
		</div>
	);
};