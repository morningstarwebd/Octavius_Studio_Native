"use client";

/**
 * panels/components/audio-fx/AudioFxCard.tsx
 * ─────────────────────────────────────────────────────────────────────────────
 * The audio effect card — the visual redesign of an applied AUDIO effect in
 * the Effect Controls inspector.
 *
 * Structure (spec §8/§58 — graph first, controls underneath):
 *
 *   ┌──────────────────────────────┐
 *   │ ⌄ [FX] Effect Name   ○ ↻ ⋮  │  header (38px)
 *   ├──────────────────────────────┤
 *   │ graph (full card width)      │  visual explanation
 *   ├──────────────────────────────┤
 *   │ Preset        [Default    ˅] │  optional
 *   │ ◇ Label      ━━━━●━━  1.0 dB│  parameter rows (26–28px)
 *   │ › Advanced (2)               │  collapsed secondary
 *   └──────────────────────────────┘
 *
 * VISUAL-ONLY contract: parameter names, ranges, defaults, presets, bypass,
 * keyframes, DSP and the graph math (computed by the NATIVE engine through the
 * `effect_curve` probe, drawn by AudioEffectGraph) are untouched. This
 * component changes presentation only — the same rows/values that existed
 * before, rendered by the shared primitives.
 */

import { cn } from "@/lib/utils";
import React, { useState } from "react";
import { bindingRequirementsMet } from "../../../audio/automation/types";
import type {
	AudioEffectControl,
	AudioEffectDef,
} from "../../../data/audio-effects";
import { getAudioPresets } from "../../../data/audio-presets";
import type { AppliedEffect } from "../../../data/video-effects";
import { AudioEffectGraph, hasAudioEffectGraph } from "../audio-effect-graph";
import {
	ParamStopwatch,
	isControlAnimatable,
	useEffectParamKeyframes,
} from "../effect-keyframe-control";
import { AdvancedRow,
	EffectHeader,
	FxParamRow,
	FxSliderValue,
	FxToggle,
	PresetField,
} from "./primitives";
import { ChevronDown } from "lucide-react";
import { FX } from "./tokens";

export interface AudioFxCardProps {
	effect: AppliedEffect;
	def: AudioEffectDef;
	clipId: string;
	isMuted: boolean;
	bypassAll: boolean;
	kf: ReturnType<typeof useEffectParamKeyframes>;
	onToggleMute: () => void;
	onReset: () => void;
	/** Param edit — invalidates the applied-preset claim + auto-keyframes. */
	onParamChange: (key: string, value: number | string | boolean) => void;
	/** Gesture hooks — slider pointer-down / pointer-up & input focus/blur
	 *  open and close the native gesture batch (one drag = one undo entry). */
	onGestureBegin?: () => void;
	onGestureEnd?: () => void;
	/** Apply a preset with the ORIGINAL semantics: merge into current params
	 *  + stamp __preset (one dispatch, no auto-keyframing of preset values). */
	onApplyPreset: (presetId: string) => void;
	onClearPreset: () => void;
	onRemove?: () => void;
	onCopy?: () => void;
}

export const AudioFxCard: React.FC<AudioFxCardProps> = ({
	effect,
	def,
	clipId,
	isMuted,
	bypassAll,
	kf,
	onToggleMute,
	onReset,
	onParamChange,
	onGestureBegin,
	onGestureEnd,
	onApplyPreset,
	onClearPreset,
	onRemove,
	onCopy,
}) => {
	const [collapsed, setCollapsed] = useState(false);
	const [advancedOpen, setAdvancedOpen] = useState(false);
	const [graphOpen, setGraphOpen] = useState(true);
	const params = (effect.params ?? {}) as Record<string, unknown>;
	const disabled = isMuted || bypassAll;

	const visible = def.controls.filter((ctrl: AudioEffectControl) =>
		bindingRequirementsMet(ctrl.requires, params as Record<string, any>),
	);
	const primary = visible.filter((c) => !c.advanced);
	const secondary = visible.filter((c) => c.advanced);
	const presets = getAudioPresets(def.kind);
	const appliedPresetId =
		typeof params.__preset === "string" ? (params.__preset as string) : "";
	const appliedPreset = presets.find((p) => p.id === appliedPresetId);

	/** Group primary params under sparse subgroup labels (spec §44) — only for
	 *  effects that declare `groups` via control groups; audio defs do not, so
	 *  this renders a flat list today and gains grouping for free later. */
	const renderRow = (ctrl: AudioEffectControl) => {
		const value = params[ctrl.key] ?? ctrl.default;
		const animatable = ctrl.type === "range" && isControlAnimatable(ctrl);
		const animated = animatable ? kf.isAnimated(ctrl.key) : false;
		// When keyframed, DISPLAY the evaluated value at the playhead so the
		// slider stays in sync with the Keyframe Panel (unchanged behavior).
		const shownValue = animated
			? kf.displayValue(
					ctrl.key,
					typeof value === "number" || typeof value === "string"
						? value
						: ctrl.default,
				)
			: value;

		const keyframe = animatable ? (
			<ParamStopwatch
				atPlayhead={!!kf.keyframeAtPlayhead(ctrl.key)}
				animated={animated}
				disabled={disabled}
				onAdd={() =>
					kf.addAtPlayhead(
						ctrl.key,
						typeof value === "number" || typeof value === "string"
							? value
							: ctrl.default,
					)
				}
				onRemove={() => kf.removeAtPlayhead(ctrl.key)}
			/>
		) : null;

		if (ctrl.type === "range") {
			return (
				<FxParamRow
					key={ctrl.key}
					label={ctrl.label}
					keyframe={keyframe}
					disabled={disabled}
				>
					<FxSliderValue
						value={
							typeof shownValue === "number"
								? shownValue
								: Number(shownValue) || 0
						}
						min={ctrl.min ?? 0}
						max={ctrl.max ?? 100}
						step={ctrl.step ?? 1}
						unit={ctrl.unit}
						disabled={disabled}
						resetValue={
							typeof ctrl.default === "number" ? ctrl.default : undefined
						}
						onChange={(v) => onParamChange(ctrl.key, v)}
						onGestureBegin={onGestureBegin}
						onGestureEnd={onGestureEnd}
					/>
				</FxParamRow>
			);
		}

		if (ctrl.type === "toggle") {
			return (
				<FxParamRow key={ctrl.key} label={ctrl.label} disabled={disabled}>
					<span className="flex-1" />
					<FxToggle
						checked={!!shownValue}
						disabled={disabled}
						title={ctrl.label}
						onChange={(v) => onParamChange(ctrl.key, v)}
					/>
				</FxParamRow>
			);
		}

		if (ctrl.type === "select" && ctrl.options) {
			return (
				<FxParamRow key={ctrl.key} label={ctrl.label} disabled={disabled}>
					<select
						value={String(shownValue)}
						disabled={disabled}
						onChange={(e) => onParamChange(ctrl.key, e.target.value)}
						className="flex-1 min-w-0 text-[11px] rounded-[5px] px-1.5 outline-none cursor-pointer disabled:opacity-40"
						style={{
							height: 24,
							background: FX.surface.input,
							border: `1px solid ${FX.border.field}`,
							color: FX.text.value,
						}}
					>
						{ctrl.options.map((opt) => (
							<option key={opt.value} value={opt.value}>
								{opt.label}
							</option>
						))}
					</select>
				</FxParamRow>
			);
		}

		// Audio defs have no color controls today; render a disabled-safe stub so
		// unknown control types can never crash the card.
		return (
			<FxParamRow key={ctrl.key} label={ctrl.label} disabled>
				<span className="flex-1" style={{ color: FX.text.meta, fontSize: 11 }}>
					{String(shownValue)}
				</span>
			</FxParamRow>
		);
	};

	return (
		// No card chrome — the effect lives directly in the inspector, separated
		// by the panel's standard hairline (same pattern as the video rows).
		<div
			className={cn(
				"border-b border-[rgba(255,255,255,0.06)] last:border-b-0 pb-1",
				isMuted && "opacity-50",
			)}
		>
			<div style={{ padding: `0 ${FX.space.cardPadX}px 2px` }}>
				<EffectHeader
					name={def.name}
					muted={isMuted}
					collapsed={collapsed}
					onToggleCollapsed={() => setCollapsed((c) => !c)}
					onToggleMuted={onToggleMute}
					onReset={onReset}
					onCopy={onCopy}
					onRemove={onRemove}
				/>

				{!collapsed && (
					<>
						{/* Graph — full width, 8px above and below (spec §21). Sticky:
						    the graph stays pinned while the parameter list scrolls, and
						    can be collapsed outright by the user. */}
						{hasAudioEffectGraph(def.kind) && (
							<div
								className="sticky z-[5] -mx-1 px-1 py-0.5 border-b border-white/5"
								style={{ top: 0, background: FX.surface.card, marginBottom: 4 }}
							>
								<div className="flex items-center justify-between px-0.5 pb-0.5">
									<span className="text-[8px] uppercase tracking-wider" style={{ color: FX.text.meta }}>
										{graphOpen ? "Graph" : "Graph (hidden)"}
									</span>
									<button
										type="button"
										onClick={() => setGraphOpen((v) => !v)}
										title={graphOpen ? "Collapse graph" : "Expand graph"}
										className="w-4 h-4 rounded flex items-center justify-center hover:bg-white/5"
										style={{ color: FX.text.meta }}
									>
										<ChevronDown
											className={cn("w-3 h-3 transition-transform", !graphOpen && "-rotate-90")}
										/>
									</button>
								</div>
								{graphOpen && (
									<div style={{ marginBottom: FX.space.graphToParams - 6 }}>
										<AudioEffectGraph
											clipId={clipId}
											effectId={effect.id}
											kind={def.kind}
											params={params as Record<string, any>}
										/>
									</div>
								)}
							</div>
						)}

						{/* Preset */}
						{presets.length > 0 && (
							<div style={{ marginBottom: 2 }}>
								<PresetField
									presets={presets}
									appliedId={appliedPresetId}
									appliedName={appliedPreset?.name}
									disabled={disabled}
									onApply={onApplyPreset}
									onClear={onClearPreset}
								/>
							</div>
						)}

						{/* Primary parameter rows — 3px vertical gap so the value
					    boxes breathe (26px rows → ~5px between boxes). */}
						<div className="space-y-[3px]">{primary.map(renderRow)}</div>

						{/* Advanced — ONE separator, collapsed by default */}
						{secondary.length > 0 && (
							<AdvancedRow
								label={`Advanced (${secondary.length})`}
								open={advancedOpen}
								onToggle={() => setAdvancedOpen((o) => !o)}
							>
								{secondary.map(renderRow)}
							</AdvancedRow>
						)}
					</>
				)}
			</div>
		</div>
	);
};

export default AudioFxCard;
