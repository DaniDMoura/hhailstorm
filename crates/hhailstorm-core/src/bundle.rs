//! Self-contained Profile Bundle (`.hhailstorm.json`) export, strict all-or-nothing
//! validation, and non-destructive import metadata (ADR-0003).

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use thiserror::Error;
use uuid::Uuid;

use crate::domain::{
    ColorMode, ComboModifiers, HidModifier, KeyBinding, Layer, Lighting, LightingEffect,
    MAX_BRIGHTNESS, MAX_COMBO_MODIFIERS, MAX_MACRO_DELAY_MS, MAX_MACRO_EVENTS, MAX_MACRO_SLOTS,
    MAX_SPEED, MIN_MACRO_REPEAT_COUNT, Macro, MacroError, MacroEvent, MacroInput, MacroLibrary,
    MacroMouseButton, MediaAction, MouseAction, PerKeyMap, PlaybackMode, Profile, ProfileLayers,
    RgbColor,
};
use crate::matrix::PhysicalKey;
use crate::storage::{SCHEMA_VERSION, StorageError, write_json_atomic};

pub const BUNDLE_SCHEMA_VERSION: u32 = SCHEMA_VERSION;
pub const BUNDLE_KIND_PROFILE: &str = "profile";
pub const BUNDLE_HARDWARE_ID: &str = "4a4c:e987";
pub const BUNDLE_FILE_EXTENSION: &str = "hhailstorm.json";

/// Single structured validation failure collected during Profile Bundle import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub path: String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

/// All-or-nothing Profile Bundle validation error carrying every detected issue.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("Profile Bundle validation failed with {} issue(s)", .0.len())]
pub struct BundleValidationError(pub Vec<ValidationIssue>);

/// Error returned by [`crate::storage::ProfileStore::import_profile_bundle`].
#[derive(Debug, Error)]
pub enum BundleImportError {
    #[error("I/O error reading Profile Bundle at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Validation(#[from] BundleValidationError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// Summary returned after a successful non-destructive Profile Bundle import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleImportReport {
    pub profile: Profile,
    pub reused_macros: usize,
    pub created_macros: usize,
}

/// Returns `"{base_name} ({suffix})"`, `"{base_name} ({suffix} 2)"`, ... until `exists` returns `false`.
pub fn next_suffixed_name(
    base_name: &str,
    suffix: &str,
    mut exists: impl FnMut(&str) -> bool,
) -> String {
    let first = format!("{base_name} ({suffix})");
    if !exists(&first) {
        return first;
    }
    for n in 2usize.. {
        let candidate = format!("{base_name} ({suffix} {n})");
        if !exists(&candidate) {
            return candidate;
        }
    }
    first
}

/// Returns `base_name` unchanged when unused, otherwise delegates to [`next_suffixed_name`].
pub fn resolve_non_colliding_name(
    base_name: &str,
    suffix: &str,
    mut exists: impl FnMut(&str) -> bool,
) -> String {
    if !exists(base_name) {
        base_name.to_string()
    } else {
        next_suffixed_name(base_name, suffix, exists)
    }
}

/// Self-contained single-Profile sharing envelope (`ADR-0003`).
///
/// Intentionally does not derive `Deserialize` so all untrusted input passes through
/// strict all-or-nothing multi-error validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfileBundle {
    pub schema_version: u32,
    pub kind: String,
    pub hardware_id: String,
    pub app_version: String,
    pub exported_at: String,
    pub profile: Profile,
    pub macros: Vec<Macro>,
}

/// Formats the default export filename `<profile-slug>.hhailstorm.json`.
pub fn profile_export_filename(profile_name: &str) -> String {
    let slug = slugify_profile_name(profile_name);
    format!("{slug}.{BUNDLE_FILE_EXTENSION}")
}

fn fold_diacritic(ch: char) -> Option<char> {
    match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' => Some('a'),
        'é' | 'è' | 'ê' | 'ë' => Some('e'),
        'í' | 'ì' | 'î' | 'ï' => Some('i'),
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => Some('o'),
        'ú' | 'ù' | 'û' | 'ü' => Some('u'),
        'ç' => Some('c'),
        'ñ' => Some('n'),
        _ => None,
    }
}

fn slugify_profile_name(name: &str) -> String {
    let mut slug = String::new();
    let mut last_was_dash = true;
    for raw in name.chars().flat_map(char::to_lowercase) {
        let ch = fold_diacritic(raw).unwrap_or(raw);
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            last_was_dash = false;
        } else if !last_was_dash {
            slug.push('-');
            last_was_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "profile".to_string()
    } else {
        slug
    }
}

/// Builds a self-contained [`ProfileBundle`] containing only the unique Macros
/// referenced by `profile`.
pub fn build_profile_bundle(
    profile: &Profile,
    macros: &MacroLibrary,
    app_version: impl Into<String>,
    exported_at: impl Into<String>,
) -> Result<ProfileBundle, StorageError> {
    let mut seen = BTreeSet::new();
    let mut referenced = Vec::new();
    for (_, _, macro_id) in profile.layers.macro_slot_assignments() {
        if !seen.insert(macro_id) {
            continue;
        }
        let macro_def =
            macros
                .get(macro_id)
                .ok_or(StorageError::InvalidMacro(MacroError::MissingMacro {
                    macro_id,
                }))?;
        referenced.push(macro_def.clone());
    }

    Ok(ProfileBundle {
        schema_version: BUNDLE_SCHEMA_VERSION,
        kind: BUNDLE_KIND_PROFILE.to_string(),
        hardware_id: BUNDLE_HARDWARE_ID.to_string(),
        app_version: app_version.into(),
        exported_at: exported_at.into(),
        profile: profile.clone(),
        macros: referenced,
    })
}

/// Parses and validates a raw JSON string as a strict self-contained [`ProfileBundle`],
/// collecting every envelope, schema, bound, key-binding, macro, and reference error
/// without short-circuiting or clamping out-of-range values.
pub fn parse_and_validate_bundle(raw: &str) -> Result<ProfileBundle, BundleValidationError> {
    let value: Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(err) => {
            return Err(BundleValidationError(vec![ValidationIssue::new(
                "$",
                format!("invalid JSON syntax: {err}"),
            )]));
        }
    };

    let mut issues = Vec::new();
    let Some(root) = value.as_object() else {
        issues.push(ValidationIssue::new("$", "expected a JSON object"));
        return Err(BundleValidationError(issues));
    };

    check_unknown_fields(
        root,
        "$",
        &[
            "schema_version",
            "kind",
            "hardware_id",
            "app_version",
            "exported_at",
            "profile",
            "macros",
        ],
        &mut issues,
    );

    let schema_version = match root.get("schema_version") {
        Some(v) => match v.as_u64() {
            Some(n) if n == u64::from(BUNDLE_SCHEMA_VERSION) => Some(BUNDLE_SCHEMA_VERSION),
            Some(n) => {
                issues.push(ValidationIssue::new(
                    "$.schema_version",
                    format!("unsupported schema_version {n} (expected {BUNDLE_SCHEMA_VERSION})"),
                ));
                None
            }
            None => {
                issues.push(ValidationIssue::new(
                    "$.schema_version",
                    "expected unsigned integer",
                ));
                None
            }
        },
        None => {
            issues.push(ValidationIssue::new(
                "$.schema_version",
                "missing required field",
            ));
            None
        }
    };

    let kind = validate_exact_string(root, "kind", BUNDLE_KIND_PROFILE, &mut issues);
    let hardware_id = validate_exact_string(root, "hardware_id", BUNDLE_HARDWARE_ID, &mut issues);
    let app_version = validate_non_empty_string(root, "$", "app_version", &mut issues);
    let exported_at = validate_non_empty_string(root, "$", "exported_at", &mut issues);

    let mut macro_refs = Vec::new();
    let profile = match root.get("profile") {
        Some(v) => validate_profile(v, &mut issues, &mut macro_refs),
        None => {
            issues.push(ValidationIssue::new("$.profile", "missing required field"));
            None
        }
    };

    let mut seen_macro_ids = BTreeSet::new();
    let macros = match root.get("macros") {
        Some(v) => validate_macros(v, &mut issues, &mut seen_macro_ids),
        None => {
            issues.push(ValidationIssue::new("$.macros", "missing required field"));
            None
        }
    };

    for (ref_path, macro_id) in macro_refs {
        if !seen_macro_ids.contains(&macro_id) {
            issues.push(ValidationIssue::new(
                ref_path,
                format!("dangling macro_id reference '{macro_id}' not present in macros array"),
            ));
        }
    }

    if !issues.is_empty() {
        return Err(BundleValidationError(issues));
    }

    Ok(ProfileBundle {
        schema_version: schema_version.unwrap_or(BUNDLE_SCHEMA_VERSION),
        kind: kind.unwrap_or_else(|| BUNDLE_KIND_PROFILE.to_string()),
        hardware_id: hardware_id.unwrap_or_else(|| BUNDLE_HARDWARE_ID.to_string()),
        app_version: app_version.unwrap_or_default(),
        exported_at: exported_at.unwrap_or_default(),
        profile: profile.expect("validated profile must be present when issues is empty"),
        macros: macros.unwrap_or_default(),
    })
}

fn check_unknown_fields(
    obj: &Map<String, Value>,
    base_path: &str,
    allowed: &[&str],
    issues: &mut Vec<ValidationIssue>,
) {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            let path = if base_path == "$" {
                format!("$.{key}")
            } else {
                format!("{base_path}.{key}")
            };
            issues.push(ValidationIssue::new(path, format!("unknown field '{key}'")));
        }
    }
}

fn validate_exact_string(
    obj: &Map<String, Value>,
    field: &str,
    expected: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<String> {
    let path = format!("$.{field}");
    match obj.get(field) {
        Some(Value::String(s)) if s == expected => Some(s.clone()),
        Some(Value::String(s)) => {
            issues.push(ValidationIssue::new(
                path,
                format!("unexpected value '{s}' (expected '{expected}')"),
            ));
            None
        }
        Some(_) => {
            issues.push(ValidationIssue::new(path, "expected string"));
            None
        }
        None => {
            issues.push(ValidationIssue::new(path, "missing required field"));
            None
        }
    }
}

fn validate_non_empty_string(
    obj: &Map<String, Value>,
    parent_path: &str,
    field: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<String> {
    let path = format!("{parent_path}.{field}");
    match obj.get(field) {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
        Some(Value::String(_)) => {
            issues.push(ValidationIssue::new(path, "must not be empty"));
            None
        }
        Some(_) => {
            issues.push(ValidationIssue::new(path, "expected string"));
            None
        }
        None => {
            issues.push(ValidationIssue::new(path, "missing required field"));
            None
        }
    }
}

fn validate_uuid_field(
    obj: &Map<String, Value>,
    parent_path: &str,
    field: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<Uuid> {
    let path = format!("{parent_path}.{field}");
    match obj.get(field) {
        Some(Value::String(s)) => match Uuid::parse_str(s) {
            Ok(id) => Some(id),
            Err(_) => {
                issues.push(ValidationIssue::new(path, format!("invalid UUID '{s}'")));
                None
            }
        },
        Some(_) => {
            issues.push(ValidationIssue::new(path, "expected UUID string"));
            None
        }
        None => {
            issues.push(ValidationIssue::new(path, "missing required field"));
            None
        }
    }
}

fn validate_bounded_u64(
    obj: &Map<String, Value>,
    parent_path: &str,
    field: &str,
    min: u64,
    max: u64,
    issues: &mut Vec<ValidationIssue>,
) -> Option<u64> {
    let path = format!("{parent_path}.{field}");
    match obj.get(field) {
        Some(v) => match v.as_u64() {
            Some(n) if (min..=max).contains(&n) => Some(n),
            Some(n) => {
                issues.push(ValidationIssue::new(
                    path,
                    format!("value {n} out of range (expected {min}..={max})"),
                ));
                None
            }
            None => {
                issues.push(ValidationIssue::new(
                    path,
                    format!("expected integer in {min}..={max}"),
                ));
                None
            }
        },
        None => {
            issues.push(ValidationIssue::new(path, "missing required field"));
            None
        }
    }
}

fn validate_strict_hex_color(
    value: &Value,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<RgbColor> {
    match value.as_str() {
        Some(s) => {
            if s.len() == 7
                && s.starts_with('#')
                && s.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
                && let Some(color) = RgbColor::from_hex(s)
            {
                return Some(color);
            }
            issues.push(ValidationIssue::new(
                path,
                format!("invalid color '{s}' (expected #RRGGBB)"),
            ));
            None
        }
        None => {
            issues.push(ValidationIssue::new(path, "expected #RRGGBB string"));
            None
        }
    }
}

fn validate_serde_enum<T: DeserializeOwned>(
    value: &Value,
    path: &str,
    label: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<T> {
    match serde_json::from_value::<T>(value.clone()) {
        Ok(parsed) => Some(parsed),
        Err(_) => {
            issues.push(ValidationIssue::new(
                path,
                format!("invalid {label}: {value}"),
            ));
            None
        }
    }
}

fn validate_profile(
    value: &Value,
    issues: &mut Vec<ValidationIssue>,
    macro_refs: &mut Vec<(String, Uuid)>,
) -> Option<Profile> {
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new("$.profile", "expected object"));
        return None;
    };
    check_unknown_fields(
        obj,
        "$.profile",
        &["id", "name", "lighting", "layers"],
        issues,
    );

    let id = validate_uuid_field(obj, "$.profile", "id", issues);
    let name = validate_non_empty_string(obj, "$.profile", "name", issues);
    let lighting = match obj.get("lighting") {
        Some(v) => validate_lighting(v, issues),
        None => {
            issues.push(ValidationIssue::new(
                "$.profile.lighting",
                "missing required field",
            ));
            None
        }
    };
    let layers = match obj.get("layers") {
        Some(v) => validate_layers(v, issues, macro_refs),
        None => Some(ProfileLayers::default()),
    };

    Some(Profile {
        id: id?,
        name: name?.trim().to_string(),
        lighting: lighting?,
        layers: layers.unwrap_or_default(),
    })
}

fn validate_lighting(value: &Value, issues: &mut Vec<ValidationIssue>) -> Option<Lighting> {
    let base = "$.profile.lighting";
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(base, "expected object"));
        return None;
    };
    check_unknown_fields(
        obj,
        base,
        &[
            "effect",
            "brightness",
            "speed",
            "color_mode",
            "color",
            "per_key",
        ],
        issues,
    );

    let effect = match obj.get("effect") {
        Some(v) => validate_serde_enum::<LightingEffect>(
            v,
            "$.profile.lighting.effect",
            "Lighting Effect",
            issues,
        ),
        None => {
            issues.push(ValidationIssue::new(
                "$.profile.lighting.effect",
                "missing required field",
            ));
            None
        }
    };
    let brightness = validate_bounded_u64(
        obj,
        base,
        "brightness",
        0,
        u64::from(MAX_BRIGHTNESS),
        issues,
    )
    .map(|n| n as u8);
    let speed =
        validate_bounded_u64(obj, base, "speed", 0, u64::from(MAX_SPEED), issues).map(|n| n as u8);
    let color_mode = match obj.get("color_mode") {
        Some(v) => validate_serde_enum::<ColorMode>(
            v,
            "$.profile.lighting.color_mode",
            "color mode",
            issues,
        ),
        None => {
            issues.push(ValidationIssue::new(
                "$.profile.lighting.color_mode",
                "missing required field",
            ));
            None
        }
    };
    let color = match obj.get("color") {
        Some(v) => validate_strict_hex_color(v, "$.profile.lighting.color", issues),
        None => {
            issues.push(ValidationIssue::new(
                "$.profile.lighting.color",
                "missing required field",
            ));
            None
        }
    };
    let per_key = match obj.get("per_key") {
        Some(v) => validate_per_key(v, issues),
        None => PerKeyMap::default(),
    };

    Some(Lighting {
        effect: effect?,
        brightness: brightness?,
        speed: speed?,
        color_mode: color_mode?,
        color: color?,
        per_key,
    })
}

fn validate_per_key(value: &Value, issues: &mut Vec<ValidationIssue>) -> PerKeyMap {
    let base = "$.profile.lighting.per_key";
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(base, "expected object"));
        return PerKeyMap::default();
    };
    let mut map = PerKeyMap::default();
    for (slug, color_val) in obj {
        let entry_path = format!("{base}.{slug}");
        let key = match PhysicalKey::from_slug(slug) {
            Some(k) => Some(k),
            None => {
                issues.push(ValidationIssue::new(
                    &entry_path,
                    format!("unknown Physical Key slug '{slug}'"),
                ));
                None
            }
        };
        let color = validate_strict_hex_color(color_val, &entry_path, issues);
        if let (Some(k), Some(c)) = (key, color) {
            let _ = map.set(k, c);
        }
    }
    map
}

fn validate_layers(
    value: &Value,
    issues: &mut Vec<ValidationIssue>,
    macro_refs: &mut Vec<(String, Uuid)>,
) -> Option<ProfileLayers> {
    let base = "$.profile.layers";
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(base, "expected object"));
        return None;
    };
    check_unknown_fields(obj, base, &["base", "fn"], issues);

    let mut layers = ProfileLayers::default();
    if let Some(base_val) = obj.get("base") {
        validate_layer_map(
            base_val,
            Layer::Base,
            "$.profile.layers.base",
            &mut layers,
            issues,
            macro_refs,
        );
    }
    if let Some(fn_val) = obj.get("fn") {
        validate_layer_map(
            fn_val,
            Layer::Fn,
            "$.profile.layers.fn",
            &mut layers,
            issues,
            macro_refs,
        );
    }

    let slot_count = layers.used_macro_slot_count();
    if slot_count > MAX_MACRO_SLOTS {
        issues.push(ValidationIssue::new(
            base,
            format!("exceeds maximum of {MAX_MACRO_SLOTS} Macro Slots (found {slot_count})"),
        ));
    }

    Some(layers)
}

fn validate_layer_map(
    value: &Value,
    layer: Layer,
    base_path: &str,
    layers: &mut ProfileLayers,
    issues: &mut Vec<ValidationIssue>,
    macro_refs: &mut Vec<(String, Uuid)>,
) {
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(base_path, "expected object"));
        return;
    };

    for (slug, binding_val) in obj {
        let entry_path = format!("{base_path}.{slug}");
        let key = match PhysicalKey::from_slug(slug) {
            Some(k) => {
                if layer == Layer::Fn && k.is_factory_fn_reserved() {
                    issues.push(ValidationIssue::new(
                        &entry_path,
                        format!("Physical Key '{slug}' is firmware-reserved on the FN Layer"),
                    ));
                    None
                } else {
                    Some(k)
                }
            }
            None => {
                issues.push(ValidationIssue::new(
                    &entry_path,
                    format!("unknown Physical Key slug '{slug}'"),
                ));
                None
            }
        };

        if let Some(binding) =
            validate_key_binding(binding_val, layer, &entry_path, issues, macro_refs)
            && let Some(k) = key
            && binding != KeyBinding::Default
        {
            match layer {
                Layer::Base => {
                    layers.base.0.insert(k, binding);
                }
                Layer::Fn => {
                    layers.fn_layer.0.insert(k, binding);
                }
            }
        }
    }
}

fn validate_key_binding(
    value: &Value,
    layer: Layer,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
    macro_refs: &mut Vec<(String, Uuid)>,
) -> Option<KeyBinding> {
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(path, "expected object"));
        return None;
    };
    let kind = match obj.get("kind") {
        Some(Value::String(k)) => k.as_str(),
        Some(_) => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                "expected string",
            ));
            return None;
        }
        None => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                "missing required field",
            ));
            return None;
        }
    };

    match kind {
        "default" => {
            check_unknown_fields(obj, path, &["kind"], issues);
            Some(KeyBinding::Default)
        }
        "disabled" => {
            check_unknown_fields(obj, path, &["kind"], issues);
            Some(KeyBinding::Disabled)
        }
        "fn" => {
            check_unknown_fields(obj, path, &["kind"], issues);
            if layer == Layer::Fn {
                issues.push(ValidationIssue::new(
                    path,
                    "Fn binding is disallowed on the FN Layer",
                ));
                return None;
            }
            Some(KeyBinding::Fn)
        }
        "standard" => {
            check_unknown_fields(obj, path, &["kind", "usage"], issues);
            let usage = validate_bounded_u64(obj, path, "usage", 1, 255, issues)? as u8;
            Some(KeyBinding::Standard { usage })
        }
        "combo" => {
            check_unknown_fields(obj, path, &["kind", "modifiers", "usage"], issues);
            let modifiers = validate_combo_modifiers(
                obj.get("modifiers"),
                &format!("{path}.modifiers"),
                issues,
            );
            let usage = validate_bounded_u64(obj, path, "usage", 1, 255, issues).and_then(|u| {
                let u = u as u8;
                if HidModifier::from_usage(u).is_some() {
                    issues.push(ValidationIssue::new(
                        format!("{path}.usage"),
                        format!("combo base usage 0x{u:02X} must not be a modifier"),
                    ));
                    None
                } else {
                    Some(u)
                }
            });
            Some(KeyBinding::Combo {
                modifiers: modifiers?,
                usage: usage?,
            })
        }
        "media" => {
            check_unknown_fields(obj, path, &["kind", "action"], issues);
            let action = match obj.get("action") {
                Some(v) => validate_serde_enum::<MediaAction>(
                    v,
                    &format!("{path}.action"),
                    "media action",
                    issues,
                ),
                None => {
                    issues.push(ValidationIssue::new(
                        format!("{path}.action"),
                        "missing required field",
                    ));
                    None
                }
            };
            Some(KeyBinding::Media { action: action? })
        }
        "mouse" => {
            check_unknown_fields(obj, path, &["kind", "action"], issues);
            let action = match obj.get("action") {
                Some(v) => validate_serde_enum::<MouseAction>(
                    v,
                    &format!("{path}.action"),
                    "mouse action",
                    issues,
                ),
                None => {
                    issues.push(ValidationIssue::new(
                        format!("{path}.action"),
                        "missing required field",
                    ));
                    None
                }
            };
            Some(KeyBinding::Mouse { action: action? })
        }
        "macro" => {
            check_unknown_fields(obj, path, &["kind", "macro_id"], issues);
            let macro_id = validate_uuid_field(obj, path, "macro_id", issues)?;
            macro_refs.push((format!("{path}.macro_id"), macro_id));
            Some(KeyBinding::Macro { macro_id })
        }
        other => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                format!("unknown Key Binding kind '{other}'"),
            ));
            None
        }
    }
}

fn validate_combo_modifiers(
    value: Option<&Value>,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<ComboModifiers> {
    let Some(val) = value else {
        issues.push(ValidationIssue::new(path, "missing required field"));
        return None;
    };
    let Some(arr) = val.as_array() else {
        issues.push(ValidationIssue::new(path, "expected array of modifiers"));
        return None;
    };
    if arr.is_empty() {
        issues.push(ValidationIssue::new(
            path,
            "combo must specify at least 1 modifier",
        ));
        return None;
    }
    if arr.len() > MAX_COMBO_MODIFIERS {
        issues.push(ValidationIssue::new(
            path,
            format!(
                "combo supports at most {MAX_COMBO_MODIFIERS} modifiers (got {})",
                arr.len()
            ),
        ));
        return None;
    }
    let mut parsed = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        if let Some(m) = validate_serde_enum::<HidModifier>(
            item,
            &format!("{path}[{idx}]"),
            "HID modifier",
            issues,
        ) {
            parsed.push(m);
        }
    }
    if parsed.len() != arr.len() {
        return None;
    }
    if parsed.len() == 2 && parsed[0] >= parsed[1] {
        issues.push(ValidationIssue::new(
            path,
            "combo modifiers must be unique and strictly ordered (mod1 < mod2)",
        ));
        return None;
    }
    ComboModifiers::from_modifiers(&parsed).ok()
}

fn validate_macros(
    value: &Value,
    issues: &mut Vec<ValidationIssue>,
    seen_ids: &mut BTreeSet<Uuid>,
) -> Option<Vec<Macro>> {
    let Some(arr) = value.as_array() else {
        issues.push(ValidationIssue::new("$.macros", "expected array"));
        return None;
    };

    let mut macros = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let base = format!("$.macros[{idx}]");
        if let Some(m) = validate_macro(item, &base, issues, seen_ids) {
            macros.push(m);
        }
    }
    Some(macros)
}

fn validate_macro(
    value: &Value,
    base: &str,
    issues: &mut Vec<ValidationIssue>,
    seen_ids: &mut BTreeSet<Uuid>,
) -> Option<Macro> {
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(base, "expected object"));
        return None;
    };
    check_unknown_fields(
        obj,
        base,
        &["id", "name", "playback_mode", "events"],
        issues,
    );

    let id = validate_uuid_field(obj, base, "id", issues).and_then(|uuid| {
        if !seen_ids.insert(uuid) {
            issues.push(ValidationIssue::new(
                format!("{base}.id"),
                format!("duplicate Macro id '{uuid}'"),
            ));
            None
        } else {
            Some(uuid)
        }
    });
    let name = validate_non_empty_string(obj, base, "name", issues);
    let playback_mode = match obj.get("playback_mode") {
        Some(v) => validate_playback_mode(v, &format!("{base}.playback_mode"), issues),
        None => {
            issues.push(ValidationIssue::new(
                format!("{base}.playback_mode"),
                "missing required field",
            ));
            None
        }
    };
    let events = match obj.get("events") {
        Some(v) => validate_macro_events(v, &format!("{base}.events"), issues),
        None => {
            issues.push(ValidationIssue::new(
                format!("{base}.events"),
                "missing required field",
            ));
            None
        }
    };

    Some(Macro {
        id: id?,
        name: name?.trim().to_string(),
        playback_mode: playback_mode?,
        events: events?,
    })
}

fn validate_playback_mode(
    value: &Value,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<PlaybackMode> {
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(path, "expected object"));
        return None;
    };
    let kind = match obj.get("kind") {
        Some(Value::String(k)) => k.as_str(),
        Some(_) => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                "expected string",
            ));
            return None;
        }
        None => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                "missing required field",
            ));
            return None;
        }
    };
    match kind {
        "play_once" => {
            check_unknown_fields(obj, path, &["kind"], issues);
            Some(PlaybackMode::PlayOnce)
        }
        "toggle" => {
            check_unknown_fields(obj, path, &["kind"], issues);
            Some(PlaybackMode::Toggle)
        }
        "while_held" => {
            check_unknown_fields(obj, path, &["kind"], issues);
            Some(PlaybackMode::WhileHeld)
        }
        "repeat" => {
            check_unknown_fields(obj, path, &["kind", "count"], issues);
            let count = validate_bounded_u64(
                obj,
                path,
                "count",
                u64::from(MIN_MACRO_REPEAT_COUNT),
                255,
                issues,
            )? as u8;
            Some(PlaybackMode::Repeat { count })
        }
        other => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                format!("unknown Playback Mode '{other}'"),
            ));
            None
        }
    }
}

fn validate_macro_events(
    value: &Value,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<Vec<MacroEvent>> {
    let Some(arr) = value.as_array() else {
        issues.push(ValidationIssue::new(path, "expected array"));
        return None;
    };
    if arr.is_empty() {
        issues.push(ValidationIssue::new(
            path,
            format!("Macro must contain 1..={MAX_MACRO_EVENTS} events"),
        ));
    } else if arr.len() > MAX_MACRO_EVENTS {
        issues.push(ValidationIssue::new(
            path,
            format!(
                "Macro supports at most {MAX_MACRO_EVENTS} events (got {})",
                arr.len()
            ),
        ));
    }

    let mut events = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let ev_path = format!("{path}[{idx}]");
        if let Some(ev) = validate_macro_event(item, &ev_path, issues) {
            events.push(ev);
        }
    }
    Some(events)
}

fn validate_macro_event(
    value: &Value,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<MacroEvent> {
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(path, "expected object"));
        return None;
    };
    check_unknown_fields(obj, path, &["input", "pressed", "delay_ms"], issues);

    let input = match obj.get("input") {
        Some(v) => validate_macro_input(v, &format!("{path}.input"), issues),
        None => {
            issues.push(ValidationIssue::new(
                format!("{path}.input"),
                "missing required field",
            ));
            None
        }
    };
    let pressed = match obj.get("pressed") {
        Some(Value::Bool(b)) => Some(*b),
        Some(_) => {
            issues.push(ValidationIssue::new(
                format!("{path}.pressed"),
                "expected boolean",
            ));
            None
        }
        None => {
            issues.push(ValidationIssue::new(
                format!("{path}.pressed"),
                "missing required field",
            ));
            None
        }
    };
    let delay_ms = validate_bounded_u64(
        obj,
        path,
        "delay_ms",
        0,
        u64::from(MAX_MACRO_DELAY_MS),
        issues,
    )
    .map(|n| n as u16);

    Some(MacroEvent {
        input: input?,
        pressed: pressed?,
        delay_ms: delay_ms?,
    })
}

fn validate_macro_input(
    value: &Value,
    path: &str,
    issues: &mut Vec<ValidationIssue>,
) -> Option<MacroInput> {
    let Some(obj) = value.as_object() else {
        issues.push(ValidationIssue::new(path, "expected object"));
        return None;
    };
    let kind = match obj.get("kind") {
        Some(Value::String(k)) => k.as_str(),
        Some(_) => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                "expected string",
            ));
            return None;
        }
        None => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                "missing required field",
            ));
            return None;
        }
    };
    match kind {
        "key" => {
            check_unknown_fields(obj, path, &["kind", "usage"], issues);
            let usage = validate_bounded_u64(obj, path, "usage", 1, 255, issues)? as u8;
            Some(MacroInput::Key { usage })
        }
        "mouse" => {
            check_unknown_fields(obj, path, &["kind", "button"], issues);
            let button = match obj.get("button") {
                Some(v) => validate_serde_enum::<MacroMouseButton>(
                    v,
                    &format!("{path}.button"),
                    "mouse button",
                    issues,
                ),
                None => {
                    issues.push(ValidationIssue::new(
                        format!("{path}.button"),
                        "missing required field",
                    ));
                    None
                }
            };
            Some(MacroInput::Mouse { button: button? })
        }
        other => {
            issues.push(ValidationIssue::new(
                format!("{path}.kind"),
                format!("unknown Macro Event input kind '{other}'"),
            ));
            None
        }
    }
}

pub(crate) fn write_bundle_atomic(path: &Path, bundle: &ProfileBundle) -> Result<(), StorageError> {
    write_json_atomic(path, bundle)
}

pub(crate) fn lookup_profile_for_export(
    profiles: &[Profile],
    profile_id: Uuid,
) -> Result<&Profile, StorageError> {
    profiles
        .iter()
        .find(|p| p.id == profile_id)
        .ok_or(StorageError::ProfileNotFound(profile_id))
}

pub(crate) struct PreparedImport {
    pub profile: Profile,
    pub next_macros: MacroLibrary,
    pub macros_changed: bool,
    pub reused_macros: usize,
    pub created_macros: usize,
}

pub(crate) fn prepare_bundle_import(
    bundle: ProfileBundle,
    existing_profiles: &[Profile],
    existing_macros: &MacroLibrary,
    imported_suffix: &str,
) -> PreparedImport {
    let mut next_macros = existing_macros.clone();
    let mut macros_changed = false;
    let mut reused_macros = 0usize;
    let mut created_macros = 0usize;
    let mut id_remap: HashMap<Uuid, Uuid> = HashMap::new();

    let bundle_macros_by_id: HashMap<Uuid, &Macro> =
        bundle.macros.iter().map(|m| (m.id, m)).collect();
    let mut seen_refs = BTreeSet::new();
    for (_, _, macro_id) in bundle.profile.layers.macro_slot_assignments() {
        if !seen_refs.insert(macro_id) {
            continue;
        }
        let Some(&bundle_macro) = bundle_macros_by_id.get(&macro_id) else {
            continue;
        };
        if let Some(local) = existing_macros.get(bundle_macro.id)
            && local.playback_mode == bundle_macro.playback_mode
            && local.events == bundle_macro.events
        {
            id_remap.insert(bundle_macro.id, local.id);
            reused_macros += 1;
            continue;
        }

        let new_id = Uuid::new_v4();
        let name = if existing_macros.get(bundle_macro.id).is_some() {
            next_suffixed_name(&bundle_macro.name, imported_suffix, |cand| {
                next_macros.0.values().any(|m| m.name == cand)
            })
        } else {
            resolve_non_colliding_name(&bundle_macro.name, imported_suffix, |cand| {
                next_macros.0.values().any(|m| m.name == cand)
            })
        };
        next_macros.insert(Macro {
            id: new_id,
            name,
            playback_mode: bundle_macro.playback_mode,
            events: bundle_macro.events.clone(),
        });
        id_remap.insert(bundle_macro.id, new_id);
        macros_changed = true;
        created_macros += 1;
    }

    let mut imported_profile = bundle.profile;
    imported_profile.id = Uuid::new_v4();
    imported_profile.name =
        resolve_non_colliding_name(imported_profile.name.trim(), imported_suffix, |cand| {
            existing_profiles.iter().any(|p| p.name == cand)
        });
    rewrite_macro_refs(&mut imported_profile.layers.base.0, &id_remap);
    rewrite_macro_refs(&mut imported_profile.layers.fn_layer.0, &id_remap);

    PreparedImport {
        profile: imported_profile,
        next_macros,
        macros_changed,
        reused_macros,
        created_macros,
    }
}

fn rewrite_macro_refs(
    layer_map: &mut std::collections::BTreeMap<PhysicalKey, KeyBinding>,
    id_remap: &HashMap<Uuid, Uuid>,
) {
    for binding in layer_map.values_mut() {
        if let KeyBinding::Macro { macro_id } = binding
            && let Some(&mapped_id) = id_remap.get(macro_id)
        {
            *macro_id = mapped_id;
        }
    }
}
