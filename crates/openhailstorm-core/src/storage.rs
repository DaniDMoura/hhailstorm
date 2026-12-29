//! Synchronous, atomic XDG JSON persistence for Profiles, Macro Library, and app state.
//!
//! Layout (`ADR-0003`):
//! - `<root>/state.json`
//! - `<root>/macros.json`
//! - `<root>/profiles/<uuid>.json`

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, de};
use thiserror::Error;
use uuid::Uuid;

use crate::bundle::{
    BundleImportError, BundleImportReport, ProfileBundle, build_profile_bundle,
    parse_and_validate_bundle, prepare_bundle_import,
};
use crate::domain::{
    LastApplied, Locale, Macro, MacroError, MacroEvent, MacroLibrary, PlaybackMode, Profile,
};

pub const SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_PROFILE_NAME: &str = "Padrão";

/// Non-fatal startup recovery warning surfaced by `ProfileStore::open`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageWarning {
    Migrated {
        path: PathBuf,
        from_version: u32,
        to_version: u32,
        backup_path: PathBuf,
    },
    UnsupportedSchemaVersion {
        path: PathBuf,
        found: u32,
        supported: u32,
    },
    QuarantinedCorruptFile {
        path: PathBuf,
        quarantine_path: PathBuf,
        reason: String,
    },
    RepairedActiveProfile {
        missing_id: Uuid,
        fallback_id: Uuid,
    },
    RepairedDanglingMacroRefs {
        profile_id: Uuid,
        profile_name: String,
        reverted_count: usize,
    },
}

impl fmt::Display for StorageWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Migrated {
                path,
                from_version,
                to_version,
                backup_path,
            } => write!(
                f,
                "Migrated {} from schema v{from_version} to v{to_version} (backup saved to {})",
                file_label(path),
                file_label(backup_path)
            ),
            Self::UnsupportedSchemaVersion {
                path,
                found,
                supported,
            } => write!(
                f,
                "Skipped {} with unsupported schema v{found} (supported: v{supported})",
                file_label(path)
            ),
            Self::QuarantinedCorruptFile {
                path,
                quarantine_path,
                ..
            } => write!(
                f,
                "Quarantined corrupt {} to {}",
                file_label(path),
                file_label(quarantine_path)
            ),
            Self::RepairedActiveProfile { .. } => {
                write!(
                    f,
                    "Active profile was missing; fell back to first available profile"
                )
            }
            Self::RepairedDanglingMacroRefs {
                profile_name,
                reverted_count,
                ..
            } => write!(
                f,
                "Reverted {reverted_count} dangling Macro reference(s) in profile '{profile_name}' to Default"
            ),
        }
    }
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .map_or_else(|| path.display().to_string(), ToString::to_string)
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("JSON parse error in {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("unsupported schema_version {found} in {path} (supported: {SCHEMA_VERSION})")]
    UnsupportedSchemaVersion { path: PathBuf, found: u32 },
    #[error("invalid Macro: {0}")]
    InvalidMacro(#[from] MacroError),
    #[error("Profile name cannot be empty")]
    EmptyProfileName,
    #[error("Profile {0} was not found")]
    ProfileNotFound(Uuid),
    #[error("cannot delete the last remaining Profile")]
    CannotDeleteLastProfile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppState {
    pub schema_version: u32,
    pub active_profile_id: Uuid,
    pub profile_order: Vec<Uuid>,
    #[serde(default = "default_live_preview")]
    pub live_preview_enabled: bool,
    #[serde(default)]
    pub locale: Option<Locale>,
    #[serde(default)]
    pub last_applied: Option<LastApplied>,
}

const fn default_live_preview() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct SchemaHeader {
    schema_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileFile {
    schema_version: u32,
    #[serde(flatten)]
    profile: Profile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredMacro {
    name: String,
    playback_mode: PlaybackMode,
    events: Vec<MacroEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct MacrosFile {
    schema_version: u32,
    macros: BTreeMap<Uuid, StoredMacro>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMacrosFile {
    schema_version: u32,
    macros: BTreeMap<Uuid, StoredMacro>,
}

impl<'de> Deserialize<'de> for MacrosFile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawMacrosFile::deserialize(deserializer)?;
        for (&id, entry) in &raw.macros {
            let m = Macro {
                id,
                name: entry.name.clone(),
                playback_mode: entry.playback_mode,
                events: entry.events.clone(),
            };
            m.validate().map_err(de::Error::custom)?;
        }
        Ok(Self {
            schema_version: raw.schema_version,
            macros: raw.macros,
        })
    }
}

/// Concrete host-side configuration store rooted at `$XDG_CONFIG_HOME/openhailstorm/`.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    root: PathBuf,
    state: AppState,
    profiles: Vec<Profile>,
    macros: MacroLibrary,
    warnings: Vec<StorageWarning>,
}

impl ProfileStore {
    /// Resolves the canonical XDG configuration directory (`$XDG_CONFIG_HOME/openhailstorm`
    /// or `$HOME/.config/openhailstorm`).
    pub fn default_config_dir() -> PathBuf {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return PathBuf::from(xdg).join("openhailstorm");
        }
        if let Some(home) = std::env::var_os("HOME")
            && !home.is_empty()
        {
            return PathBuf::from(home).join(".config").join("openhailstorm");
        }
        PathBuf::from(".config").join("openhailstorm")
    }

    /// Opens an existing store with resilient recovery or seeds `"Padrão"` against an empty directory.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let root = root.into();
        let profiles_dir = root.join("profiles");
        fs::create_dir_all(&profiles_dir).map_err(|source| StorageError::Io {
            path: profiles_dir.clone(),
            source,
        })?;

        let state_path = root.join("state.json");
        let macros_path = root.join("macros.json");

        let mut profile_paths: Vec<PathBuf> = Vec::new();
        for entry in fs::read_dir(&profiles_dir).map_err(|source| StorageError::Io {
            path: profiles_dir.clone(),
            source,
        })? {
            let entry = entry.map_err(|source| StorageError::Io {
                path: profiles_dir.clone(),
                source,
            })?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                profile_paths.push(path);
            }
        }
        profile_paths.sort();

        if !state_path.exists() && !macros_path.exists() && profile_paths.is_empty() {
            return Self::seed_fresh(root);
        }

        // Pre-check top-level schema versions before any side-effecting migration/quarantine
        // so fatal UnsupportedSchemaVersion errors never partially mutate disk state.
        ensure_not_newer_schema(&state_path)?;
        ensure_not_newer_schema(&macros_path)?;

        let mut warnings = Vec::new();
        let (state_loaded, mut state_needs_save) = load_state_file(&state_path, &mut warnings)?;
        let macros = load_macros_file(&macros_path, &mut warnings)?;
        let mut loaded_by_id = load_profile_files(&profile_paths, &mut warnings)?;

        let mut ordered = Vec::new();
        if let Some(ref state) = state_loaded {
            for id in &state.profile_order {
                if let Some(profile) = loaded_by_id.remove(id) {
                    ordered.push(profile);
                }
            }
        }
        let mut remaining: Vec<Profile> = loaded_by_id.into_values().collect();
        remaining.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        ordered.extend(remaining);

        // Repair dangling macro_id references across loaded profiles.
        for profile in &mut ordered {
            let reverted = profile.layers.remove_dangling_macro_references(&macros);
            if reverted > 0 {
                write_profile_file_at(&root, profile)?;
                warnings.push(StorageWarning::RepairedDanglingMacroRefs {
                    profile_id: profile.id,
                    profile_name: profile.name.clone(),
                    reverted_count: reverted,
                });
            }
        }

        if ordered.is_empty() {
            let seeded = Profile::factory_default(DEFAULT_PROFILE_NAME);
            write_profile_file_at(&root, &seeded)?;
            ordered.push(seeded);
            state_needs_save = true;
        }

        let expected_order: Vec<Uuid> = ordered.iter().map(|p| p.id).collect();
        let state = match state_loaded {
            Some(mut state) => {
                if !ordered.iter().any(|p| p.id == state.active_profile_id) {
                    let missing_id = state.active_profile_id;
                    state.active_profile_id = ordered[0].id;
                    warnings.push(StorageWarning::RepairedActiveProfile {
                        missing_id,
                        fallback_id: state.active_profile_id,
                    });
                    state_needs_save = true;
                }
                if state.profile_order != expected_order {
                    state.profile_order = expected_order;
                    state_needs_save = true;
                }
                state
            }
            None => {
                state_needs_save = true;
                AppState {
                    schema_version: SCHEMA_VERSION,
                    active_profile_id: ordered[0].id,
                    profile_order: expected_order,
                    live_preview_enabled: true,
                    locale: None,
                    last_applied: None,
                }
            }
        };

        let store = Self {
            root,
            state,
            profiles: ordered,
            macros,
            warnings,
        };

        if state_needs_save {
            store.save_state()?;
        }

        Ok(store)
    }

    fn seed_fresh(root: PathBuf) -> Result<Self, StorageError> {
        let default_profile = Profile::factory_default(DEFAULT_PROFILE_NAME);
        let state = AppState {
            schema_version: SCHEMA_VERSION,
            active_profile_id: default_profile.id,
            profile_order: vec![default_profile.id],
            live_preview_enabled: true,
            locale: None,
            last_applied: None,
        };
        let macros = MacroLibrary::default();

        let store = Self {
            root,
            state,
            profiles: vec![default_profile.clone()],
            macros,
            warnings: Vec::new(),
        };

        store.write_profile_file(&default_profile)?;
        store.write_macros_file()?;
        store.save_state()?;

        Ok(store)
    }

    pub fn warnings(&self) -> &[StorageWarning] {
        &self.warnings
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn macros(&self) -> &MacroLibrary {
        &self.macros
    }

    pub fn active_profile(&self) -> &Profile {
        self.profiles
            .iter()
            .find(|p| p.id == self.state.active_profile_id)
            .unwrap_or(&self.profiles[0])
    }

    pub fn profile(&self, id: Uuid) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Sets `active_profile_id` and persists `state.json` atomically.
    pub fn set_active_profile(&mut self, id: Uuid) -> Result<&Profile, StorageError> {
        if !self.profiles.iter().any(|p| p.id == id) {
            return Err(StorageError::ProfileNotFound(id));
        }
        let mut next_state = self.state.clone();
        next_state.active_profile_id = id;
        self.write_state(&next_state)?;
        self.state = next_state;
        Ok(self.active_profile())
    }

    /// Creates a new factory-baseline Profile, writes its file, appends it to `profile_order`,
    /// and persists `state.json`.
    pub fn create_profile(&mut self, name: impl Into<String>) -> Result<Profile, StorageError> {
        let trimmed = name.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(StorageError::EmptyProfileName);
        }
        let profile = Profile::factory_default(trimmed);
        self.write_profile_file(&profile)?;

        let mut next_state = self.state.clone();
        next_state.profile_order.push(profile.id);
        self.write_state(&next_state)?;

        self.state = next_state;
        self.profiles.push(profile.clone());
        Ok(profile)
    }

    /// Renames an existing Profile and persists its file atomically.
    pub fn rename_profile(
        &mut self,
        id: Uuid,
        new_name: impl Into<String>,
    ) -> Result<Profile, StorageError> {
        let trimmed = new_name.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(StorageError::EmptyProfileName);
        }
        let idx = self
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or(StorageError::ProfileNotFound(id))?;

        let mut updated = self.profiles[idx].clone();
        updated.name = trimmed;
        self.write_profile_file(&updated)?;
        self.profiles[idx] = updated.clone();
        Ok(updated)
    }

    /// Duplicates an existing Profile with a fresh UUID, inserting it right after the source
    /// in `profile_order` and persisting both the new Profile file and `state.json`.
    pub fn duplicate_profile(
        &mut self,
        source_id: Uuid,
        copy_name: impl Into<String>,
    ) -> Result<Profile, StorageError> {
        let trimmed = copy_name.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(StorageError::EmptyProfileName);
        }
        let src_idx = self
            .profiles
            .iter()
            .position(|p| p.id == source_id)
            .ok_or(StorageError::ProfileNotFound(source_id))?;

        let mut copy = self.profiles[src_idx].clone();
        copy.id = Uuid::new_v4();
        copy.name = trimmed;
        self.write_profile_file(&copy)?;

        let insert_idx = src_idx + 1;
        let mut next_profiles = self.profiles.clone();
        next_profiles.insert(insert_idx, copy.clone());

        let mut next_state = self.state.clone();
        next_state.profile_order = next_profiles.iter().map(|p| p.id).collect();
        self.write_state(&next_state)?;

        self.profiles = next_profiles;
        self.state = next_state;
        Ok(copy)
    }

    /// Moves a Profile one position earlier in `profile_order` and persists `state.json`.
    pub fn move_profile_up(&mut self, id: Uuid) -> Result<bool, StorageError> {
        let idx = self
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or(StorageError::ProfileNotFound(id))?;
        if idx == 0 {
            return Ok(false);
        }
        self.swap_profile_order(idx - 1, idx)?;
        Ok(true)
    }

    /// Moves a Profile one position later in `profile_order` and persists `state.json`.
    pub fn move_profile_down(&mut self, id: Uuid) -> Result<bool, StorageError> {
        let idx = self
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or(StorageError::ProfileNotFound(id))?;
        if idx + 1 >= self.profiles.len() {
            return Ok(false);
        }
        self.swap_profile_order(idx, idx + 1)?;
        Ok(true)
    }

    fn swap_profile_order(&mut self, a: usize, b: usize) -> Result<(), StorageError> {
        let mut next_order: Vec<Uuid> = self.profiles.iter().map(|p| p.id).collect();
        next_order.swap(a, b);
        let mut next_state = self.state.clone();
        next_state.profile_order = next_order;
        self.write_state(&next_state)?;
        self.profiles.swap(a, b);
        self.state = next_state;
        Ok(())
    }

    /// Deletes a Profile unless it is the last remaining one, updating `state.json` atomically
    /// before removing `profiles/<uuid>.json`. Returns the resulting `active_profile_id`.
    pub fn delete_profile(&mut self, id: Uuid) -> Result<Uuid, StorageError> {
        if self.profiles.len() <= 1 {
            return Err(StorageError::CannotDeleteLastProfile);
        }
        let idx = self
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or(StorageError::ProfileNotFound(id))?;

        let mut next_profiles = self.profiles.clone();
        next_profiles.remove(idx);

        let next_active = if self.state.active_profile_id == id {
            let fallback_idx = idx.saturating_sub(1).min(next_profiles.len() - 1);
            next_profiles[fallback_idx].id
        } else {
            self.state.active_profile_id
        };

        let mut next_state = self.state.clone();
        next_state.active_profile_id = next_active;
        next_state.profile_order = next_profiles.iter().map(|p| p.id).collect();
        self.write_state(&next_state)?;

        let profile_path = self.root.join("profiles").join(format!("{id}.json"));
        match fs::remove_file(&profile_path) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(StorageError::Io {
                    path: profile_path,
                    source,
                });
            }
        }

        self.profiles = next_profiles;
        self.state = next_state;
        Ok(next_active)
    }

    /// Persists a Profile atomically (temp file + `fsync` + `rename`).
    pub fn save_profile(&mut self, profile: &Profile) -> Result<(), StorageError> {
        self.write_profile_file(profile)?;
        if let Some(existing) = self.profiles.iter_mut().find(|p| p.id == profile.id) {
            *existing = profile.clone();
        } else {
            self.profiles.push(profile.clone());
            self.state.profile_order.push(profile.id);
            self.save_state()?;
        }
        Ok(())
    }

    /// Persists a validated Macro atomically into `macros.json`.
    pub fn save_macro(&mut self, mut macro_def: Macro) -> Result<(), StorageError> {
        macro_def.normalize_delays();
        macro_def.validate()?;
        let mut next = self.macros.clone();
        next.insert(macro_def);
        self.write_macros_library(&next)?;
        self.macros = next;
        Ok(())
    }

    /// Returns all persisted Profiles whose Base Layer or FN Layer references `macro_id`.
    pub fn profiles_referencing_macro(&self, macro_id: Uuid) -> Vec<&Profile> {
        self.profiles
            .iter()
            .filter(|profile| profile.layers.references_macro(macro_id))
            .collect()
    }

    /// Deletes a Macro from `macros.json` and atomically reverts all Key Bindings referencing it
    /// to `KeyBinding::Default` across every affected Profile file on disk.
    ///
    /// Returns the UUIDs of all persisted Profiles whose files were updated.
    pub fn delete_macro(&mut self, macro_id: Uuid) -> Result<Vec<Uuid>, StorageError> {
        let mut updated_profiles: Vec<(usize, Profile)> = Vec::new();
        for (idx, profile) in self.profiles.iter().enumerate() {
            if profile.layers.references_macro(macro_id) {
                let mut cleaned = profile.clone();
                cleaned.layers.remove_macro_references(macro_id);
                updated_profiles.push((idx, cleaned));
            }
        }

        // Write cleaned Profile files first so a partial I/O failure never leaves dangling Macro refs.
        for (_, cleaned) in &updated_profiles {
            self.write_profile_file(cleaned)?;
        }

        let mut next_macros = self.macros.clone();
        next_macros.remove(macro_id);
        self.write_macros_library(&next_macros)?;

        let affected_ids: Vec<Uuid> = updated_profiles.iter().map(|(_, p)| p.id).collect();
        for (idx, cleaned) in updated_profiles {
            self.profiles[idx] = cleaned;
        }
        self.macros = next_macros;
        Ok(affected_ids)
    }

    pub fn set_locale(&mut self, locale: Option<Locale>) -> Result<(), StorageError> {
        let prev = self.state.locale;
        self.state.locale = locale;
        if let Err(err) = self.save_state() {
            self.state.locale = prev;
            return Err(err);
        }
        Ok(())
    }

    pub fn set_live_preview_enabled(&mut self, enabled: bool) -> Result<(), StorageError> {
        let prev = self.state.live_preview_enabled;
        self.state.live_preview_enabled = enabled;
        if let Err(err) = self.save_state() {
            self.state.live_preview_enabled = prev;
            return Err(err);
        }
        Ok(())
    }

    pub fn record_applied(
        &mut self,
        profile_id: Uuid,
        applied_at: String,
    ) -> Result<(), StorageError> {
        self.state.last_applied = Some(LastApplied {
            profile_id,
            applied_at,
        });
        self.save_state()
    }

    /// Exports a persisted Profile and only its referenced Macros as a pretty-printed
    /// self-contained `.openhailstorm.json` Profile Bundle.
    pub fn export_profile_bundle(
        &self,
        profile_id: Uuid,
        path: &Path,
        app_version: &str,
    ) -> Result<ProfileBundle, StorageError> {
        let profile = self
            .profile(profile_id)
            .ok_or(StorageError::ProfileNotFound(profile_id))?;
        let bundle = build_profile_bundle(profile, &self.macros, app_version, utc_iso8601_now())?;
        write_json_atomic(path, &bundle)?;
        Ok(bundle)
    }

    /// Validates and non-destructively imports a self-contained Profile Bundle,
    /// leaving host storage untouched if any validation issue is detected.
    pub fn import_profile_bundle(
        &mut self,
        path: &Path,
        imported_suffix: &str,
    ) -> Result<BundleImportReport, BundleImportError> {
        let raw = fs::read_to_string(path).map_err(|source| BundleImportError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let bundle = parse_and_validate_bundle(&raw)?;
        let prepared = prepare_bundle_import(bundle, &self.profiles, &self.macros, imported_suffix);

        let mut next_state = self.state.clone();
        next_state.profile_order.push(prepared.profile.id);

        // Crash-safe write order: macros.json -> profiles/<new_uuid>.json -> state.json
        if prepared.macros_changed {
            self.write_macros_library(&prepared.next_macros)?;
        }
        self.write_profile_file(&prepared.profile)?;
        self.write_state(&next_state)?;

        self.macros = prepared.next_macros;
        self.profiles.push(prepared.profile.clone());
        self.state = next_state;

        Ok(BundleImportReport {
            profile: prepared.profile,
            reused_macros: prepared.reused_macros,
            created_macros: prepared.created_macros,
        })
    }

    pub fn save_state(&self) -> Result<(), StorageError> {
        self.write_state(&self.state)
    }

    fn write_state(&self, state: &AppState) -> Result<(), StorageError> {
        write_json_atomic(&self.root.join("state.json"), state)
    }

    fn write_profile_file(&self, profile: &Profile) -> Result<(), StorageError> {
        write_profile_file_at(&self.root, profile)
    }

    fn write_macros_file(&self) -> Result<(), StorageError> {
        self.write_macros_library(&self.macros)
    }

    fn write_macros_library(&self, library: &MacroLibrary) -> Result<(), StorageError> {
        let path = self.root.join("macros.json");
        let macros = library
            .0
            .iter()
            .map(|(&id, m)| {
                (
                    id,
                    StoredMacro {
                        name: m.name.clone(),
                        playback_mode: m.playback_mode,
                        events: m.events.clone(),
                    },
                )
            })
            .collect();
        let wrapped = MacrosFile {
            schema_version: SCHEMA_VERSION,
            macros,
        };
        write_json_atomic(&path, &wrapped)
    }
}

fn ensure_not_newer_schema(path: &Path) -> Result<(), StorageError> {
    if !path.exists() {
        return Ok(());
    }
    let raw = fs::read_to_string(path).map_err(|source| StorageError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if let Ok(header) = serde_json::from_str::<SchemaHeader>(&raw)
        && header.schema_version > SCHEMA_VERSION
    {
        return Err(StorageError::UnsupportedSchemaVersion {
            path: path.to_path_buf(),
            found: header.schema_version,
        });
    }
    Ok(())
}

fn load_state_file(
    state_path: &Path,
    warnings: &mut Vec<StorageWarning>,
) -> Result<(Option<AppState>, bool), StorageError> {
    if !state_path.exists() {
        return Ok((None, true));
    }
    match load_versioned_file::<AppState>(state_path)? {
        LoadedFile::Ok { value, migrated } => {
            if let Some(w) = migrated {
                warnings.push(w);
            }
            Ok((Some(value), false))
        }
        LoadedFile::UnsupportedNewer { found } => Err(StorageError::UnsupportedSchemaVersion {
            path: state_path.to_path_buf(),
            found,
        }),
        LoadedFile::Corrupt { reason } => {
            let quarantine_path = quarantine_file(state_path)?;
            warnings.push(StorageWarning::QuarantinedCorruptFile {
                path: state_path.to_path_buf(),
                quarantine_path,
                reason,
            });
            Ok((None, true))
        }
    }
}

fn write_empty_macros_file(macros_path: &Path) -> Result<(), StorageError> {
    let empty = MacrosFile {
        schema_version: SCHEMA_VERSION,
        macros: BTreeMap::new(),
    };
    write_json_atomic(macros_path, &empty)
}

fn load_macros_file(
    macros_path: &Path,
    warnings: &mut Vec<StorageWarning>,
) -> Result<MacroLibrary, StorageError> {
    if !macros_path.exists() {
        write_empty_macros_file(macros_path)?;
        return Ok(MacroLibrary::default());
    }
    match load_versioned_file::<MacrosFile>(macros_path)? {
        LoadedFile::Ok { value, migrated } => {
            if let Some(w) = migrated {
                warnings.push(w);
            }
            let mut library = MacroLibrary::default();
            for (id, entry) in value.macros {
                library.insert(Macro {
                    id,
                    name: entry.name,
                    playback_mode: entry.playback_mode,
                    events: entry.events,
                });
            }
            Ok(library)
        }
        LoadedFile::UnsupportedNewer { found } => Err(StorageError::UnsupportedSchemaVersion {
            path: macros_path.to_path_buf(),
            found,
        }),
        LoadedFile::Corrupt { reason } => {
            let quarantine_path = quarantine_file(macros_path)?;
            warnings.push(StorageWarning::QuarantinedCorruptFile {
                path: macros_path.to_path_buf(),
                quarantine_path,
                reason,
            });
            write_empty_macros_file(macros_path)?;
            Ok(MacroLibrary::default())
        }
    }
}

fn load_profile_files(
    profile_paths: &[PathBuf],
    warnings: &mut Vec<StorageWarning>,
) -> Result<HashMap<Uuid, Profile>, StorageError> {
    let mut loaded_by_id = HashMap::new();
    for path in profile_paths {
        match load_versioned_file::<ProfileFile>(path)? {
            LoadedFile::Ok { value, migrated } => {
                if let Some(w) = migrated {
                    warnings.push(w);
                }
                loaded_by_id.insert(value.profile.id, value.profile);
            }
            LoadedFile::UnsupportedNewer { found } => {
                warnings.push(StorageWarning::UnsupportedSchemaVersion {
                    path: path.clone(),
                    found,
                    supported: SCHEMA_VERSION,
                });
            }
            LoadedFile::Corrupt { reason } => {
                let quarantine_path = quarantine_file(path)?;
                warnings.push(StorageWarning::QuarantinedCorruptFile {
                    path: path.clone(),
                    quarantine_path,
                    reason,
                });
            }
        }
    }
    Ok(loaded_by_id)
}

fn write_profile_file_at(root: &Path, profile: &Profile) -> Result<(), StorageError> {
    let path = root.join("profiles").join(format!("{}.json", profile.id));
    let wrapped = ProfileFile {
        schema_version: SCHEMA_VERSION,
        profile: profile.clone(),
    };
    write_json_atomic(&path, &wrapped)
}

enum LoadedFile<T> {
    Ok {
        value: T,
        migrated: Option<StorageWarning>,
    },
    UnsupportedNewer {
        found: u32,
    },
    Corrupt {
        reason: String,
    },
}

/// Checks `schema_version` before strict `deny_unknown_fields` deserialization:
/// - `found > SCHEMA_VERSION` -> `UnsupportedNewer` (never clobbered)
/// - `found < SCHEMA_VERSION` -> backs up to `<filename>.v<N>.bak` and migrates atomically
/// - malformed JSON or failed validation -> `Corrupt` (caller quarantines)
fn load_versioned_file<T: Serialize + for<'de> Deserialize<'de>>(
    path: &Path,
) -> Result<LoadedFile<T>, StorageError> {
    let raw = fs::read_to_string(path).map_err(|source| StorageError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let header: SchemaHeader = match serde_json::from_str(&raw) {
        Ok(h) => h,
        Err(err) => {
            return Ok(LoadedFile::Corrupt {
                reason: err.to_string(),
            });
        }
    };

    if header.schema_version > SCHEMA_VERSION {
        return Ok(LoadedFile::UnsupportedNewer {
            found: header.schema_version,
        });
    }

    if header.schema_version < SCHEMA_VERSION {
        let mut json_val: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(err) => {
                return Ok(LoadedFile::Corrupt {
                    reason: err.to_string(),
                });
            }
        };
        if let Some(obj) = json_val.as_object_mut() {
            obj.insert(
                "schema_version".to_string(),
                serde_json::Value::from(SCHEMA_VERSION),
            );
        }
        let migrated_value: T = match serde_json::from_value(json_val) {
            Ok(v) => v,
            Err(err) => {
                return Ok(LoadedFile::Corrupt {
                    reason: err.to_string(),
                });
            }
        };

        let backup_path = backup_path_for(path, header.schema_version);
        write_bytes_atomic(&backup_path, raw.as_bytes())?;
        write_json_atomic(path, &migrated_value)?;

        return Ok(LoadedFile::Ok {
            value: migrated_value,
            migrated: Some(StorageWarning::Migrated {
                path: path.to_path_buf(),
                from_version: header.schema_version,
                to_version: SCHEMA_VERSION,
                backup_path,
            }),
        });
    }

    match serde_json::from_str(&raw) {
        Ok(value) => Ok(LoadedFile::Ok {
            value,
            migrated: None,
        }),
        Err(err) => Ok(LoadedFile::Corrupt {
            reason: err.to_string(),
        }),
    }
}

fn backup_path_for(path: &Path, version: u32) -> PathBuf {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.json");
    parent.join(format!("{file_name}.v{version}.bak"))
}

fn quarantine_file(path: &Path) -> Result<PathBuf, StorageError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.json");
    let stamp = utc_compact_timestamp();
    let mut candidate = parent.join(format!("{file_name}.corrupt.{stamp}"));
    let mut seq = 1u32;
    while candidate.exists() {
        candidate = parent.join(format!("{file_name}.corrupt.{stamp}.{seq}"));
        seq += 1;
    }

    fs::rename(path, &candidate).map_err(|source| StorageError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    if let Ok(dir) = File::open(parent) {
        let _ = dir.sync_all();
    }
    Ok(candidate)
}

fn utc_now_parts() -> (i64, u64, u64, u64, u64, u64) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;

    // Howard Hinnant's civil_from_days algorithm (Gregorian UTC date from Unix epoch days).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(month <= 2);

    (year, month, day, hour, minute, second)
}

/// Returns current UTC timestamp in ISO-8601 format (`YYYY-MM-DDTHH:MM:SSZ`).
pub fn utc_iso8601_now() -> String {
    let (year, month, day, hour, minute, second) = utc_now_parts();
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn utc_compact_timestamp() -> String {
    let (year, month, day, hour, minute, second) = utc_now_parts();
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
}

/// Writes pretty-printed JSON atomically: write temp file in same directory, `sync_all`,
/// `rename` into place, then `sync_all` parent directory.
pub(crate) fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    let mut payload = serde_json::to_string_pretty(value).map_err(|source| StorageError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    payload.push('\n');
    write_bytes_atomic(path, payload.as_bytes())
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.json");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4()));

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp_path, path)?;
        if let Ok(dir) = File::open(parent) {
            let _ = dir.sync_all();
        }
        Ok(())
    })();

    if let Err(source) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(StorageError::Io {
            path: path.to_path_buf(),
            source,
        });
    }

    Ok(())
}
