//! Synchronous, atomic XDG JSON persistence for Profiles, Macro Library, and app state.
//!
//! Layout (`ADR-0003`):
//! - `<root>/state.json`
//! - `<root>/macros.json`
//! - `<root>/profiles/<uuid>.json`

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize, de};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::{
    LastApplied, Locale, Macro, MacroError, MacroEvent, MacroLibrary, PlaybackMode, Profile,
};

pub const SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_PROFILE_NAME: &str = "Padrão";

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

/// Concrete host-side configuration store rooted at `$XDG_CONFIG_HOME/hhailstorm/`.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    root: PathBuf,
    state: AppState,
    profiles: Vec<Profile>,
    macros: MacroLibrary,
}

impl ProfileStore {
    /// Resolves the canonical XDG configuration directory (`$XDG_CONFIG_HOME/hhailstorm`
    /// or `$HOME/.config/hhailstorm`).
    pub fn default_config_dir() -> PathBuf {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
            && !xdg.is_empty()
        {
            return PathBuf::from(xdg).join("hhailstorm");
        }
        if let Some(home) = std::env::var_os("HOME")
            && !home.is_empty()
        {
            return PathBuf::from(home).join(".config").join("hhailstorm");
        }
        PathBuf::from(".config").join("hhailstorm")
    }

    /// Opens an existing store or seeds `"Padrão"` against an empty directory.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let root = root.into();
        let profiles_dir = root.join("profiles");
        fs::create_dir_all(&profiles_dir).map_err(|source| StorageError::Io {
            path: profiles_dir.clone(),
            source,
        })?;

        let state_path = root.join("state.json");
        let macros_path = root.join("macros.json");

        if !state_path.exists() {
            return Self::seed_fresh(root);
        }

        let state: AppState = read_versioned_json(&state_path)?;

        let macros = if macros_path.exists() {
            let macros_file: MacrosFile = read_versioned_json(&macros_path)?;
            let mut library = MacroLibrary::default();
            for (id, entry) in macros_file.macros {
                library.insert(Macro {
                    id,
                    name: entry.name,
                    playback_mode: entry.playback_mode,
                    events: entry.events,
                });
            }
            library
        } else {
            let empty = MacrosFile {
                schema_version: SCHEMA_VERSION,
                macros: BTreeMap::new(),
            };
            write_json_atomic(&macros_path, &empty)?;
            MacroLibrary::default()
        };

        let mut loaded_by_id: HashMap<Uuid, Profile> = HashMap::new();
        for entry in fs::read_dir(&profiles_dir).map_err(|source| StorageError::Io {
            path: profiles_dir.clone(),
            source,
        })? {
            let entry = entry.map_err(|source| StorageError::Io {
                path: profiles_dir.clone(),
                source,
            })?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let file: ProfileFile = read_versioned_json(&path)?;
            loaded_by_id.insert(file.profile.id, file.profile);
        }

        let mut ordered = Vec::new();
        for id in &state.profile_order {
            if let Some(profile) = loaded_by_id.remove(id) {
                ordered.push(profile);
            }
        }
        let mut remaining: Vec<Profile> = loaded_by_id.into_values().collect();
        remaining.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        ordered.extend(remaining);

        let mut store = Self {
            root,
            state,
            profiles: ordered,
            macros,
        };

        if store.profiles.is_empty() {
            let seeded = Profile::factory_default(DEFAULT_PROFILE_NAME);
            store.write_profile_file(&seeded)?;
            store.state.active_profile_id = seeded.id;
            store.state.profile_order = vec![seeded.id];
            store.profiles.push(seeded);
            store.save_state()?;
        } else if !store
            .profiles
            .iter()
            .any(|p| p.id == store.state.active_profile_id)
        {
            store.state.active_profile_id = store.profiles[0].id;
            store.state.profile_order = store.profiles.iter().map(|p| p.id).collect();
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
        };

        store.write_profile_file(&default_profile)?;
        store.write_macros_file()?;
        store.save_state()?;

        Ok(store)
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
        self.state.locale = locale;
        self.save_state()
    }

    pub fn set_live_preview_enabled(&mut self, enabled: bool) -> Result<(), StorageError> {
        self.state.live_preview_enabled = enabled;
        self.save_state()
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

    pub fn save_state(&self) -> Result<(), StorageError> {
        let path = self.root.join("state.json");
        write_json_atomic(&path, &self.state)
    }

    fn write_profile_file(&self, profile: &Profile) -> Result<(), StorageError> {
        let path = self
            .root
            .join("profiles")
            .join(format!("{}.json", profile.id));
        let wrapped = ProfileFile {
            schema_version: SCHEMA_VERSION,
            profile: profile.clone(),
        };
        write_json_atomic(&path, &wrapped)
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

fn ensure_schema_version(path: &Path, found: u32) -> Result<(), StorageError> {
    if found != SCHEMA_VERSION {
        return Err(StorageError::UnsupportedSchemaVersion {
            path: path.to_path_buf(),
            found,
        });
    }
    Ok(())
}

/// Checks `schema_version` before strict `deny_unknown_fields` deserialization so newer
/// schema files fail with `UnsupportedSchemaVersion` rather than `Json` (ADR-0003).
fn read_versioned_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, StorageError> {
    let raw = fs::read_to_string(path).map_err(|source| StorageError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let header: SchemaHeader = serde_json::from_str(&raw).map_err(|source| StorageError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    ensure_schema_version(path, header.schema_version)?;
    serde_json::from_str(&raw).map_err(|source| StorageError::Json {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes pretty-printed JSON atomically: write temp file in same directory, `sync_all`,
/// `rename` into place, then `sync_all` parent directory.
fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config.json");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", Uuid::new_v4()));

    let mut payload = serde_json::to_string_pretty(value).map_err(|source| StorageError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    payload.push('\n');

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(payload.as_bytes())?;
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
