/**
 * Model-selection reconciliation.
 *
 * Discovery is INFORMATION, not authority: it may add options to the picker
 * and may fill an EMPTY selection, but it must never overwrite a model the
 * user (or `activate_provider`) already chose. See Audit Bug 3 — the old
 * `if (!ordered.includes(model)) setModel(default)` silently swapped the
 * active model on every dialog open that could not list it.
 */

export interface ModelSelectionInput {
	/** Models returned by discovery, already ordered by the caller. */
	discovered: readonly string[];
	/** The model currently selected/active. Empty string = nothing chosen. */
	current: string;
	/** Preset's curated default; only consulted when nothing is chosen. */
	defaultModel?: string;
}

export interface ModelSelection {
	/** What the picker should show as selected. */
	model: string;
	/** Options to display: the choice first, then everything discovered. */
	options: string[];
	/** True when the choice was kept despite not appearing in discovery. */
	keptUnknown: boolean;
	/** Human-readable justification, surfaced as a toast. */
	reason: string;
}

/**
 * Decide (model, options) after a discovery round trip.
 *
 *  1. Non-empty `current` that discovery lists → keep, no reshuffling.
 *  2. Non-empty `current` that discovery does NOT list → keep it and prepend
 *     it to the options so it stays visible and re-selectable.
 *  3. Empty `current` → preset default if it is listed, else the first
 *     discovered model, else nothing.
 *  4. No discovery results at all → whatever is already chosen survives.
 */
export function reconcileModelSelection(
	input: ModelSelectionInput,
): ModelSelection {
	const { discovered, current, defaultModel } = input;
	const trimmed = current.trim();

	if (trimmed) {
		if (discovered.includes(trimmed)) {
			return {
				model: trimmed,
				options: [...discovered],
				keptUnknown: false,
				reason: "selected model is listed by discovery",
			};
		}
		return {
			model: trimmed,
			options: [trimmed, ...discovered],
			keptUnknown: true,
			reason: `"${trimmed}" is not listed by discovery — kept as selected`,
		};
	}

	if (!discovered.length) {
		return {
			model: "",
			options: [],
			keptUnknown: false,
			reason: "no models discovered and nothing selected",
		};
	}
	const fallback =
		defaultModel && discovered.includes(defaultModel)
			? defaultModel
			: discovered[0];
	return {
		model: fallback,
		options: [...discovered],
		keptUnknown: false,
		reason: `no model selected — defaulted to "${fallback}"`,
	};
}
