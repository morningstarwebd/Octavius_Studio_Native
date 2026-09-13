"use client";

import React from "react";
import { Scissors } from "lucide-react";
import { cn } from "@/lib/utils";
import {
	useEngineDispatch,
	useEngineSelector,
} from "../../engine/engine-provider";
import { selectRotoscopePanelOpen } from "../../engine/selectors";
import { setRotoscopePanelOpen } from "../../engine/commands";

const RotoscopeTrigger: React.FC<{ className?: string }> = ({ className }) => {
	const dispatch = useEngineDispatch();
	const open = useEngineSelector(selectRotoscopePanelOpen);
	return (
		<button
			onClick={() => dispatch(setRotoscopePanelOpen(!open))}
			className={cn(
				"inline-flex items-center justify-center gap-1.5 h-7 px-2.5 rounded-md text-[11px] font-medium border transition-colors",
				open
					? "bg-primary/15 border-primary/40 text-primary"
					: "bg-background border-border text-muted-foreground hover:bg-accent hover:text-accent-foreground",
				className,
			)}
			title={open ? "Hide the rotoscope panel" : "Open the rotoscope panel"}
		>
			<Scissors className="w-3.5 h-3.5" />
			Rotoscope
		</button>
	);
};

export default RotoscopeTrigger;

