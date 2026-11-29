/**
 * bridge/command-mailbox.ts
 *
 * Bounded, priority-aware command mailbox and unified rAF parameter scheduler.
 *
 * Replaces the unbounded FIFO promise chain in `native-content-driver.ts` with:
 * - Priority lanes:
 *   - "critical" (P0): transaction boundaries (batchBegin/End/Cancel, batchCommands),
 *     undo/redo, persistence — never dropped, never superseded.
 *   - "interactive" (P1): keyed latest-value parameter updates — repeated updates
 *     for the same `coalesceKey` overwrite the pending slot and resolve the
 *     superseded caller cleanly without executing obsolete intermediate values.
 *   - "normal" (P2): discrete structural commands — bounded FIFO; rejects on
 *     saturation instead of growing unboundedly.
 * - Barrier epochs: P1 interactive updates can run ahead of queued P2 items so
 *   slow discrete commands do not starve sliders, while P0 transaction barriers
 *   are strictly respected (commands inside a batch never reorder past batchEnd).
 * - Context epochs: project switches / teardowns advance `contextEpoch`,
 *   cancelling stale pending work and rejecting stale completions.
 */

export type CommandPriority = "critical" | "interactive" | "normal";

export class MailboxSaturatedError extends Error {
	readonly priority: CommandPriority;
	readonly capacity: number;

	constructor(priority: CommandPriority, capacity: number) {
		super(`command mailbox saturated (${priority}, capacity=${capacity})`);
		this.name = "MailboxSaturatedError";
		this.priority = priority;
		this.capacity = capacity;
	}
}

export interface CommandMailboxOptions {
	maxInteractiveSlots?: number;
	maxDiscreteQueue?: number;
	maxCriticalQueue?: number;
}

export type EnqueueOutcomeStatus = "accepted" | "superseded" | "rejected";

export interface EnqueueOutcome<T> {
	status: EnqueueOutcomeStatus;
	value: T | null;
}

export interface CommandMailboxStats {
	enqueued: number;
	completed: number;
	coalesced: number;
	superseded: number;
	droppedOverflow: number;
	staleRejected: number;
	pendingInteractive: number;
	pendingDiscrete: number;
	pendingCritical: number;
	inFlight: boolean;
	contextEpoch: number;
}

interface DiscreteEntry<T = unknown> {
	seq: number;
	epoch: number;
	barrierEpoch: number;
	priority: "critical" | "normal";
	dependencyScope?: string;
	operation: () => Promise<T> | null;
	resolve: (value: T | null) => void;
	reject: (reason?: unknown) => void;
}

interface InteractiveSlot<T = unknown> {
	key: string;
	seq: number;
	epoch: number;
	barrierEpoch: number;
	dependencyScope?: string;
	operation: () => Promise<T> | null;
	resolve: (value: T | null) => void;
	reject: (reason?: unknown) => void;
}

export const DEFAULT_MAX_INTERACTIVE_SLOTS = 256;
export const DEFAULT_MAX_DISCRETE_QUEUE = 512;
export const DEFAULT_MAX_CRITICAL_QUEUE = 128;

export class CommandMailbox {
	private readonly maxInteractiveSlots: number;
	private readonly maxDiscreteQueue: number;
	private readonly maxCriticalQueue: number;

	private readonly discreteQueue: DiscreteEntry[] = [];
	private readonly interactiveSlots = new Map<string, InteractiveSlot>();

	private seqCounter = 0;
	private contextEpoch = 0;
	private barrierEpoch = 0;
	private draining = false;
	private drainScheduled = false;

	private stats = {
		enqueued: 0,
		completed: 0,
		coalesced: 0,
		superseded: 0,
		droppedOverflow: 0,
		staleRejected: 0,
	};

	constructor(options: CommandMailboxOptions = {}) {
		this.maxInteractiveSlots = Math.max(
			1,
			options.maxInteractiveSlots ?? DEFAULT_MAX_INTERACTIVE_SLOTS,
		);
		this.maxDiscreteQueue = Math.max(
			1,
			options.maxDiscreteQueue ?? DEFAULT_MAX_DISCRETE_QUEUE,
		);
		this.maxCriticalQueue = Math.max(
			2,
			options.maxCriticalQueue ?? DEFAULT_MAX_CRITICAL_QUEUE,
		);
	}

	enqueue<T>(
		operation: () => Promise<T> | null,
		options?: {
			priority?: CommandPriority;
			coalesceKey?: string;
			dependencyScope?: string;
			allowReservedCriticalSlot?: boolean;
		},
	): Promise<T | null> {
		const priority = options?.priority ?? "normal";
		const coalesceKey = options?.coalesceKey;
		const dependencyScope = options?.dependencyScope;
		const epoch = this.contextEpoch;
		const seq = ++this.seqCounter;
		this.stats.enqueued += 1;

		if (priority === "interactive" && coalesceKey) {
			return this.enqueueInteractive(
				coalesceKey,
				seq,
				epoch,
				dependencyScope,
				operation,
			);
		}

		// P0 critical commands (batchBegin/End/Cancel, batchCommands, undo/redo)
		// are bounded at `maxCriticalQueue` (with 1 reserved closing slot for
		// batchEnd/batchCancel so an open transaction can never be stranded).
		if (priority === "critical") {
			const criticalCount = this.discreteQueue.filter(
				(e) => e.priority === "critical",
			).length;
			const limit = options?.allowReservedCriticalSlot
				? this.maxCriticalQueue
				: this.maxCriticalQueue - 1;
			if (criticalCount >= limit) {
				this.stats.droppedOverflow += 1;
				return Promise.reject(
					new MailboxSaturatedError("critical", this.maxCriticalQueue),
				);
			}
			this.barrierEpoch += 1;
		} else {
			const normalCount = this.discreteQueue.filter(
				(e) => e.priority === "normal",
			).length;
			if (normalCount >= this.maxDiscreteQueue) {
				this.stats.droppedOverflow += 1;
				return Promise.reject(
					new MailboxSaturatedError("normal", this.maxDiscreteQueue),
				);
			}
		}

		return new Promise<T | null>((resolve, reject) => {
			this.discreteQueue.push({
				seq,
				epoch,
				barrierEpoch: this.barrierEpoch,
				priority: priority === "critical" ? "critical" : "normal",
				dependencyScope,
				operation: operation as () => Promise<unknown> | null,
				resolve: resolve as (v: unknown) => void,
				reject,
			});
			this.scheduleDrain();
		});
	}

	private enqueueInteractive<T>(
		key: string,
		seq: number,
		epoch: number,
		dependencyScope: string | undefined,
		operation: () => Promise<T> | null,
	): Promise<T | null> {
		const existing = this.interactiveSlots.get(key);
		if (!existing && this.interactiveSlots.size >= this.maxInteractiveSlots) {
			// Never silently evict another key's latest pending value: fail explicitly.
			this.stats.droppedOverflow += 1;
			return Promise.reject(
				new MailboxSaturatedError("interactive", this.maxInteractiveSlots),
			);
		}
		return new Promise<T | null>((resolve, reject) => {
			if (existing) {
				// Supersede obsolete pending value for the SAME key cleanly.
				this.stats.coalesced += 1;
				this.stats.superseded += 1;
				existing.resolve(null);
			}

			this.interactiveSlots.set(key, {
				key,
				seq,
				epoch,
				barrierEpoch: this.barrierEpoch,
				dependencyScope,
				operation: operation as () => Promise<unknown> | null,
				resolve: resolve as (v: unknown) => void,
				reject,
			});
			this.scheduleDrain();
		});
	}

	/**
	 * Advance context epoch (project switch / unmount). Cancels all pending
	 * interactive and normal items from prior epochs so they cannot run against
	 * the new project.
	 */
	advanceContextEpoch(): number {
		this.contextEpoch += 1;
		this.barrierEpoch += 1;

		for (const slot of this.interactiveSlots.values()) {
			this.stats.staleRejected += 1;
			slot.resolve(null);
		}
		this.interactiveSlots.clear();

		// Retain only critical items of the new epoch (none exist yet); resolve
		// stale pending normal/critical items from old epochs as null.
		const remaining: DiscreteEntry[] = [];
		for (const item of this.discreteQueue) {
			if (item.epoch === this.contextEpoch) {
				remaining.push(item);
			} else {
				this.stats.staleRejected += 1;
				item.resolve(null);
			}
		}
		this.discreteQueue.length = 0;
		this.discreteQueue.push(...remaining);
		return this.contextEpoch;
	}

	getContextEpoch(): number {
		return this.contextEpoch;
	}

	getStats(): CommandMailboxStats {
		const pendingCritical = this.discreteQueue.filter(
			(e) => e.priority === "critical",
		).length;
		return {
			...this.stats,
			pendingInteractive: this.interactiveSlots.size,
			pendingDiscrete: this.discreteQueue.length - pendingCritical,
			pendingCritical,
			inFlight: this.draining,
			contextEpoch: this.contextEpoch,
		};
	}

	private scheduleDrain(): void {
		if (this.draining || this.drainScheduled) return;
		this.drainScheduled = true;
		queueMicrotask(() => {
			this.drainScheduled = false;
			void this.drainLoop();
		});
	}

	private canInteractiveOvertake(slot: InteractiveSlot): boolean {
		for (const d of this.discreteQueue) {
			if (d.seq > slot.seq) continue;
			if (d.priority === "critical") {
				return false;
			}
			// Do not overtake an earlier structural command that has global scope
			// (undefined) or targets the same clip/dependency scope.
			if (
				d.dependencyScope === undefined ||
				slot.dependencyScope === undefined ||
				d.dependencyScope === slot.dependencyScope
			) {
				return false;
			}
		}
		return true;
	}

	private pickNext():
		| { kind: "discrete"; entry: DiscreteEntry }
		| { kind: "interactive"; entry: InteractiveSlot }
		| null {
		const head = this.discreteQueue[0];
		if (head && head.priority === "critical") {
			// If any P1 interactive slot belongs to an earlier barrier epoch than
			// THIS P0 head entry, flush it first to preserve exact ordering.
			const preBarrier = this.pickOldestInteractive(
				(slot) => slot.barrierEpoch < head.barrierEpoch && this.canInteractiveOvertake(slot),
			);
			if (preBarrier) {
				this.interactiveSlots.delete(preBarrier.key);
				return { kind: "interactive", entry: preBarrier };
			}
			this.discreteQueue.shift();
			return { kind: "discrete", entry: head };
		}

		// Interactive P1 takes priority over P2 normal commands ONLY when it has
		// no earlier P0 barrier or same-scope/global P2 dependency ahead of it.
		const nextInteractive = this.pickOldestInteractive((slot) =>
			this.canInteractiveOvertake(slot),
		);
		if (nextInteractive) {
			this.interactiveSlots.delete(nextInteractive.key);
			return { kind: "interactive", entry: nextInteractive };
		}

		if (this.discreteQueue.length > 0) {
			const entry = this.discreteQueue.shift()!;
			return { kind: "discrete", entry };
		}

		return null;
	}

	private pickOldestInteractive(
		predicate: (slot: InteractiveSlot) => boolean,
	): InteractiveSlot | null {
		let best: InteractiveSlot | null = null;
		for (const slot of this.interactiveSlots.values()) {
			if (!predicate(slot)) continue;
			if (!best || slot.seq < best.seq) {
				best = slot;
			}
		}
		return best;
	}

	private async drainLoop(): Promise<void> {
		if (this.draining) return;
		this.draining = true;
		try {
			while (true) {
				const next = this.pickNext();
				if (!next) break;
				const { entry } = next;
				if (entry.epoch !== this.contextEpoch) {
					this.stats.staleRejected += 1;
					entry.resolve(null);
					continue;
				}
				try {
					const pending = entry.operation();
					const value = pending === null ? null : await pending;
					if (entry.epoch !== this.contextEpoch) {
						this.stats.staleRejected += 1;
						entry.resolve(null);
					} else {
						this.stats.completed += 1;
						entry.resolve(value);
					}
				} catch (err) {
					if (entry.epoch !== this.contextEpoch) {
						this.stats.staleRejected += 1;
						entry.resolve(null);
					} else {
						entry.reject(err);
					}
				}
			}
		} finally {
			this.draining = false;
			if (this.interactiveSlots.size > 0 || this.discreteQueue.length > 0) {
				this.scheduleDrain();
			}
		}
	}
}

/**
 * Shared frame-aligned scheduler so multiple mounted parameter coalescers
 * (effect params, audio params, curve staging) share a single rAF tick rather
 * than registering N independent animation-frame callbacks per frame.
 */
export class UnifiedParamScheduler {
	private callbacks = new Map<number, () => void>();
	private nextHandle = 1;
	private frameHandle: number | null = null;
	private readonly scheduleImpl: (cb: () => void) => number;
	private readonly cancelImpl: (id: number) => void;

	constructor(options?: {
		schedule?: (cb: () => void) => number;
		cancel?: (id: number) => void;
	}) {
		this.scheduleImpl =
			options?.schedule ??
			((cb) =>
				typeof requestAnimationFrame === "function"
					? requestAnimationFrame(cb)
					: (setTimeout(cb, 16) as unknown as number));
		this.cancelImpl =
			options?.cancel ??
			((id) => {
				if (typeof cancelAnimationFrame === "function") {
					cancelAnimationFrame(id);
				} else {
					clearTimeout(id as unknown as ReturnType<typeof setTimeout>);
				}
			});
	}

	schedule(callback: () => void): number {
		const handle = this.nextHandle++;
		this.callbacks.set(handle, callback);
		if (this.frameHandle === null) {
			this.frameHandle = this.scheduleImpl(() => {
				this.frameHandle = null;
				const batch = [...this.callbacks.values()];
				this.callbacks.clear();
				for (const fn of batch) {
					fn();
				}
			});
		}
		return handle;
	}

	cancel(handle: number): void {
		this.callbacks.delete(handle);
		if (this.callbacks.size === 0 && this.frameHandle !== null) {
			this.cancelImpl(this.frameHandle);
			this.frameHandle = null;
		}
	}

	get pendingCallbackCount(): number {
		return this.callbacks.size;
	}
}

export const defaultUnifiedParamScheduler = new UnifiedParamScheduler();
