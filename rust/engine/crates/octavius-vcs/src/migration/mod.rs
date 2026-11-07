//! VCS repository migration subsystem conforming to §10.1, §10.3, §15.14, and Runbook F.

pub mod recovery;
pub mod v1_to_v2;

pub use recovery::{
    has_active_migration, recover_interrupted_migration, MigrationActiveMarker,
    MigrationRecoveryOutcome, CRASH_ENV_VAR, MIGRATION_ACTIVE_FILE,
};
pub use v1_to_v2::{migrate_v1_to_v2, MigrationReport};
