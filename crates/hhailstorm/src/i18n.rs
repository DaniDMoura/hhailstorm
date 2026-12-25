//! Zero-crate static localization catalog (`pt-BR` and `en-US`).
//!
//! Matches `docs/design/ui-spec.md` §2 and §5.

use hhailstorm_core::domain::{
    Layer, LightingEffect, Locale, MacroMouseButton, MediaAction, MouseAction,
};
use hhailstorm_core::hid_keys::HidKeyCategory;
use hhailstorm_core::storage::StorageWarning;

use crate::per_key::{PerKeyTool, QuickZone};

#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub locale: Locale,
    // Navigation
    pub nav_lighting: &'static str,
    pub nav_per_key: &'static str,
    pub nav_key_bindings: &'static str,
    pub nav_macros: &'static str,
    pub nav_settings: &'static str,
    // Sidebar profiles
    pub profiles_header: &'static str,
    pub profiles_new: &'static str,
    pub profiles_import: &'static str,
    pub profile_rename: &'static str,
    pub profile_duplicate: &'static str,
    pub profile_export: &'static str,
    pub profile_move_up: &'static str,
    pub profile_move_down: &'static str,
    pub profile_delete: &'static str,
    pub profile_default_prefix: &'static str,
    pub storage_warnings_header: &'static str,
    // Profile Bundle dialogs
    pub bundle_export_dialog_title: &'static str,
    pub bundle_import_dialog_title: &'static str,
    pub bundle_file_filter_label: &'static str,
    pub bundle_import_filter_label: &'static str,
    // Status pill (5-state strict precedence)
    pub status_disconnected: &'static str,
    pub status_permission_denied: &'static str,
    pub status_unknown: &'static str,
    pub status_out_of_sync: &'static str,
    pub status_synced: &'static str,
    // Top bar
    pub keys_unit: &'static str,
    // Screen 1: Lighting inspector
    pub global_lighting_title: &'static str,
    pub lighting_effect_label: &'static str,
    pub modes_count: &'static str,
    pub color_mode_label: &'static str,
    pub color_mode_fixed: &'static str,
    pub color_mode_rainbow: &'static str,
    pub base_color_label: &'static str,
    pub color_picker_edit: &'static str,
    pub color_picker_hide: &'static str,
    pub edit_keys_cta: &'static str,
    pub brightness_label: &'static str,
    pub brightness_off: &'static str,
    pub speed_label: &'static str,
    pub level_prefix: &'static str,
    // Footer actions
    pub action_discard: &'static str,
    pub action_save: &'static str,
    pub action_apply: &'static str,
    pub action_applying: &'static str,
    // Telemetry cards (Screen 1)
    pub card_active_effect: &'static str,
    pub card_color: &'static str,
    pub card_color_per_key: &'static str,
    pub card_brightness: &'static str,
    pub card_speed: &'static str,
    // Screen 2: Per-Key RGB inspector & telemetry
    pub per_key_title: &'static str,
    pub per_key_clear_all: &'static str,
    pub per_key_tool_label: &'static str,
    pub tool_paint: &'static str,
    pub tool_erase: &'static str,
    pub tool_eyedropper: &'static str,
    pub quick_zones_label: &'static str,
    pub zone_wasd: &'static str,
    pub zone_arrows: &'static str,
    pub zone_numbers: &'static str,
    pub zone_modifiers: &'static str,
    pub selection_card_label: &'static str,
    pub selection_none: &'static str,
    pub per_key_fill_all: &'static str,
    pub key_color_label: &'static str,
    pub per_key_banner_activate: &'static str,
    pub per_key_leds_off_indicator: &'static str,
    pub card_selection: &'static str,
    pub card_lit_keys: &'static str,
    pub card_active_color: &'static str,
    pub card_tool: &'static str,
    // Banners / placeholders
    pub dismiss: &'static str,
    pub udev_banner_prefix: &'static str,
    pub udev_copy_command: &'static str,
    pub udev_copied: &'static str,
    pub udev_recheck: &'static str,
    pub apply_failed_prefix: &'static str,
    pub action_retry: &'static str,
    pub placeholder_coming_soon: &'static str,
    // Screen 3: Key Bindings (Remapeamento)
    pub kb_title: &'static str,
    pub kb_reset_layer: &'static str,
    pub kb_layer_label: &'static str,
    pub kb_layer_base: &'static str,
    pub kb_layer_fn: &'static str,
    pub kb_layer_base_short: &'static str,
    pub kb_layer_fn_short: &'static str,
    pub kb_selected_key_header: &'static str,
    pub kb_default_prefix: &'static str,
    pub kb_disabled_label: &'static str,
    pub kb_locked_fn_suffix: &'static str,
    pub kb_locked_fn_hint: &'static str,
    pub kb_category_label: &'static str,
    pub kb_cat_key_combo: &'static str,
    pub kb_cat_fn: &'static str,
    pub kb_cat_media: &'static str,
    pub kb_cat_mouse: &'static str,
    pub kb_cat_macro: &'static str,
    pub kb_capture_key: &'static str,
    pub kb_capturing_hint: &'static str,
    pub kb_search_placeholder: &'static str,
    pub kb_choose_key_placeholder: &'static str,
    pub kb_modifiers_label: &'static str,
    pub kb_modifiers_max_hint: &'static str,
    pub kb_side_left: &'static str,
    pub kb_side_right: &'static str,
    pub kb_fn_description: &'static str,
    pub kb_fn_assign_cta: &'static str,
    pub kb_fn_disabled_hint: &'static str,
    pub kb_macro_budget_suffix: &'static str,
    pub kb_macro_empty: &'static str,
    pub kb_macro_limit_reached: &'static str,
    pub kb_disable_key: &'static str,
    pub kb_reset_key: &'static str,
    // Screen 3 telemetry cards
    pub card_active_layer: &'static str,
    pub card_selected_key: &'static str,
    pub card_target_action: &'static str,
    pub card_changes: &'static str,
    // Zero-Fn confirmation modal
    pub modal_zero_fn_title: &'static str,
    pub modal_zero_fn_body: &'static str,
    pub modal_zero_fn_confirm: &'static str,
    pub modal_cancel: &'static str,
    // Screen 4: Macros editor
    pub mac_title: &'static str,
    pub mac_new: &'static str,
    pub mac_record: &'static str,
    pub mac_stop: &'static str,
    pub mac_stop_recording: &'static str,
    pub mac_recording_indicator: &'static str,
    pub mac_library_label: &'static str,
    pub mac_library_empty: &'static str,
    pub mac_rename: &'static str,
    pub mac_duplicate: &'static str,
    pub mac_delete: &'static str,
    pub mac_assigned_label: &'static str,
    pub mac_assigned_none: &'static str,
    pub mac_assign_key: &'static str,
    pub mac_cancel_pick: &'static str,
    pub mac_slots_full_hint: &'static str,
    pub mac_delay_real: &'static str,
    pub mac_delay_fixed: &'static str,
    pub mac_mouse_capture_hint: &'static str,
    pub mac_sequence_label: &'static str,
    pub mac_events_unit: &'static str,
    pub mac_sequence_empty: &'static str,
    pub mac_add_event: &'static str,
    pub mac_add_event_confirm: &'static str,
    pub mac_clear_events: &'static str,
    pub mac_input_key: &'static str,
    pub mac_input_mouse: &'static str,
    pub mac_event_down: &'static str,
    pub mac_event_up: &'static str,
    pub mac_mouse_left: &'static str,
    pub mac_mouse_right: &'static str,
    pub mac_mouse_middle: &'static str,
    pub mac_playback_label: &'static str,
    pub mac_mode_once: &'static str,
    pub mac_mode_repeat: &'static str,
    pub mac_mode_hold: &'static str,
    pub mac_mode_toggle: &'static str,
    pub mac_repeat_label: &'static str,
    pub mac_validation_empty_events: &'static str,
    pub mac_validation_empty_name: &'static str,
    // Screen 4 telemetry cards
    pub card_active_macro: &'static str,
    pub card_triggers: &'static str,
    pub card_events: &'static str,
    pub card_profile_slots: &'static str,
    // Screen 4 confirmation modals
    pub modal_dirty_macro_title: &'static str,
    pub modal_dirty_macro_body: &'static str,
    pub modal_dirty_macro_save: &'static str,
    pub modal_dirty_macro_discard: &'static str,
    pub modal_delete_macro_title: &'static str,
    pub modal_delete_macro_confirm: &'static str,
    // Dirty Profile switch & window close modals
    pub modal_dirty_profile_title: &'static str,
    pub modal_dirty_profile_body: &'static str,
    pub modal_dirty_profile_save: &'static str,
    pub modal_dirty_profile_discard: &'static str,
    pub modal_dirty_close_title: &'static str,
    pub modal_dirty_close_body: &'static str,
    pub modal_dirty_close_save: &'static str,
    pub modal_dirty_close_discard: &'static str,
    pub modal_dirty_export_title: &'static str,
    pub modal_dirty_export_body: &'static str,
    pub modal_dirty_export_save: &'static str,
    // Screen 5: Settings & telemetry cards
    pub card_firmware: &'static str,
    pub card_keyboard: &'static str,
    pub card_renderer: &'static str,
    pub card_live_preview: &'static str,
    pub live_preview_enabled: &'static str,
    pub live_preview_disabled: &'static str,
    pub settings_hardware_section: &'static str,
    pub settings_firmware_label: &'static str,
    pub settings_usb_id_label: &'static str,
    pub settings_hidraw_label: &'static str,
    pub settings_sync_state_label: &'static str,
    pub settings_last_applied_label: &'static str,
    pub settings_udev_title: &'static str,
    pub settings_udev_ok: &'static str,
    pub settings_udev_eacces: &'static str,
    pub settings_udev_disconnected: &'static str,
    pub settings_udev_show_cmd: &'static str,
    pub settings_udev_hide_cmd: &'static str,
    pub settings_preferences_section: &'static str,
    pub settings_live_preview_label: &'static str,
    pub settings_live_preview_desc: &'static str,
    pub settings_language_label: &'static str,
    pub settings_lang_pt_br: &'static str,
    pub settings_lang_en_us: &'static str,
    pub settings_config_dir_label: &'static str,
    pub settings_copy_path: &'static str,
    pub settings_path_copied: &'static str,
    pub settings_renderer_label: &'static str,
    pub settings_maintenance_section: &'static str,
    pub settings_factory_reset_button: &'static str,
    pub settings_factory_resetting: &'static str,
    pub settings_factory_reset_hint: &'static str,
    pub settings_about_title: &'static str,
    pub settings_version_label: &'static str,
    pub settings_repository_label: &'static str,
    pub settings_license_label: &'static str,
    pub settings_fonts_label: &'static str,
    pub settings_fonts_license: &'static str,
    // Factory Reset confirmation modal
    pub modal_factory_reset_title: &'static str,
    pub modal_factory_reset_body: &'static str,
    pub modal_factory_reset_confirm: &'static str,
    pub factory_reset_failed_prefix: &'static str,
}

impl Strings {
    pub const fn for_locale(locale: Locale) -> Self {
        match locale {
            Locale::PtBr => PT_BR,
            Locale::EnUs => EN_US,
        }
    }

    pub const fn effect_name(&self, effect: LightingEffect) -> &'static str {
        match self.locale {
            Locale::PtBr => match effect {
                LightingEffect::Static => "Estático",
                LightingEffect::Breath => "Respiração",
                LightingEffect::Wave => "Onda",
                LightingEffect::Neon => "Neon",
                LightingEffect::Radar => "Radar",
                LightingEffect::Reactive => "Reativo",
                LightingEffect::Aurora => "Aurora",
                LightingEffect::Ripple => "Ondulação",
                LightingEffect::Twinkle => "Cintilar",
                LightingEffect::Custom => "Personalizado",
                LightingEffect::Cross => "Cruzado",
                LightingEffect::SpeedRespond => "Resposta Rápida",
                LightingEffect::AutoRipple => "Ondulação Auto",
                LightingEffect::Striation => "Estrias",
                LightingEffect::Fireworks => "Fogos",
            },
            Locale::EnUs => match effect {
                LightingEffect::Static => "Static",
                LightingEffect::Breath => "Breath",
                LightingEffect::Wave => "Wave",
                LightingEffect::Neon => "Neon",
                LightingEffect::Radar => "Radar",
                LightingEffect::Reactive => "Reactive",
                LightingEffect::Aurora => "Aurora",
                LightingEffect::Ripple => "Ripple",
                LightingEffect::Twinkle => "Twinkle",
                LightingEffect::Custom => "Custom (Per-Key)",
                LightingEffect::Cross => "Cross",
                LightingEffect::SpeedRespond => "Speed Respond",
                LightingEffect::AutoRipple => "Auto Ripple",
                LightingEffect::Striation => "Striation",
                LightingEffect::Fireworks => "Fireworks",
            },
        }
    }

    pub fn brightness_value(&self, brightness: u8) -> String {
        match brightness {
            0 => self.brightness_off.to_string(),
            1 => "25%".to_string(),
            2 => "50%".to_string(),
            3 => "75%".to_string(),
            _ => "100%".to_string(),
        }
    }

    pub fn speed_value(&self, effect: LightingEffect, speed: u8) -> String {
        if !effect.supports_speed() {
            return "—".to_string();
        }
        let level = speed.min(4) + 1;
        format!("{} {level}", self.level_prefix)
    }

    pub fn header_pill(&self, profile_name: &str, dirty: bool) -> String {
        let dot = if dirty { " · ●" } else { "" };
        format!("65% ABNT2 · 69 {} · {profile_name}{dot}", self.keys_unit)
    }

    pub const fn media_name(&self, action: MediaAction) -> &'static str {
        match self.locale {
            Locale::PtBr => match action {
                MediaAction::VolumeUp => "Volume +",
                MediaAction::VolumeDown => "Volume −",
                MediaAction::Mute => "Mudo",
                MediaAction::PlayPause => "Reproduzir / Pausar",
                MediaAction::NextTrack => "Próxima Faixa",
                MediaAction::PrevTrack => "Faixa Anterior",
                MediaAction::Stop => "Parar",
                MediaAction::MediaPlayer => "Player de Mídia",
                MediaAction::Search => "Pesquisar",
                MediaAction::BrowserHome => "Navegador / Início",
                MediaAction::Calculator => "Calculadora",
                MediaAction::MyComputer => "Meu Computador",
                MediaAction::Email => "E-mail",
                MediaAction::DisplayBrightnessUp => "Brilho da Tela +",
                MediaAction::DisplayBrightnessDown => "Brilho da Tela −",
            },
            Locale::EnUs => match action {
                MediaAction::VolumeUp => "Volume +",
                MediaAction::VolumeDown => "Volume −",
                MediaAction::Mute => "Mute",
                MediaAction::PlayPause => "Play / Pause",
                MediaAction::NextTrack => "Next Track",
                MediaAction::PrevTrack => "Previous Track",
                MediaAction::Stop => "Stop",
                MediaAction::MediaPlayer => "Media Player",
                MediaAction::Search => "Search",
                MediaAction::BrowserHome => "Browser / Home",
                MediaAction::Calculator => "Calculator",
                MediaAction::MyComputer => "My Computer",
                MediaAction::Email => "Email",
                MediaAction::DisplayBrightnessUp => "Display Brightness +",
                MediaAction::DisplayBrightnessDown => "Display Brightness −",
            },
        }
    }

    pub const fn mouse_name(&self, action: MouseAction) -> &'static str {
        match self.locale {
            Locale::PtBr => match action {
                MouseAction::LeftClick => "Clique Esquerdo",
                MouseAction::RightClick => "Clique Direito",
                MouseAction::MiddleClick => "Clique do Meio",
                MouseAction::Back => "Voltar",
                MouseAction::Forward => "Avançar",
                MouseAction::WheelUp => "Roda ↑",
                MouseAction::WheelDown => "Roda ↓",
            },
            Locale::EnUs => match action {
                MouseAction::LeftClick => "Left Click",
                MouseAction::RightClick => "Right Click",
                MouseAction::MiddleClick => "Middle Click",
                MouseAction::Back => "Back",
                MouseAction::Forward => "Forward",
                MouseAction::WheelUp => "Wheel Up",
                MouseAction::WheelDown => "Wheel Down",
            },
        }
    }

    pub const fn hid_category_name(&self, cat: HidKeyCategory) -> &'static str {
        match self.locale {
            Locale::PtBr => match cat {
                HidKeyCategory::Letters => "Letras",
                HidKeyCategory::Numbers => "Números",
                HidKeyCategory::Abnt2AndSymbols => "ABNT2 & Símbolos",
                HidKeyCategory::Function => "Função (F1–F24)",
                HidKeyCategory::Navigation => "Navegação",
                HidKeyCategory::Modifiers => "Modificadores",
                HidKeyCategory::Numpad => "Teclado Numérico",
            },
            Locale::EnUs => match cat {
                HidKeyCategory::Letters => "Letters",
                HidKeyCategory::Numbers => "Numbers",
                HidKeyCategory::Abnt2AndSymbols => "ABNT2 & Symbols",
                HidKeyCategory::Function => "Function (F1–F24)",
                HidKeyCategory::Navigation => "Navigation",
                HidKeyCategory::Modifiers => "Modifiers",
                HidKeyCategory::Numpad => "Numpad",
            },
        }
    }

    pub const fn tool_name(&self, tool: PerKeyTool) -> &'static str {
        match tool {
            PerKeyTool::Paint => self.tool_paint,
            PerKeyTool::Erase => self.tool_erase,
            PerKeyTool::Eyedropper => self.tool_eyedropper,
        }
    }

    pub const fn quick_zone_name(&self, zone: QuickZone) -> &'static str {
        match zone {
            QuickZone::Wasd => self.zone_wasd,
            QuickZone::Arrows => self.zone_arrows,
            QuickZone::Numbers => self.zone_numbers,
            QuickZone::Modifiers => self.zone_modifiers,
        }
    }

    pub fn per_key_passive_banner(&self, effect: LightingEffect) -> String {
        let effect_name = self.effect_name(effect);
        match self.locale {
            Locale::PtBr => format!("Efeito atual: {effect_name} — pintar ativa Personalizado"),
            Locale::EnUs => format!("Current effect: {effect_name} — painting activates Custom"),
        }
    }

    pub const fn macro_mouse_name(&self, button: MacroMouseButton) -> &'static str {
        match button {
            MacroMouseButton::Left => self.mac_mouse_left,
            MacroMouseButton::Right => self.mac_mouse_right,
            MacroMouseButton::Middle => self.mac_mouse_middle,
        }
    }

    pub fn macro_pick_key_prompt(&self, macro_name: &str, layer: Layer) -> String {
        let layer_name = match layer {
            Layer::Base => self.kb_layer_base,
            Layer::Fn => self.kb_layer_fn,
        };
        match self.locale {
            Locale::PtBr => {
                format!(
                    "Clique em uma tecla para atribuir '{macro_name}' ({layer_name}) — Esc para cancelar"
                )
            }
            Locale::EnUs => {
                format!("Click a key to assign '{macro_name}' ({layer_name}) — Esc to cancel")
            }
        }
    }

    pub fn modal_delete_macro_body(
        &self,
        macro_name: &str,
        affected_profiles: &[String],
    ) -> String {
        let list = affected_profiles.join(", ");
        match self.locale {
            Locale::PtBr => format!(
                "A macro '{macro_name}' está atribuída nos perfis: {list}. Excluir esta macro restaurará todas as teclas vinculadas para Padrão."
            ),
            Locale::EnUs => format!(
                "Macro '{macro_name}' is referenced by profiles: {list}. Deleting it will revert all bound keys back to Default."
            ),
        }
    }

    pub const fn duplicate_suffix(&self) -> &'static str {
        match self.locale {
            Locale::PtBr => "cópia",
            Locale::EnUs => "copy",
        }
    }

    pub const fn imported_suffix(&self) -> &'static str {
        match self.locale {
            Locale::PtBr => "importado",
            Locale::EnUs => "imported",
        }
    }

    pub fn bundle_exported_notice(&self, profile_name: &str, file_label: &str) -> String {
        match self.locale {
            Locale::PtBr => format!("Perfil '{profile_name}' exportado para {file_label}."),
            Locale::EnUs => format!("Exported profile '{profile_name}' to {file_label}."),
        }
    }

    pub fn bundle_imported_notice(
        &self,
        profile_name: &str,
        reused_macros: usize,
        created_macros: usize,
    ) -> String {
        match self.locale {
            Locale::PtBr => format!(
                "Perfil '{profile_name}' importado ({reused_macros} macro(s) reutilizada(s), {created_macros} criada(s))."
            ),
            Locale::EnUs => format!(
                "Imported profile '{profile_name}' ({reused_macros} macro(s) reused, {created_macros} created)."
            ),
        }
    }

    pub fn bundle_import_failed_header(&self, file_label: &str, count: usize) -> String {
        match self.locale {
            Locale::PtBr => {
                format!("Pacote inválido ({file_label}): {count} erro(s). Nada foi alterado.")
            }
            Locale::EnUs => {
                format!("Invalid bundle ({file_label}): {count} error(s). Nothing was modified.")
            }
        }
    }

    pub const fn bundle_io_error_prefix(&self, is_export: bool) -> &'static str {
        match (self.locale, is_export) {
            (Locale::PtBr, true) => "Falha ao exportar perfil:",
            (Locale::PtBr, false) => "Falha ao importar perfil:",
            (Locale::EnUs, true) => "Failed to export profile:",
            (Locale::EnUs, false) => "Failed to import profile:",
        }
    }

    pub fn storage_warning(&self, warning: &StorageWarning) -> String {
        let name_of = |p: &std::path::Path| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map_or_else(|| p.display().to_string(), ToString::to_string)
        };
        match (self.locale, warning) {
            (
                Locale::PtBr,
                StorageWarning::Migrated {
                    path,
                    from_version,
                    to_version,
                    backup_path,
                },
            ) => format!(
                "Migrado {} de v{from_version} para v{to_version} (cópia em {}).",
                name_of(path),
                name_of(backup_path)
            ),
            (
                Locale::EnUs,
                StorageWarning::Migrated {
                    path,
                    from_version,
                    to_version,
                    backup_path,
                },
            ) => format!(
                "Migrated {} from v{from_version} to v{to_version} (saved {}).",
                name_of(path),
                name_of(backup_path)
            ),
            (
                Locale::PtBr,
                StorageWarning::UnsupportedSchemaVersion {
                    path,
                    found,
                    supported,
                },
            ) => format!(
                "Perfil ignorado ({}): schema v{found} mais recente que o suportado (v{supported}); arquivo preservado.",
                name_of(path)
            ),
            (
                Locale::EnUs,
                StorageWarning::UnsupportedSchemaVersion {
                    path,
                    found,
                    supported,
                },
            ) => format!(
                "Skipped {}: schema v{found} is newer than supported (v{supported}); file left untouched.",
                name_of(path)
            ),
            (
                Locale::PtBr,
                StorageWarning::QuarantinedCorruptFile {
                    path,
                    quarantine_path,
                    ..
                },
            ) => format!(
                "Arquivo JSON corrompido ({}) movido para {}.",
                name_of(path),
                name_of(quarantine_path)
            ),
            (
                Locale::EnUs,
                StorageWarning::QuarantinedCorruptFile {
                    path,
                    quarantine_path,
                    ..
                },
            ) => format!(
                "Corrupt JSON file ({}) quarantined as {}.",
                name_of(path),
                name_of(quarantine_path)
            ),
            (Locale::PtBr, StorageWarning::RepairedActiveProfile { .. }) => {
                "Perfil ativo ausente; restaurado para o primeiro perfil válido.".to_string()
            }
            (Locale::EnUs, StorageWarning::RepairedActiveProfile { .. }) => {
                "Missing active profile; fell back to first valid profile.".to_string()
            }
            (
                Locale::PtBr,
                StorageWarning::RepairedDanglingMacroRefs {
                    profile_name,
                    reverted_count,
                    ..
                },
            ) => format!(
                "{reverted_count} tecla(s) com referência a macro ausente no perfil '{profile_name}' foram restauradas para Padrão."
            ),
            (
                Locale::EnUs,
                StorageWarning::RepairedDanglingMacroRefs {
                    profile_name,
                    reverted_count,
                    ..
                },
            ) => format!(
                "Reverted {reverted_count} key(s) referencing missing macros in profile '{profile_name}' to Default."
            ),
        }
    }
}

const PT_BR: Strings = Strings {
    locale: Locale::PtBr,
    nav_lighting: "Iluminação",
    nav_per_key: "RGB per-key",
    nav_key_bindings: "Remapeamento",
    nav_macros: "Macros",
    nav_settings: "Configurações",
    profiles_header: "Perfis",
    profiles_new: "+ Novo",
    profiles_import: "Importar",
    profile_rename: "Renomear",
    profile_duplicate: "Duplicar",
    profile_export: "Exportar",
    profile_move_up: "Mover acima",
    profile_move_down: "Mover abaixo",
    profile_delete: "Excluir",
    profile_default_prefix: "Perfil",
    storage_warnings_header: "Aviso de armazenamento",
    bundle_export_dialog_title: "Exportar pacote de perfil",
    bundle_import_dialog_title: "Importar pacote de perfil",
    bundle_file_filter_label: "Pacote de Perfil (.hhailstorm.json)",
    bundle_import_filter_label: "Arquivos JSON (.json)",
    status_disconnected: "Desconectado",
    status_permission_denied: "Sem permissão HID",
    status_unknown: "Não verificado",
    status_out_of_sync: "Não sincronizado",
    status_synced: "Sincronizado",
    keys_unit: "teclas",
    global_lighting_title: "Iluminação Global",
    lighting_effect_label: "Modo de Luz",
    modes_count: "15 modos",
    color_mode_label: "Modo de Cor",
    color_mode_fixed: "Cor Fixa",
    color_mode_rainbow: "Arco-íris",
    base_color_label: "Cor Base & Paleta",
    color_picker_edit: "Alterar",
    color_picker_hide: "Ocultar",
    edit_keys_cta: "Editar teclas →",
    brightness_label: "Intensidade LED",
    brightness_off: "Desligado",
    speed_label: "Cadência",
    level_prefix: "Nível",
    action_discard: "Descartar",
    action_save: "Salvar",
    action_apply: "Aplicar no Teclado",
    action_applying: "Aplicando…",
    card_active_effect: "Efeito Ativo",
    card_color: "Cor",
    card_color_per_key: "Por tecla",
    card_brightness: "Intensidade",
    card_speed: "Cadência",
    per_key_title: "RGB per-key",
    per_key_clear_all: "Limpar",
    per_key_tool_label: "Ferramenta",
    tool_paint: "Pintar",
    tool_erase: "Borracha",
    tool_eyedropper: "Conta-gotas",
    quick_zones_label: "Zonas Rápidas",
    zone_wasd: "WASD",
    zone_arrows: "Setas",
    zone_numbers: "Números",
    zone_modifiers: "Modificadores",
    selection_card_label: "Seleção Atual",
    selection_none: "Nenhuma",
    per_key_fill_all: "Aplicar em Tudo",
    key_color_label: "Cor da Tecla",
    per_key_banner_activate: "Ativar Personalizado",
    per_key_leds_off_indicator: "LEDs desligados",
    card_selection: "Seleção",
    card_lit_keys: "Teclas Acesas",
    card_active_color: "Cor Ativa",
    card_tool: "Ferramenta",
    dismiss: "Fechar",
    udev_banner_prefix: "Permissão HID negada em",
    udev_copy_command: "Copiar comando",
    udev_copied: "Comando copiado",
    udev_recheck: "Verificar novamente",
    apply_failed_prefix: "Falha ao aplicar no teclado:",
    action_retry: "Tentar novamente",
    placeholder_coming_soon: "Esta tela será ativada nas próximas entregas.",
    kb_title: "Remapeamento & Fn",
    kb_reset_layer: "Restaurar Camada",
    kb_layer_label: "Camada de Edição",
    kb_layer_base: "Camada Base",
    kb_layer_fn: "Camada FN",
    kb_layer_base_short: "Base",
    kb_layer_fn_short: "FN",
    kb_selected_key_header: "Tecla de Origem → Destino",
    kb_default_prefix: "Padrão",
    kb_disabled_label: "Desativada",
    kb_locked_fn_suffix: "reservado pelo firmware",
    kb_locked_fn_hint: "Esta tecla possui atalho de fábrica fixo na Camada FN e não pode ser sobrescrita pelo firmware.",
    kb_category_label: "Nova Função",
    kb_cat_key_combo: "Tecla / Atalho",
    kb_cat_fn: "Fn",
    kb_cat_media: "Mídia",
    kb_cat_mouse: "Mouse",
    kb_cat_macro: "Macro",
    kb_capture_key: "Capturar tecla",
    kb_capturing_hint: "Pressione uma tecla… (Esc cancela)",
    kb_search_placeholder: "Buscar tecla, F13–F24 ou código…",
    kb_choose_key_placeholder: "Selecionar tecla…",
    kb_modifiers_label: "Modificadores Combinados",
    kb_modifiers_max_hint: "máx. 2",
    kb_side_left: "Esq",
    kb_side_right: "Dir",
    kb_fn_description: "Transforma esta tecla física em um modificador Fn (acessa atalhos de fábrica e a Camada FN).",
    kb_fn_assign_cta: "Atribuir Fn",
    kb_fn_disabled_hint: "Não disponível na Camada FN.",
    kb_macro_budget_suffix: "slots",
    kb_macro_empty: "Nenhuma macro na biblioteca compartilhada ainda.",
    kb_macro_limit_reached: "Limite de 10 slots de macro atingido neste perfil.",
    kb_disable_key: "Desativar Tecla",
    kb_reset_key: "Restaurar Padrão",
    card_active_layer: "Camada Ativa",
    card_selected_key: "Tecla Selecionada",
    card_target_action: "Função Destino",
    card_changes: "Alterações",
    modal_zero_fn_title: "Aplicar sem nenhuma tecla Fn?",
    modal_zero_fn_body: "Nenhuma tecla da Camada Base está atribuída à função Fn. Sem uma tecla Fn, você não conseguirá acionar a Camada FN nem os atalhos de fábrica no teclado.",
    modal_zero_fn_confirm: "Aplicar mesmo assim",
    modal_cancel: "Cancelar",
    mac_title: "Editor de Macros",
    mac_new: "+ Nova",
    mac_record: "Gravar",
    mac_stop: "Parar",
    mac_stop_recording: "Parar gravação",
    mac_recording_indicator: "Gravando",
    mac_library_label: "Lista de Macros",
    mac_library_empty: "Nenhuma macro criada. Clique em + Nova para começar.",
    mac_rename: "Renomear",
    mac_duplicate: "Duplicar",
    mac_delete: "Excluir",
    mac_assigned_label: "Atribuída neste perfil",
    mac_assigned_none: "Nenhuma tecla atribuída neste perfil.",
    mac_assign_key: "Atribuir tecla",
    mac_cancel_pick: "Cancelar escolha",
    mac_slots_full_hint: "Limite de 10/10 slots atingido neste perfil.",
    mac_delay_real: "Atraso real",
    mac_delay_fixed: "Atraso fixo",
    mac_mouse_capture_hint: "Clique aqui para gravar cliques do mouse — Esq / Dir / Meio",
    mac_sequence_label: "Sequência Gravada",
    mac_events_unit: "eventos",
    mac_sequence_empty: "Nenhum evento gravado. Clique em Gravar ou + Adicionar evento.",
    mac_add_event: "+ Adicionar evento",
    mac_add_event_confirm: "Adicionar",
    mac_clear_events: "Limpar eventos",
    mac_input_key: "Tecla",
    mac_input_mouse: "Mouse",
    mac_event_down: "↓ Pressionar",
    mac_event_up: "↑ Soltar",
    mac_mouse_left: "Mouse Esq",
    mac_mouse_right: "Mouse Dir",
    mac_mouse_middle: "Mouse Meio",
    mac_playback_label: "Modo de Execução",
    mac_mode_once: "1×",
    mac_mode_repeat: "N×",
    mac_mode_hold: "Segurar",
    mac_mode_toggle: "Alternar",
    mac_repeat_label: "Repetições (2–255)",
    mac_validation_empty_events: "Adicione ao menos 1 evento antes de salvar (1–62).",
    mac_validation_empty_name: "Informe um nome para a macro.",
    card_active_macro: "Macro Ativa",
    card_triggers: "Atribuições",
    card_events: "Eventos",
    card_profile_slots: "Slots do Perfil",
    modal_dirty_macro_title: "Alterações não salvas na macro",
    modal_dirty_macro_body: "A macro atual possui alterações não salvas. Deseja salvar antes de continuar?",
    modal_dirty_macro_save: "Salvar macro",
    modal_dirty_macro_discard: "Descartar",
    modal_delete_macro_title: "Excluir macro em uso?",
    modal_delete_macro_confirm: "Excluir e restaurar teclas",
    modal_dirty_profile_title: "Alterações não salvas no perfil",
    modal_dirty_profile_body: "O perfil atual possui alterações não salvas. Deseja salvar ou descartar antes de trocar?",
    modal_dirty_profile_save: "Salvar e trocar",
    modal_dirty_profile_discard: "Descartar e trocar",
    modal_dirty_close_title: "Alterações não salvas",
    modal_dirty_close_body: "Existem alterações não salvas. Deseja salvar ou descartar antes de sair?",
    modal_dirty_close_save: "Salvar e sair",
    modal_dirty_close_discard: "Descartar e sair",
    modal_dirty_export_title: "Salvar alterações antes de exportar?",
    modal_dirty_export_body: "O perfil ativo possui alterações não salvas. Salve o rascunho antes de exportar o pacote do perfil.",
    modal_dirty_export_save: "Salvar e exportar",
    card_firmware: "Firmware",
    card_keyboard: "Dispositivo",
    card_renderer: "Renderizador",
    card_live_preview: "Prévia ao Vivo",
    live_preview_enabled: "Ativada",
    live_preview_disabled: "Desativada",
    settings_hardware_section: "Hardware & Diagnóstico",
    settings_firmware_label: "Firmware (0x0D)",
    settings_usb_id_label: "USB ID",
    settings_hidraw_label: "hidraw",
    settings_sync_state_label: "Estado de Sincronização",
    settings_last_applied_label: "Último Apply",
    settings_udev_title: "Permissões udev",
    settings_udev_ok: "OK",
    settings_udev_eacces: "Sem permissão HID (EACCES)",
    settings_udev_disconnected: "Teclado desconectado",
    settings_udev_show_cmd: "Mostrar regra udev",
    settings_udev_hide_cmd: "Ocultar regra udev",
    settings_preferences_section: "Preferências do App",
    settings_live_preview_label: "Prévia ao Vivo",
    settings_live_preview_desc: "Envia alterações de iluminação imediatamente ao teclado conectado.",
    settings_language_label: "Idioma",
    settings_lang_pt_br: "Português (BR)",
    settings_lang_en_us: "English (US)",
    settings_config_dir_label: "Pasta de Configuração",
    settings_copy_path: "Copiar caminho",
    settings_path_copied: "Caminho copiado",
    settings_renderer_label: "Renderizador",
    settings_maintenance_section: "Manutenção & Sobre",
    settings_factory_reset_button: "Reset de Fábrica",
    settings_factory_resetting: "Restaurando…",
    settings_factory_reset_hint: "Restaura iluminação Onda, 69 teclas de fábrica e limpa os 10 slots de macro no teclado. Seus Perfis e Macros locais permanecem intactos.",
    settings_about_title: "Sobre",
    settings_version_label: "Versão",
    settings_repository_label: "Repositório",
    settings_license_label: "Licença",
    settings_fonts_label: "Fontes",
    settings_fonts_license: "Inter · Spline Sans Mono (OFL-1.1)",
    modal_factory_reset_title: "Confirmar Reset de Fábrica",
    modal_factory_reset_body: "O teclado será sobrescrito com a configuração padrão de fábrica (iluminação Onda, todas as 69 teclas de fábrica nas camadas Base e FN e os 10 slots de macro limpos). Seus Perfis e sua Biblioteca de Macros no computador não serão alterados.",
    modal_factory_reset_confirm: "Restaurar teclado",
    factory_reset_failed_prefix: "Falha no Reset de Fábrica:",
};

const EN_US: Strings = Strings {
    locale: Locale::EnUs,
    nav_lighting: "Lighting",
    nav_per_key: "Per-Key RGB",
    nav_key_bindings: "Key Bindings",
    nav_macros: "Macros",
    nav_settings: "Settings",
    profiles_header: "Profiles",
    profiles_new: "+ New",
    profiles_import: "Import",
    profile_rename: "Rename",
    profile_duplicate: "Duplicate",
    profile_export: "Export",
    profile_move_up: "Move Up",
    profile_move_down: "Move Down",
    profile_delete: "Delete",
    profile_default_prefix: "Profile",
    storage_warnings_header: "Storage warning",
    bundle_export_dialog_title: "Export Profile Bundle",
    bundle_import_dialog_title: "Import Profile Bundle",
    bundle_file_filter_label: "Profile Bundle (.hhailstorm.json)",
    bundle_import_filter_label: "JSON files (.json)",
    status_disconnected: "Disconnected",
    status_permission_denied: "HID Permission Needed",
    status_unknown: "Unverified",
    status_out_of_sync: "Out of Sync",
    status_synced: "Synced",
    keys_unit: "keys",
    global_lighting_title: "Global Lighting",
    lighting_effect_label: "Lighting Effect",
    modes_count: "15 modes",
    color_mode_label: "Color Mode",
    color_mode_fixed: "Fixed Color",
    color_mode_rainbow: "Rainbow",
    base_color_label: "Base Color & Palette",
    color_picker_edit: "Edit",
    color_picker_hide: "Hide",
    edit_keys_cta: "Edit keys →",
    brightness_label: "Brightness",
    brightness_off: "Off",
    speed_label: "Speed",
    level_prefix: "Level",
    action_discard: "Discard",
    action_save: "Save",
    action_apply: "Apply to Keyboard",
    action_applying: "Applying…",
    card_active_effect: "Active Effect",
    card_color: "Color",
    card_color_per_key: "Per-key",
    card_brightness: "Brightness",
    card_speed: "Speed",
    per_key_title: "Per-Key RGB",
    per_key_clear_all: "Clear All",
    per_key_tool_label: "Tool",
    tool_paint: "Paint",
    tool_erase: "Erase",
    tool_eyedropper: "Eyedropper",
    quick_zones_label: "Quick Zones",
    zone_wasd: "WASD",
    zone_arrows: "Arrows",
    zone_numbers: "Numbers",
    zone_modifiers: "Modifiers",
    selection_card_label: "Current Selection",
    selection_none: "None",
    per_key_fill_all: "Fill All",
    key_color_label: "Key Color",
    per_key_banner_activate: "Activate Custom",
    per_key_leds_off_indicator: "LEDs off",
    card_selection: "Selection",
    card_lit_keys: "Lit Keys",
    card_active_color: "Active Color",
    card_tool: "Tool",
    dismiss: "Dismiss",
    udev_banner_prefix: "HID permission denied on",
    udev_copy_command: "Copy Command",
    udev_copied: "Copied",
    udev_recheck: "Re-check",
    apply_failed_prefix: "Failed to apply to keyboard:",
    action_retry: "Retry",
    placeholder_coming_soon: "This screen will be enabled in upcoming milestones.",
    kb_title: "Key Bindings & Fn",
    kb_reset_layer: "Reset Layer",
    kb_layer_label: "Layer",
    kb_layer_base: "Base Layer",
    kb_layer_fn: "FN Layer",
    kb_layer_base_short: "Base",
    kb_layer_fn_short: "FN",
    kb_selected_key_header: "Source Key → Target",
    kb_default_prefix: "Default",
    kb_disabled_label: "Disabled",
    kb_locked_fn_suffix: "reserved by firmware",
    kb_locked_fn_hint: "This key has a hardcoded factory Fn shortcut and cannot be overridden by firmware.",
    kb_category_label: "Action Category",
    kb_cat_key_combo: "Key / Combo",
    kb_cat_fn: "Fn",
    kb_cat_media: "Media",
    kb_cat_mouse: "Mouse",
    kb_cat_macro: "Macro",
    kb_capture_key: "Capture Key",
    kb_capturing_hint: "Press any key… (Esc cancels)",
    kb_search_placeholder: "Search key, F13–F24, or usage…",
    kb_choose_key_placeholder: "Select key…",
    kb_modifiers_label: "Combined Modifiers",
    kb_modifiers_max_hint: "max 2",
    kb_side_left: "Left",
    kb_side_right: "Right",
    kb_fn_description: "Turns this physical key into an Fn modifier (activates factory Fn shortcuts and the FN Layer).",
    kb_fn_assign_cta: "Assign Fn",
    kb_fn_disabled_hint: "Not available on FN Layer.",
    kb_macro_budget_suffix: "slots",
    kb_macro_empty: "No macros in the shared Macro Library yet.",
    kb_macro_limit_reached: "All 10 Macro Slots are in use for this profile.",
    kb_disable_key: "Disable Key",
    kb_reset_key: "Reset Key",
    card_active_layer: "Active Layer",
    card_selected_key: "Selected Key",
    card_target_action: "Target Action",
    card_changes: "Changes",
    modal_zero_fn_title: "Apply with zero Fn bindings?",
    modal_zero_fn_body: "No key on the Base Layer is bound to Fn. Without an Fn key, you will not be able to access the FN Layer or factory shortcuts on the Keyboard.",
    modal_zero_fn_confirm: "Apply Anyway",
    modal_cancel: "Cancel",
    mac_title: "Macro Editor",
    mac_new: "+ New",
    mac_record: "Record",
    mac_stop: "Stop",
    mac_stop_recording: "Stop Recording",
    mac_recording_indicator: "Recording",
    mac_library_label: "Macro Library",
    mac_library_empty: "No macros yet. Click + New to create one.",
    mac_rename: "Rename",
    mac_duplicate: "Duplicate",
    mac_delete: "Delete",
    mac_assigned_label: "Assigned in Profile",
    mac_assigned_none: "No keys assigned in this profile.",
    mac_assign_key: "Assign Key",
    mac_cancel_pick: "Cancel Pick",
    mac_slots_full_hint: "All 10/10 slots are full in this profile.",
    mac_delay_real: "Real Timing",
    mac_delay_fixed: "Fixed Delay",
    mac_mouse_capture_hint: "Click here to record mouse clicks — Left / Right / Middle",
    mac_sequence_label: "Event Sequence",
    mac_events_unit: "events",
    mac_sequence_empty: "No events yet. Click Record or + Add Event.",
    mac_add_event: "+ Add Event",
    mac_add_event_confirm: "Add",
    mac_clear_events: "Clear Events",
    mac_input_key: "Key",
    mac_input_mouse: "Mouse",
    mac_event_down: "↓ Down",
    mac_event_up: "↑ Up",
    mac_mouse_left: "Mouse Left",
    mac_mouse_right: "Mouse Right",
    mac_mouse_middle: "Mouse Middle",
    mac_playback_label: "Playback Mode",
    mac_mode_once: "1×",
    mac_mode_repeat: "N×",
    mac_mode_hold: "While Held",
    mac_mode_toggle: "Toggle",
    mac_repeat_label: "Repeats (2–255)",
    mac_validation_empty_events: "Add at least 1 event before saving (1–62).",
    mac_validation_empty_name: "Enter a name for the macro.",
    card_active_macro: "Active Macro",
    card_triggers: "Triggers",
    card_events: "Events",
    card_profile_slots: "Profile Slots",
    modal_dirty_macro_title: "Unsaved macro changes",
    modal_dirty_macro_body: "The current macro has unsaved changes. Save before switching?",
    modal_dirty_macro_save: "Save Macro",
    modal_dirty_macro_discard: "Discard",
    modal_delete_macro_title: "Delete referenced macro?",
    modal_delete_macro_confirm: "Delete & Reset Keys",
    modal_dirty_profile_title: "Unsaved profile changes",
    modal_dirty_profile_body: "The active profile has unsaved changes. Save or discard before switching?",
    modal_dirty_profile_save: "Save & Switch",
    modal_dirty_profile_discard: "Discard & Switch",
    modal_dirty_close_title: "Unsaved changes",
    modal_dirty_close_body: "There are unsaved changes. Save or discard before exiting?",
    modal_dirty_close_save: "Save & Exit",
    modal_dirty_close_discard: "Discard & Exit",
    modal_dirty_export_title: "Save changes before exporting?",
    modal_dirty_export_body: "The active profile has unsaved changes. Save the draft before exporting the profile bundle.",
    modal_dirty_export_save: "Save & Export",
    card_firmware: "Firmware",
    card_keyboard: "Keyboard",
    card_renderer: "Renderer",
    card_live_preview: "Live Preview",
    live_preview_enabled: "Enabled",
    live_preview_disabled: "Disabled",
    settings_hardware_section: "Hardware & Diagnostics",
    settings_firmware_label: "Firmware (0x0D)",
    settings_usb_id_label: "USB ID",
    settings_hidraw_label: "hidraw",
    settings_sync_state_label: "Sync State",
    settings_last_applied_label: "Last Applied",
    settings_udev_title: "udev Permissions",
    settings_udev_ok: "OK",
    settings_udev_eacces: "HID Permission Needed (EACCES)",
    settings_udev_disconnected: "Keyboard disconnected",
    settings_udev_show_cmd: "Show udev rule",
    settings_udev_hide_cmd: "Hide udev rule",
    settings_preferences_section: "App Preferences",
    settings_live_preview_label: "Live Preview",
    settings_live_preview_desc: "Sends Lighting edits immediately to the connected Keyboard.",
    settings_language_label: "Language",
    settings_lang_pt_br: "Português (BR)",
    settings_lang_en_us: "English (US)",
    settings_config_dir_label: "Config Directory",
    settings_copy_path: "Copy Path",
    settings_path_copied: "Path copied",
    settings_renderer_label: "Graphics Backend",
    settings_maintenance_section: "Maintenance & About",
    settings_factory_reset_button: "Factory Reset",
    settings_factory_resetting: "Resetting…",
    settings_factory_reset_hint: "Writes default Wave Lighting, all 69 factory Key Bindings, and clears all 10 Macro Slots on the Keyboard. Host Profiles and Macro Library remain untouched.",
    settings_about_title: "About",
    settings_version_label: "Version",
    settings_repository_label: "Repository",
    settings_license_label: "License",
    settings_fonts_label: "Fonts",
    settings_fonts_license: "Inter · Spline Sans Mono (OFL-1.1)",
    modal_factory_reset_title: "Confirm Factory Reset",
    modal_factory_reset_body: "The Keyboard will be overwritten with the verified factory baseline (Wave Lighting, all 69 factory Key Bindings across Base and FN Layers, and all 10 Macro Slots cleared). Your host Profiles and Macro Library will remain untouched.",
    modal_factory_reset_confirm: "Reset Keyboard",
    factory_reset_failed_prefix: "Factory Reset failed:",
};
