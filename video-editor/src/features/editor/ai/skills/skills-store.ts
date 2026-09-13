/**
 * Skills & Modes — the personalization layer (memory persistence deliberately
 * deferred per product decision; skills persist to localStorage as user-authored
 * CONFIG, not behavioral memory, and can be cleared via clearAllSkills).
 *
 * A SKILL is a named instruction pack the agent composes into its instructions
 * when activated. A MODE is a built-in preset persona (editor/motion/colorist/social).
 */
import { create } from "zustand";

export interface Skill {
	id: string;
	name: string;
	description: string;
	/** Instruction text injected into the system prompt when active. */
	instructions: string;
	/** Tool names this skill relies on (advisory metadata). */
	preferredTools?: string[];
	/** Lower = higher priority when multiple skills are active. */
	priority: number;
	builtin?: boolean;
	createdAt: number;
}

export interface Mode {
	id: string;
	name: string;
	description: string;
	instructions: string;
	builtin: boolean;
}

const STORAGE_KEY = "octavius-agent-skills-v1";

export const BUILTIN_MODES: Mode[] = [
	{
		id: "editor",
		name: "Editor",
		description:
			"Cutting, pacing, story, audio, captions — general timeline work.",
		instructions:
			"MODE: EDITOR. Prioritize narrative flow, pacing and audio clarity. Prefer minimal, purposeful cuts; keep transitions subtle unless asked for energy; always keep A/V in sync; when tightening, use ripple edits to avoid gaps.",
		builtin: true,
	},
	{
		id: "motion",
		name: "Motion Designer",
		description: "Typography, keyframes, transitions, effects, animation feel.",
		instructions:
			"MODE: MOTION DESIGNER. Prioritize motion quality: use eased keyframes (never raw linear for entrances), stagger text by 30-60ms, keep animations 200-400ms unless intentional, respect safe margins, and verify with inspect_frame when available.",
		builtin: true,
	},
	{
		id: "colorist",
		name: "Colorist",
		description: "Color, exposure, contrast, skin tones, shot matching.",
		instructions:
			"MODE: COLORIST. Balance exposure first (basicCorrection), then contrast curves, then secondary corrections for skin/sky. Keep skin tones natural; prefer subtle saturation (±10); use colorWheelsAndMatch for shot matching; avoid clipping highlights or crushing blacks; preview with inspect_frame when available.",
		builtin: true,
	},
	{
		id: "social",
		name: "Social",
		description: "Shorts, reels, hooks, captions, vertical composition.",
		instructions:
			"MODE: SOCIAL. Optimize for retention: hook in the first 2 seconds, dense word-level captions with high contrast, punchy zoom-ins on emphasis, 9:16-safe framing (keep text within the middle 80%), fast pacing, and music ducked under speech.",
		builtin: true,
	},
];

function loadPersistedSkills(): Skill[] {
	if (typeof window === "undefined") return [];
	try {
		const raw = window.localStorage.getItem(STORAGE_KEY);
		return raw ? (JSON.parse(raw) as Skill[]) : [];
	} catch {
		return [];
	}
}

function persist(skills: Skill[]): void {
	if (typeof window === "undefined") return;
	try {
		window.localStorage.setItem(
			STORAGE_KEY,
			JSON.stringify(skills.filter((s) => !s.builtin)),
		);
	} catch {
		/* storage full/unavailable — skills stay session-only */
	}
}

interface SkillsState {
	skills: Skill[];
	activeSkillIds: string[];
	activeModeId: string | null;
	addSkill: (s: Omit<Skill, "id" | "createdAt">) => Skill;
	removeSkill: (id: string) => void;
	activateSkill: (id: string) => void;
	deactivateSkill: (id: string) => void;
	setMode: (id: string | null) => void;
	clearAllSkills: () => void;
}

export const useSkillsStore = create<SkillsState>((set, get) => ({
	skills: loadPersistedSkills(),
	activeSkillIds: [],
	activeModeId: null,
	addSkill: (s) => {
		const skill: Skill = {
			...s,
			id: `skill-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
			createdAt: Date.now(),
		};
		const next = [...get().skills, skill];
		persist(next);
		set({ skills: next });
		return skill;
	},
	removeSkill: (id) => {
		const next = get().skills.filter((s) => s.id !== id);
		persist(next);
		set({
			skills: next,
			activeSkillIds: get().activeSkillIds.filter((x) => x !== id),
		});
	},
	activateSkill: (id) =>
		set((s) => ({
			activeSkillIds: s.activeSkillIds.includes(id)
				? s.activeSkillIds
				: [...s.activeSkillIds, id],
		})),
	deactivateSkill: (id) =>
		set((s) => ({ activeSkillIds: s.activeSkillIds.filter((x) => x !== id) })),
	setMode: (id) => set({ activeModeId: id }),
	clearAllSkills: () => {
		persist([]);
		set({ skills: [], activeSkillIds: [] });
	},
}));

/** Compose active mode + skills into an instruction block for the system prompt. */
export function composePersonalization(): string {
	const { skills, activeSkillIds, activeModeId } = useSkillsStore.getState();
	const parts: string[] = [];
	const mode = BUILTIN_MODES.find((m) => m.id === activeModeId);
	if (mode) parts.push(mode.instructions);
	const active = skills
		.filter((s) => activeSkillIds.includes(s.id))
		.sort((a, b) => a.priority - b.priority);
	for (const s of active) parts.push(`SKILL "${s.name}": ${s.instructions}`);
	return parts.join("\n\n");
}
