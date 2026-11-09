// The Adopted Transitions catalogue — types and row shapes.
// Split from the original adopted-transitions.ts (the re-export facade file keeps the import path stable).

export type AdoptedTransitionStatus = "ready" | "partial" | "pending-kernel";

export interface AdoptedTransitionDef {
	/** FilmCraft donor id (`filmcraft-main/crates/project/src/vtransition.rs`). */
	donorId: string;
	name: string;
	/** Donor family. */
	group:
		| "Dissolve"
		| "Wipe"
		| "Slide"
		| "Lights"
		| "Text"
		| "Grunge"
		| "Animation"
		| "Transformers"
		| "Smart"
		| "Immersive";
	status: AdoptedTransitionStatus;
	/**
	 * Host kind to apply for ready/partial rows. Ready rows name the adopted
	 * kernel kind; partial rows name the existing panel kind.
	 */
	hostKind?: string;
	/** For partial: exactly what differs from the donor. For pending: why. */
	note: string;
	defaultDurationMs?: number;
}
