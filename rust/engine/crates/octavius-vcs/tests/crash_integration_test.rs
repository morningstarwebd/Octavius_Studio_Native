//! Phase 0-3 Crash-Safe Operations Integration Test Suite.
//!
//! Validates:
//! - Immutable TransactionIntent (never rewritten)
//! - Append-only TransactionEvent journal (.events.jsonl)
//! - Derived TransactionView = fold(events, over intent)
//! - Staging object SHA-256 verification and atomic working file swap
//! - Deterministic crash recovery matrix (Step 0 compensation, Step 1 generation checks)
//! - CompensatingRollback at generation + 1 (never rewinding generation)
//! - Same-process post-publication resolution: Complete, Compensate, or RecoveryRequired
//! - OS-level repository lock and dirty tree protection

mod crash;
