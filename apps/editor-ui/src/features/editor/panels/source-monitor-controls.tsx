"use client";

/**
 * source-monitor-controls.tsx
 * Compact Source Monitor control row adopted from FilmCraft's monitor chrome:
 * zoom and playback-resolution dropdowns plus the wrench settings menu.
 * Fully controlled — no engine/store access; the caller owns every value.
 */
import { type JSX } from "react";
import { Check, Wrench } from "lucide-react";
import {
	DropdownMenu,
	DropdownMenuCheckboxItem,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuRadioGroup,
	DropdownMenuRadioItem,
	DropdownMenuSeparator,
	DropdownMenuSub,
	DropdownMenuSubContent,
	DropdownMenuSubTrigger,
	DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
	SOURCE_DISPLAY_LABELS,
	SOURCE_RESOLUTION_LABELS,
	SOURCE_RESOLUTIONS,
	SOURCE_ZOOMS,
	zoomLabel,
	type SourceDisplayMode,
	type SourceResolutionKey,
	type SourceZoom,
} from "./source-monitor-model";

export interface SourceMonitorControlsProps {
	zoom: SourceZoom;
	onZoomChange: (zoom: SourceZoom) => void;
	resolution: SourceResolutionKey;
	onResolutionChange: (key: SourceResolutionKey) => void;
	pausedResolution: SourceResolutionKey;
	onPausedResolutionChange: (key: SourceResolutionKey) => void;
	highQualityPlayback: boolean;
	onHighQualityPlaybackChange: (enabled: boolean) => void;
	displayMode: SourceDisplayMode;
	onDisplayModeChange: (mode: SourceDisplayMode) => void;
	showRulers: boolean;
	onShowRulersChange: (enabled: boolean) => void;
	showGuides: boolean;
	onShowGuidesChange: (enabled: boolean) => void;
	guidesLocked: boolean;
	onGuidesLockedChange: (enabled: boolean) => void;
	hasGuides: boolean;
	onClearGuides: () => void;
	safeMargins: boolean;
	onSafeMarginsChange: (enabled: boolean) => void;
	canShowWaveform: boolean;
	disabled?: boolean;
}

const RESOLUTION_KEYS = Object.keys(SOURCE_RESOLUTIONS) as SourceResolutionKey[];
const RGBA_MODES = ["alpha", "red", "green", "blue"] as const;
const WAVEFORM_MODES = ["audioWaveform", "videoAndWaveform"] as const;
const ITEM_CLASS = "h-6 py-0 text-[10px]";
const TRIGGER_CLASS =
	"flex h-6 shrink-0 items-center gap-1 rounded border border-white/10 bg-[#0b0d10] px-1.5 text-[10px] text-zinc-200 transition-colors hover:bg-white/10 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-white/40 disabled:pointer-events-none disabled:opacity-40";

/** Explicit checkmark on the selected radio row (the primitive draws a dot). */
function SelectedCheck(): JSX.Element {
	return <Check className="ml-auto size-3" aria-hidden="true" />;
}

function isResolutionKey(value: string): value is SourceResolutionKey {
	return (RESOLUTION_KEYS as string[]).includes(value);
}

interface RadioRowProps {
	value: string;
	label: string;
	current: boolean;
	disabled?: boolean;
	automationId?: string;
	title?: string;
}

function RadioRow(props: RadioRowProps): JSX.Element {
	const { value, label, current, disabled = false, automationId, title } = props;
	return (
		<DropdownMenuRadioItem value={value} disabled={disabled} title={title}
			className={ITEM_CLASS} data-automation-id={automationId}>
			{label}
			{current ? <SelectedCheck /> : null}
		</DropdownMenuRadioItem>
	);
}

interface CheckRowProps {
	label: string;
	checked: boolean;
	onCheckedChange: (checked: boolean) => void;
	disabled?: boolean;
	automationId: string;
}

function CheckRow(props: CheckRowProps): JSX.Element {
	const { label, checked, onCheckedChange, disabled = false, automationId } = props;
	return (
		<DropdownMenuCheckboxItem checked={checked} onCheckedChange={onCheckedChange}
			disabled={disabled} className={ITEM_CLASS} data-automation-id={automationId}>
			{label}
		</DropdownMenuCheckboxItem>
	);
}

interface ResolutionSubmenuProps {
	label: string;
	value: SourceResolutionKey;
	onChange: (key: SourceResolutionKey) => void;
	disabled: boolean;
	automationPrefix: string;
}

function ResolutionSubmenu(props: ResolutionSubmenuProps): JSX.Element {
	const { label, value, onChange, disabled, automationPrefix } = props;
	return (
		<DropdownMenuSub>
			<DropdownMenuSubTrigger className={ITEM_CLASS} disabled={disabled}>{label}</DropdownMenuSubTrigger>
			<DropdownMenuSubContent className="text-[10px]">
				<DropdownMenuRadioGroup value={value} onValueChange={(next) => {
					if (isResolutionKey(next)) onChange(next);
				}}>
					{RESOLUTION_KEYS.map((key) => (
						<RadioRow key={key} value={key} label={SOURCE_RESOLUTION_LABELS[key]}
							current={key === value} disabled={disabled}
							automationId={`${automationPrefix}.${key}`} />
					))}
				</DropdownMenuRadioGroup>
			</DropdownMenuSubContent>
		</DropdownMenuSub>
	);
}

export default function SourceMonitorControls(props: SourceMonitorControlsProps): JSX.Element {
	const {
		zoom, onZoomChange, resolution, onResolutionChange,
		pausedResolution, onPausedResolutionChange,
		highQualityPlayback, onHighQualityPlaybackChange,
		displayMode, onDisplayModeChange,
		showRulers, onShowRulersChange, showGuides, onShowGuidesChange,
		guidesLocked, onGuidesLockedChange, hasGuides, onClearGuides,
		safeMargins, onSafeMarginsChange, canShowWaveform, disabled = false,
	} = props;
	const zoomText = zoomLabel(zoom);

	return (
		<div className="flex h-6 shrink-0 items-center gap-1" data-automation-id="source.controls">
			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<button type="button" disabled={disabled} title="Select Zoom Level"
						data-automation-id="source.zoom" data-testid="source-zoom" className={TRIGGER_CLASS}>
						{zoomText}
					</button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-[10px]">
					<DropdownMenuRadioGroup value={zoomText} onValueChange={(value) => {
						const next = SOURCE_ZOOMS.find((candidate) => zoomLabel(candidate) === value);
						if (next !== undefined) onZoomChange(next);
					}}>
						{SOURCE_ZOOMS.map((level) => (
							<RadioRow key={zoomLabel(level)} value={zoomLabel(level)} label={zoomLabel(level)}
								current={zoomLabel(level) === zoomText} disabled={disabled}
								automationId={`source.zoom.${zoomLabel(level)}`} />
						))}
					</DropdownMenuRadioGroup>
				</DropdownMenuContent>
			</DropdownMenu>

			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<button type="button" disabled={disabled} title="Select Playback Resolution"
						data-automation-id="source.resolution" data-testid="source-resolution"
						className={`${TRIGGER_CLASS} min-w-[3rem] justify-center`}>
						{SOURCE_RESOLUTION_LABELS[resolution]}
					</button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="start" className="text-[10px]">
					<DropdownMenuRadioGroup value={resolution} onValueChange={(next) => {
						if (isResolutionKey(next)) onResolutionChange(next);
					}}>
						{RESOLUTION_KEYS.map((key) => (
							<RadioRow key={key} value={key} label={SOURCE_RESOLUTION_LABELS[key]}
								current={key === resolution} disabled={disabled}
								automationId={`source.resolution.${key}`} />
						))}
					</DropdownMenuRadioGroup>
				</DropdownMenuContent>
			</DropdownMenu>

			<DropdownMenu>
				<DropdownMenuTrigger asChild>
					<button type="button" disabled={disabled} title="Settings" aria-label="Settings"
						data-automation-id="source.settings" data-testid="source-settings"
						className={`${TRIGGER_CLASS} w-6 justify-center px-0`}>
						<Wrench className="size-3" aria-hidden="true" />
					</button>
				</DropdownMenuTrigger>
				<DropdownMenuContent align="end" className="text-[10px]">
					<DropdownMenuRadioGroup value={displayMode} onValueChange={(next) => {
						if (Object.prototype.hasOwnProperty.call(SOURCE_DISPLAY_LABELS, next)) {
							onDisplayModeChange(next as SourceDisplayMode);
						}
					}}>
						<RadioRow value="composite" label={SOURCE_DISPLAY_LABELS.composite}
							current={displayMode === "composite"} disabled={disabled}
							automationId="source.display.composite" />
						<DropdownMenuSub>
							<DropdownMenuSubTrigger className={ITEM_CLASS} disabled={disabled}>
								RGBA Channels
							</DropdownMenuSubTrigger>
							<DropdownMenuSubContent className="text-[10px]">
								{RGBA_MODES.map((mode) => (
									<RadioRow key={mode} value={mode} label={SOURCE_DISPLAY_LABELS[mode]}
										current={displayMode === mode} disabled={disabled}
										automationId={`source.display.${mode}`} />
								))}
							</DropdownMenuSubContent>
						</DropdownMenuSub>
						{WAVEFORM_MODES.map((mode) => (
							<RadioRow key={mode} value={mode} label={SOURCE_DISPLAY_LABELS[mode]}
								current={displayMode === mode} disabled={disabled || !canShowWaveform}
								title={canShowWaveform ? undefined : "No audio in this source"}
								automationId={`source.display.${mode}`} />
						))}
					</DropdownMenuRadioGroup>
					<DropdownMenuSeparator />
					<ResolutionSubmenu label="Playback Resolution" value={resolution}
						onChange={onResolutionChange} disabled={disabled}
						automationPrefix="source.settings.playback-resolution" />
					<ResolutionSubmenu label="Paused Resolution" value={pausedResolution}
						onChange={onPausedResolutionChange} disabled={disabled}
						automationPrefix="source.settings.paused-resolution" />
					<CheckRow label="High Quality Playback" checked={highQualityPlayback}
						onCheckedChange={onHighQualityPlaybackChange} disabled={disabled}
						automationId="source.settings.high-quality-playback" />
					<DropdownMenuSeparator />
					<CheckRow label="Show Rulers" checked={showRulers}
						onCheckedChange={onShowRulersChange} disabled={disabled}
						automationId="source.settings.show-rulers" />
					<CheckRow label="Show Guides" checked={showGuides}
						onCheckedChange={onShowGuidesChange} disabled={disabled}
						automationId="source.settings.show-guides" />
					<CheckRow label="Lock Guides" checked={guidesLocked}
						onCheckedChange={onGuidesLockedChange} disabled={disabled || !hasGuides}
						automationId="source.settings.lock-guides" />
					<DropdownMenuItem onSelect={onClearGuides} disabled={disabled || !hasGuides}
						className={ITEM_CLASS} data-automation-id="source.settings.clear-guides">
						Clear Guides
					</DropdownMenuItem>
					<CheckRow label="Safe Margins" checked={safeMargins}
						onCheckedChange={onSafeMarginsChange} disabled={disabled}
						automationId="source.settings.safe-margins" />
				</DropdownMenuContent>
			</DropdownMenu>
		</div>
	);
}
