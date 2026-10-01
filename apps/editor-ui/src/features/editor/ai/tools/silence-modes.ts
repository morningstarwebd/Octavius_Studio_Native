/**
 * Silence intensity modes — the single source of truth.
 *
 * Previously the value lived as a private `INTENSITIES` array inside
 * ai-tools.ts, so the slash parser could not recognise `/silence aggressive`
 * and silently dropped the user's decision. Both the tool schema and the slash
 * parser now read this list, which is what makes the two paths converge.
 */
export const SILENCE_INTENSITIES = [
	"conservative",
	"balanced",
	"aggressive",
] as const;

export type SilenceIntensity = (typeof SILENCE_INTENSITIES)[number];

export function isSilenceIntensity(
	value: string | undefined | null,
): value is SilenceIntensity {
	return (
		typeof value === "string" &&
		(SILENCE_INTENSITIES as readonly string[]).includes(
			value.toLowerCase(),
		)
	);
}
