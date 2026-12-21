//! Zero-crate static localization catalog (`pt-BR` and `en-US`).
//!
//! Matches `docs/design/ui-spec.md` §2 and §5.

use hhailstorm_core::domain::{LightingEffect, Locale};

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
}

const PT_BR: Strings = Strings {
    locale: Locale::PtBr,
    nav_lighting: "Iluminação",
    nav_per_key: "RGB per-key",
    nav_key_bindings: "Remapeamento",
    nav_macros: "Macros",
    nav_settings: "Configurações",
    profiles_header: "Perfis",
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
};

const EN_US: Strings = Strings {
    locale: Locale::EnUs,
    nav_lighting: "Lighting",
    nav_per_key: "Per-Key RGB",
    nav_key_bindings: "Key Bindings",
    nav_macros: "Macros",
    nav_settings: "Settings",
    profiles_header: "Profiles",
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
};
