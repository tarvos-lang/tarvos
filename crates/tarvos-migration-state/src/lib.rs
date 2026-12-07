//! # tarvos-migration-state
//!
//! Persistent migration state system for Tarvos Universal.
//!
//! This crate provides migration manifest management, state persistence, and
//! rollback support. Migration state is stored as JSON files under
//! `.tarvos/migration-state/` within the project directory.
//!
//! Design principles:
//! - **Source integrity**: original source is never overwritten by default.
//! - **Explicit status**: every migration has a defined status with evidence requirements.
//! - **Rollback**: migrations can be rolled back to restore the original state.
//! - **Persistence**: state survives across compiler invocations.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use tarvos_language_registry::Language;

// ============================================================================
// Migration status
// ============================================================================

/// Explicit migration status with defined evidence requirements.
///
/// A successful compilation alone must never qualify as verified migration.
/// A passing test suite does not prove equivalence for all possible inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MigrationStatus {
    /// Migration fully verified with differential testing and behavioral equivalence evidence.
    Verified,
    /// Migration compatible for common cases, limitations documented.
    Compatible,
    /// Migration partially verified — some cases work, limitations documented.
    PartiallyVerified,
    /// Migration needs explicit user approval before proceeding.
    NeedsApproval,
    /// Migration blocked by a known technical limitation.
    Blocked,
    /// Migration verification failed.
    Failed,
}

impl MigrationStatus {
    /// Whether this status represents a completed, usable migration.
    pub fn is_usable(self) -> bool {
        matches!(
            self,
            MigrationStatus::Verified | MigrationStatus::Compatible
        )
    }

    /// Whether this status blocks migration entirely.
    pub fn is_blocking(self) -> bool {
        matches!(
            self,
            MigrationStatus::Blocked | MigrationStatus::Failed
        )
    }

    /// Whether explicit user approval is required.
    pub fn requires_approval(self) -> bool {
        matches!(self, MigrationStatus::NeedsApproval)
    }
}

impl std::fmt::Display for MigrationStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MigrationStatus::Verified => write!(f, "verified"),
            MigrationStatus::Compatible => write!(f, "compatible"),
            MigrationStatus::PartiallyVerified => write!(f, "partially_verified"),
            MigrationStatus::NeedsApproval => write!(f, "needs_approval"),
            MigrationStatus::Blocked => write!(f, "blocked"),
            MigrationStatus::Failed => write!(f, "failed"),
        }
    }
}

// ============================================================================
// Migration manifest
// ============================================================================

/// A complete migration manifest describing a source-to-target migration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationManifest {
    /// Unique identifier for this migration.
    pub id: String,
    /// Source project path.
    pub source_path: PathBuf,
    /// Target project path (generated separately, never overwrites source).
    pub target_path: Option<PathBuf>,
    /// Source language.
    pub source_language: Language,
    /// Target language.
    pub target_language: Language,
    /// Current migration status.
    pub status: MigrationStatus,
    /// Evidence supporting the current status.
    pub evidence: Vec<String>,
    /// Unsupported features detected during migration planning.
    pub unsupported_features: Vec<String>,
    /// File hashes for source integrity verification.
    pub source_hashes: HashMap<String, String>,
    /// Source-to-target file mapping.
    pub file_mapping: HashMap<String, String>,
    /// Timestamp when the manifest was created.
    pub created_at: String,
    /// Timestamp when the manifest was last updated.
    pub updated_at: String,
}

impl MigrationManifest {
    /// Create a new migration manifest.
    pub fn new(
        id: String,
        source_path: PathBuf,
        source_language: Language,
        target_language: Language,
    ) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            id,
            source_path,
            target_path: None,
            source_language,
            target_language,
            status: MigrationStatus::NeedsApproval,
            evidence: Vec::new(),
            unsupported_features: Vec::new(),
            source_hashes: HashMap::new(),
            file_mapping: HashMap::new(),
            created_at: now.clone(),
            updated_at: now,
        }
    }

    /// Update the migration status.
    pub fn set_status(&mut self, status: MigrationStatus) {
        self.status = status;
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Add evidence supporting the current status.
    pub fn add_evidence(&mut self, evidence: String) {
        self.evidence.push(evidence);
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Record a source-to-target file mapping.
    pub fn add_file_mapping(&mut self, source_file: String, target_file: String) {
        self.file_mapping.insert(source_file, target_file);
        self.updated_at = chrono::Utc::now().to_rfc3339();
    }

    /// Record a source file hash for integrity verification.
    pub fn add_source_hash(&mut self, file: String, hash: String) {
        self.source_hashes.insert(file, hash);
    }
}

// ============================================================================
// Migration state manager
// ============================================================================

/// Manages persistence of migration manifests to JSON files.
///
/// Manifests are stored under `.tarvos/migration-state/` within the project
/// directory. Each manifest is stored as a separate JSON file named by its
/// migration ID.
#[derive(Debug, Clone)]
pub struct MigrationStateManager {
    state_dir: PathBuf,
}

impl MigrationStateManager {
    /// Create a new state manager for the given project directory.
    pub fn new(project_dir: &Path) -> Self {
        let state_dir = project_dir.join(".tarvos").join("migration-state");
        Self { state_dir }
    }

    /// Get the state directory path.
    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    /// Ensure the state directory exists.
    pub fn ensure_dir(&self) -> anyhow::Result<()> {
        fs::create_dir_all(&self.state_dir)?;
        Ok(())
    }

    /// Get the path for a manifest file.
    fn manifest_path(&self, migration_id: &str) -> PathBuf {
        self.state_dir.join(format!("{}.json", migration_id))
    }

    /// Save a migration manifest to disk.
    pub fn save(&self, manifest: &MigrationManifest) -> anyhow::Result<()> {
        self.ensure_dir()?;
        let path = self.manifest_path(&manifest.id);
        let json = serde_json::to_string_pretty(manifest)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Load a migration manifest from disk.
    pub fn load(&self, migration_id: &str) -> anyhow::Result<Option<MigrationManifest>> {
        let path = self.manifest_path(migration_id);
        if !path.exists() {
            return Ok(None);
        }
        let json = fs::read_to_string(path)?;
        let manifest: MigrationManifest = serde_json::from_str(&json)?;
        Ok(Some(manifest))
    }

    /// List all migration IDs with saved manifests.
    pub fn list_migrations(&self) -> anyhow::Result<Vec<String>> {
        self.ensure_dir()?;
        let mut ids = Vec::new();
        for entry in fs::read_dir(&self.state_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().map_or(false, |e| e == "json") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    ids.push(stem.to_string());
                }
            }
        }
        ids.sort();
        Ok(ids)
    }

    /// Delete a migration manifest from disk.
    pub fn delete(&self, migration_id: &str) -> anyhow::Result<bool> {
        let path = self.manifest_path(migration_id);
        if path.exists() {
            fs::remove_file(path)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

// ============================================================================
// Rollback support
// ============================================================================

/// Result of a rollback operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackResult {
    /// Whether the rollback was successful.
    pub success: bool,
    /// Number of files restored.
    pub files_restored: usize,
    /// Any errors encountered during rollback.
    pub errors: Vec<String>,
}

impl RollbackResult {
    /// Create a successful rollback result.
    pub fn success(files_restored: usize) -> Self {
        Self {
            success: true,
            files_restored,
            errors: Vec::new(),
        }
    }

    /// Create a failed rollback result.
    pub fn failure(errors: Vec<String>) -> Self {
        Self {
            success: false,
            files_restored: 0,
            errors,
        }
    }
}

/// Rollback support for restoring source files after a migration.
///
/// Original source files are preserved separately from generated target files,
/// enabling rollback to the pre-migration state.
#[derive(Debug, Clone)]
pub struct RollbackManager {
    source_backup_dir: PathBuf,
}

impl RollbackManager {
    /// Create a new rollback manager.
    pub fn new(project_dir: &Path) -> Self {
        let source_backup_dir = project_dir.join(".tarvos").join("source-backup");
        Self {
            source_backup_dir,
        }
    }

    /// Get the source backup directory path.
    pub fn backup_dir(&self) -> &Path {
        &self.source_backup_dir
    }

    /// Backup a source file before migration.
    pub fn backup_file(&self, source_path: &Path) -> anyhow::Result<PathBuf> {
        fs::create_dir_all(&self.source_backup_dir)?;
        let file_name = source_path
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("invalid source path"))?;
        let backup_path = self.source_backup_dir.join(file_name);
        fs::copy(source_path, &backup_path)?;
        Ok(backup_path)
    }

    /// Restore a source file from backup.
    pub fn restore_file(&self, source_path: &Path) -> anyhow::Result<bool> {
        let file_name = source_path
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("invalid source path"))?;
        let backup_path = self.source_backup_dir.join(file_name);
        if backup_path.exists() {
            fs::copy(&backup_path, source_path)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Roll back all backed-up source files.
    pub fn rollback_all(&self, source_files: &[PathBuf]) -> RollbackResult {
        let mut restored = 0usize;
        let mut errors = Vec::new();

        for source_file in source_files {
            match self.restore_file(source_file) {
                Ok(true) => restored += 1,
                Ok(false) => errors.push(format!(
                    "no backup found for {}",
                    source_file.display()
                )),
                Err(e) => errors.push(format!(
                    "failed to restore {}: {}",
                    source_file.display(),
                    e
                )),
            }
        }

        if errors.is_empty() {
            RollbackResult::success(restored)
        } else {
            RollbackResult::failure(errors)
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn migration_status_display() {
        assert_eq!(MigrationStatus::Verified.to_string(), "verified");
        assert_eq!(MigrationStatus::Compatible.to_string(), "compatible");
        assert_eq!(
            MigrationStatus::PartiallyVerified.to_string(),
            "partially_verified"
        );
        assert_eq!(MigrationStatus::NeedsApproval.to_string(), "needs_approval");
        assert_eq!(MigrationStatus::Blocked.to_string(), "blocked");
        assert_eq!(MigrationStatus::Failed.to_string(), "failed");
    }

    #[test]
    fn migration_status_flags() {
        assert!(MigrationStatus::Verified.is_usable());
        assert!(MigrationStatus::Compatible.is_usable());
        assert!(!MigrationStatus::PartiallyVerified.is_usable());
        assert!(!MigrationStatus::NeedsApproval.is_usable());
        assert!(!MigrationStatus::Blocked.is_usable());
        assert!(!MigrationStatus::Failed.is_usable());

        assert!(MigrationStatus::Blocked.is_blocking());
        assert!(MigrationStatus::Failed.is_blocking());
        assert!(!MigrationStatus::Verified.is_blocking());
        assert!(!MigrationStatus::Compatible.is_blocking());

        assert!(MigrationStatus::NeedsApproval.requires_approval());
        assert!(!MigrationStatus::Verified.requires_approval());
    }

    #[test]
    fn migration_manifest_new() {
        let manifest = MigrationManifest::new(
            "mig-001".to_string(),
            PathBuf::from("/tmp/source"),
            Language::Python,
            Language::Go,
        );
        assert_eq!(manifest.id, "mig-001");
        assert_eq!(manifest.source_path, PathBuf::from("/tmp/source"));
        assert_eq!(manifest.source_language, Language::Python);
        assert_eq!(manifest.target_language, Language::Go);
        assert_eq!(manifest.status, MigrationStatus::NeedsApproval);
        assert!(manifest.target_path.is_none());
        assert!(manifest.evidence.is_empty());
        assert!(!manifest.created_at.is_empty());
        assert!(!manifest.updated_at.is_empty());
    }

    #[test]
    fn migration_manifest_set_status() {
        let mut manifest = MigrationManifest::new(
            "mig-002".to_string(),
            PathBuf::from("/tmp/source"),
            Language::Python,
            Language::Go,
        );
        manifest.set_status(MigrationStatus::Verified);
        assert_eq!(manifest.status, MigrationStatus::Verified);
        manifest.add_evidence("All differential tests passed".to_string());
        assert_eq!(manifest.evidence.len(), 1);
        assert_eq!(manifest.evidence[0], "All differential tests passed");
    }

    #[test]
    fn migration_manifest_file_mapping() {
        let mut manifest = MigrationManifest::new(
            "mig-003".to_string(),
            PathBuf::from("/tmp/source"),
            Language::Python,
            Language::Go,
        );
        manifest.add_file_mapping("src/main.py".to_string(), "src/main.go".to_string());
        manifest.add_source_hash("src/main.py".to_string(), "abc123".to_string());
        assert_eq!(
            manifest.file_mapping.get("src/main.py"),
            Some(&"src/main.go".to_string())
        );
        assert_eq!(
            manifest.source_hashes.get("src/main.py"),
            Some(&"abc123".to_string())
        );
    }

    #[test]
    fn state_manager_save_load() {
        let temp_dir = std::env::temp_dir().join("tarvos_test_state");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let manager = MigrationStateManager::new(&temp_dir);
        let mut manifest = MigrationManifest::new(
            "mig-004".to_string(),
            PathBuf::from("/tmp/source"),
            Language::Python,
            Language::Go,
        );
        manifest.set_status(MigrationStatus::Compatible);

        manager.save(&manifest).unwrap();

        let loaded = manager.load("mig-004").unwrap().unwrap();
        assert_eq!(loaded.id, "mig-004");
        assert_eq!(loaded.status, MigrationStatus::Compatible);

        let ids = manager.list_migrations().unwrap();
        assert_eq!(ids, vec!["mig-004".to_string()]);

        manager.delete("mig-004").unwrap();
        assert!(manager.load("mig-004").unwrap().is_none());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn rollback_result_success_failure() {
        let success = RollbackResult::success(5);
        assert!(success.success);
        assert_eq!(success.files_restored, 5);
        assert!(success.errors.is_empty());

        let failure = RollbackResult::failure(vec!["err1".to_string()]);
        assert!(!failure.success);
        assert_eq!(failure.files_restored, 0);
        assert_eq!(failure.errors.len(), 1);
    }

    #[test]
    fn rollback_manager_backup_restore() {
        let temp_dir = std::env::temp_dir().join("tarvos_test_rollback");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let manager = RollbackManager::new(&temp_dir);

        // Create a source file
        let source_file = temp_dir.join("hello.py");
        std::fs::write(&source_file, "print('hello')").unwrap();

        // Backup and restore
        let backup_path = manager.backup_file(&source_file).unwrap();
        assert!(backup_path.exists());

        // Modify the source file
        std::fs::write(&source_file, "print('modified')").unwrap();

        // Restore from backup
        let restored = manager.restore_file(&source_file).unwrap();
        assert!(restored);
        let content = std::fs::read_to_string(&source_file).unwrap();
        assert_eq!(content, "print('hello')");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn rollback_manager_rollback_all() {
        let temp_dir = std::env::temp_dir().join("tarvos_test_rollback_all");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let manager = RollbackManager::new(&temp_dir);

        let file1 = temp_dir.join("a.py");
        let file2 = temp_dir.join("b.py");
        std::fs::write(&file1, "a").unwrap();
        std::fs::write(&file2, "b").unwrap();

        manager.backup_file(&file1).unwrap();
        manager.backup_file(&file2).unwrap();

        // Modify files
        std::fs::write(&file1, "modified_a").unwrap();
        std::fs::write(&file2, "modified_b").unwrap();

        let result = manager.rollback_all(&[file1.clone(), file2.clone()]);
        assert!(result.success);
        assert_eq!(result.files_restored, 2);
        assert!(result.errors.is_empty());

        assert_eq!(std::fs::read_to_string(&file1).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(&file2).unwrap(), "b");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
