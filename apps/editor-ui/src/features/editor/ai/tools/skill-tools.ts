/**
 * Skill management tools — the agent can author, list and activate user skills
 * conversationally ("/skill create ..." or "remember that I always want ...").
 * Deliberately NOT behavioral memory: skills are explicit user artifacts the
 * user can inspect and delete in the UI (skills-store persists them).
 */
import { tool, zodSchema } from "ai";
import { z } from "zod";
import { BUILTIN_MODES, useSkillsStore } from "../skills/skills-store";
import { requiresApproval } from "./approval-policy";

export function buildSkillTools() {
	return {
		create_skill: tool({
			description:
				"Create a reusable skill from what the user just asked for (e.g. 'my reels style', 'client A brand rules'). Instructions should capture the RULES as imperative text that changes how future edits are planned.",
			inputSchema: zodSchema(
				z.object({
					name: z.string().min(1).max(60),
					description: z.string().min(1).max(200),
					instructions: z.string().min(1),
					preferredTools: z.array(z.string()).optional(),
					activateNow: z.boolean().default(true),
				}),
			),
			needsApproval: requiresApproval("create_skill"),
			execute: async ({
				name,
				description,
				instructions,
				preferredTools,
				activateNow,
			}) => {
				const skill = useSkillsStore.getState().addSkill({
					name,
					description,
					instructions,
					preferredTools,
					priority: 10,
				});
				if (activateNow) useSkillsStore.getState().activateSkill(skill.id);
				return {
					ok: true,
					verified: true,
					skillId: skill.id,
					name,
					active: activateNow,
					note: "Skill saved. It composes into your instructions whenever active. The user can manage skills in the Agent settings.",
				};
			},
		}),

		list_skills: tool({
			description:
				"List available skills and modes, and which are currently active.",
			inputSchema: zodSchema(z.object({})),
			needsApproval: requiresApproval("list_skills"),
			execute: async () => {
				const { skills, activeSkillIds, activeModeId } =
					useSkillsStore.getState();
				return {
					ok: true,
					mode: BUILTIN_MODES.find((m) => m.id === activeModeId)?.name ?? null,
					availableModes: BUILTIN_MODES.map((m) => ({
						id: m.id,
						name: m.name,
						description: m.description,
					})),
					skills: skills.map((s) => ({
						id: s.id,
						name: s.name,
						description: s.description,
						active: activeSkillIds.includes(s.id),
					})),
				};
			},
		}),

		activate_skill: tool({
			description:
				"Activate or deactivate a saved skill by id or exact name; set_mode switches the working persona.",
			inputSchema: zodSchema(
				z.object({
					skillId: z.string().optional(),
					activate: z.boolean().default(true),
					setMode: z
						.enum(["editor", "motion", "colorist", "social"])
						.optional(),
				}),
			),
			needsApproval: requiresApproval("activate_skill"),
			execute: async ({ skillId, activate, setMode }) => {
				const store = useSkillsStore.getState();
				if (setMode) {
					store.setMode(setMode);
					return { ok: true, verified: true, mode: setMode };
				}
				if (!skillId) return { ok: false, error: "Pass skillId or setMode." };
				const skill = store.skills.find(
					(s) =>
						s.id === skillId || s.name.toLowerCase() === skillId.toLowerCase(),
				);
				if (!skill) {
					return {
						ok: false,
						error: `Skill "${skillId}" not found. Available: ${store.skills.map((s) => s.name).join(", ") || "none"}.`,
					};
				}
				if (activate) store.activateSkill(skill.id);
				else store.deactivateSkill(skill.id);
				return {
					ok: true,
					verified: true,
					skill: skill.name,
					active: activate,
				};
			},
		}),
	};
}
