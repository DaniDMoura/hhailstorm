//! Screen 5 (`Configurações` / `Settings`): Hardware & Diagnostics, App Preferences,
//! Maintenance & About, and confirmation-gated software Factory Reset modal.
//!
//! Strictly omits all 6 unverified Stitch hardware controls and the pinned 3-action Draft footer
//! (`docs/design/ui-spec.md` §5 Screen 5).

use hhailstorm_core::domain::{Locale, SyncState};
use hhailstorm_core::protocol::{PRODUCT_ID, VENDOR_ID};
use hhailstorm_hid::transport::{HardwareConnection, udev_setup_command};
use iced::widget::{Id, button, column, container, opaque, row, scrollable, space, text, toggler};
use iced::{Alignment, Element, Fill, Length, Padding};

use crate::app::{Message, StatusPillKind, status_pill};
use crate::assets::{APP_REPOSITORY, APP_VERSION};
use crate::i18n::Strings;
use crate::theme::{
    self, AG_TEXT, AG_TEXT_MUTED, FONT_MONO, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
    STATUS_ERROR, STATUS_SYNCED, STATUS_WARN,
};

pub const SETTINGS_LIVE_PREVIEW_ID: &str = "settings-live-preview-toggle";
pub const SETTINGS_COPY_PATH_ID: &str = "settings-copy-config-path";
pub const SETTINGS_COPY_UDEV_ID: &str = "settings-copy-udev-cmd";
pub const SETTINGS_RECHECK_ID: &str = "settings-recheck-hardware";

/// Active graphics backend reported in Screen 5 diagnostics and telemetry footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsBackend {
    Wgpu,
    TinySkia,
}

impl GraphicsBackend {
    pub fn detect_from_env() -> Self {
        for var in ["ICED_BACKEND", "ICED_TEST_BACKEND"] {
            if let Ok(val) = std::env::var(var) {
                let lower = val.trim().to_ascii_lowercase();
                if lower.contains("tiny-skia") || lower.contains("tiny_skia") {
                    return Self::TinySkia;
                }
                if lower.contains("wgpu") {
                    return Self::Wgpu;
                }
            }
        }
        Self::Wgpu
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Wgpu => "wgpu",
            Self::TinySkia => "tiny-skia",
        }
    }

    pub const fn detailed_label(self) -> &'static str {
        match self {
            Self::Wgpu => "wgpu (GPU)",
            Self::TinySkia => "tiny-skia (CPU fallback)",
        }
    }
}

pub struct SettingsViewData<'a> {
    pub connection: &'a HardwareConnection,
    pub sync_state: SyncState,
    pub locale: Locale,
    pub live_preview_enabled: bool,
    pub config_dir: String,
    pub last_applied_summary: String,
    pub renderer_backend: GraphicsBackend,
    pub locked: bool,
    pub factory_resetting: bool,
    pub can_factory_reset: bool,
    pub udev_command_copied: bool,
    pub udev_command_expanded: bool,
    pub config_path_copied: bool,
}

pub fn usb_id_string() -> String {
    format!("{VENDOR_ID:04X}:{PRODUCT_ID:04X}")
}

fn short_hidraw_name(path: &str) -> &str {
    path.strip_prefix("/dev/").unwrap_or(path)
}

/// 4-card telemetry footer for Screen 5 (`Firmware`, `Dispositivo`, `Renderizador`, `Prévia ao Vivo`).
pub fn view_telemetry_cards<'a>(
    s: Strings,
    connection: &HardwareConnection,
    renderer_backend: GraphicsBackend,
    live_preview_enabled: bool,
) -> Element<'a, Message> {
    let firmware_val = match connection {
        HardwareConnection::Connected(info) => info
            .firmware
            .version
            .clone()
            .unwrap_or_else(|| info.firmware.raw_csv.clone()),
        HardwareConnection::Disconnected | HardwareConnection::PermissionDenied(_) => {
            "—".to_string()
        }
    };

    let device_val = match connection {
        HardwareConnection::Connected(info) => {
            format!("{} · {}", usb_id_string(), short_hidraw_name(&info.path))
        }
        HardwareConnection::PermissionDenied(diag) => format!(
            "{} · {}",
            usb_id_string(),
            short_hidraw_name(&diag.device_path)
        ),
        HardwareConnection::Disconnected => "—".to_string(),
    };

    let renderer_val = renderer_backend.short_label().to_string();
    let preview_val = if live_preview_enabled {
        s.live_preview_enabled.to_string()
    } else {
        s.live_preview_disabled.to_string()
    };

    row![
        telemetry_card(s.card_firmware, firmware_val),
        telemetry_card(s.card_device, device_val),
        telemetry_card(s.card_renderer, renderer_val),
        telemetry_card(s.card_live_preview, preview_val),
    ]
    .spacing(10)
    .width(Fill)
    .into()
}

/// Screen 5 right inspector rail (3 sections, zero unverified Stitch controls, no Draft footer).
pub fn view_inspector<'a>(s: Strings, data: SettingsViewData<'a>) -> Element<'a, Message> {
    let header = text(s.nav_settings)
        .size(16)
        .font(FONT_UI_SEMIBOLD)
        .color(AG_TEXT);

    let hardware_section = view_hardware_diagnostics(s, &data);
    let preferences_section = view_app_preferences(s, &data);
    let maintenance_section = view_maintenance_and_about(s, &data);

    let body = column![
        hardware_section,
        divider(),
        preferences_section,
        divider(),
        maintenance_section,
    ]
    .spacing(14)
    .width(Fill);

    let inspector_col = column![header, scrollable(body).height(Fill)]
        .spacing(14)
        .height(Fill);

    container(inspector_col)
        .width(Length::Fixed(376.0))
        .height(Fill)
        .padding(20)
        .style(theme::inspector_panel)
        .into()
}

fn view_hardware_diagnostics<'a>(s: Strings, data: &SettingsViewData<'a>) -> Element<'a, Message> {
    let section_title = text(s.settings_hardware_section)
        .size(12)
        .font(FONT_UI_SEMIBOLD)
        .color(AG_TEXT_MUTED);

    let firmware_raw = match data.connection {
        HardwareConnection::Connected(info) => info.firmware.raw_csv.clone(),
        HardwareConnection::Disconnected | HardwareConnection::PermissionDenied(_) => {
            "—".to_string()
        }
    };

    let hidraw_path = match data.connection {
        HardwareConnection::Connected(info) => info.path.clone(),
        HardwareConnection::PermissionDenied(diag) => diag.device_path.clone(),
        HardwareConnection::Disconnected => "—".to_string(),
    };

    let (sync_color, sync_label) = match status_pill(data.connection, data.sync_state) {
        StatusPillKind::Disconnected => (STATUS_ERROR, s.status_disconnected),
        StatusPillKind::PermissionDenied => (STATUS_ERROR, s.status_permission_denied),
        StatusPillKind::Unknown => (STATUS_WARN, s.status_unknown),
        StatusPillKind::OutOfSync => (STATUS_WARN, s.status_out_of_sync),
        StatusPillKind::Synced => (STATUS_SYNCED, s.status_synced),
    };

    let info_card = container(
        column![
            diagnostic_stacked_row(s.settings_firmware_label, firmware_raw),
            diagnostic_inline_row(s.settings_usb_id_label, usb_id_string()),
            diagnostic_inline_row(s.settings_hidraw_label, hidraw_path),
            row![
                text(s.settings_sync_state_label)
                    .size(12)
                    .font(FONT_UI)
                    .color(AG_TEXT_MUTED),
                space::horizontal(),
                row![
                    text("●").size(9).color(sync_color),
                    text(sync_label)
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(AG_TEXT),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .align_y(Alignment::Center)
            .width(Fill),
            diagnostic_stacked_row(
                s.settings_last_applied_label,
                data.last_applied_summary.clone()
            ),
        ]
        .spacing(8)
        .width(Fill),
    )
    .width(Fill)
    .padding(12)
    .style(theme::settings_card);

    let udev_card = view_udev_card(s, data);

    column![section_title, info_card, udev_card]
        .spacing(8)
        .width(Fill)
        .into()
}

fn view_udev_card<'a>(s: Strings, data: &SettingsViewData<'a>) -> Element<'a, Message> {
    let (dot_color, status_text, is_eacces, cmd_text) = match data.connection {
        HardwareConnection::Connected(_) => (
            STATUS_SYNCED,
            s.settings_udev_ok,
            false,
            udev_setup_command(),
        ),
        HardwareConnection::PermissionDenied(diag) => (
            STATUS_ERROR,
            s.settings_udev_eacces,
            true,
            diag.setup_command(),
        ),
        HardwareConnection::Disconnected => (
            STATUS_WARN,
            s.settings_udev_disconnected,
            false,
            udev_setup_command(),
        ),
    };

    let show_cmd = is_eacces || data.udev_command_expanded;

    let mut recheck_btn = button(
        container(text(s.udev_recheck).size(11).font(FONT_UI_MEDIUM))
            .id(Id::new(SETTINGS_RECHECK_ID)),
    )
    .padding(Padding::from([5, 10]))
    .style(theme::secondary_button(!data.locked));
    if !data.locked {
        recheck_btn = recheck_btn.on_press(Message::RecheckHardware);
    }

    let header_row = row![
        column![
            text(s.settings_udev_title)
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(AG_TEXT),
            row![
                text("●").size(9).color(dot_color),
                text(status_text).size(11).font(FONT_MONO).color(dot_color),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(2),
        space::horizontal(),
        recheck_btn,
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let mut card_col = column![header_row].spacing(8).width(Fill);

    if !is_eacces {
        let toggle_label = if data.udev_command_expanded {
            s.settings_udev_hide_cmd
        } else {
            s.settings_udev_show_cmd
        };
        let toggle_btn = button(text(toggle_label).size(11).font(FONT_UI_MEDIUM))
            .padding(Padding::from([4, 8]))
            .style(theme::secondary_button(true))
            .on_press(Message::ToggleUdevDetails);
        card_col = card_col.push(toggle_btn);
    }

    if show_cmd {
        let copy_label = if data.udev_command_copied {
            s.udev_copied
        } else {
            s.udev_copy_command
        };
        let copy_btn = button(
            container(text(copy_label).size(11).font(FONT_UI_MEDIUM))
                .id(Id::new(SETTINGS_COPY_UDEV_ID)),
        )
        .padding(Padding::from([5, 10]))
        .style(theme::secondary_button(true))
        .on_press(Message::CopyUdevCommand);

        let cmd_well = container(text(cmd_text).size(10).font(FONT_MONO).color(AG_TEXT_MUTED))
            .width(Fill)
            .padding(8)
            .style(theme::settings_well);

        card_col = card_col.push(cmd_well).push(copy_btn);
    }

    let card_style: fn(&iced::Theme) -> container::Style = match data.connection {
        HardwareConnection::Connected(_) => theme::udev_ok_card,
        HardwareConnection::PermissionDenied(_) => theme::error_banner_container,
        HardwareConnection::Disconnected => theme::settings_card,
    };

    container(card_col)
        .width(Fill)
        .padding(12)
        .style(card_style)
        .into()
}

fn view_app_preferences<'a>(s: Strings, data: &SettingsViewData<'a>) -> Element<'a, Message> {
    let section_title = text(s.settings_preferences_section)
        .size(12)
        .font(FONT_UI_SEMIBOLD)
        .color(AG_TEXT_MUTED);

    // 1. Live Preview toggle (persists immediately to state.json)
    let mut preview_toggle = toggler(data.live_preview_enabled)
        .size(20)
        .style(theme::pill_toggler);
    if !data.locked {
        preview_toggle = preview_toggle.on_toggle(Message::SetLivePreviewEnabled);
    }

    let preview_card = container(
        row![
            column![
                text(s.settings_live_preview_label)
                    .size(13)
                    .font(FONT_UI_MEDIUM)
                    .color(AG_TEXT),
                text(s.settings_live_preview_desc)
                    .size(11)
                    .font(FONT_UI)
                    .color(AG_TEXT_MUTED),
            ]
            .spacing(3)
            .width(Fill),
            container(preview_toggle).id(Id::new(SETTINGS_LIVE_PREVIEW_ID)),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill),
    )
    .width(Fill)
    .padding(12)
    .style(theme::settings_card);

    // 2. Language segmented toggle (Português (BR) / English (US))
    let pt_selected = data.locale == Locale::PtBr;
    let en_selected = data.locale == Locale::EnUs;

    let mut pt_btn = button(text(s.settings_lang_pt_br).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([8, 10]))
        .style(theme::segmented_button(pt_selected, data.locked));
    let mut en_btn = button(text(s.settings_lang_en_us).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([8, 10]))
        .style(theme::segmented_button(en_selected, data.locked));
    if !data.locked {
        pt_btn = pt_btn.on_press(Message::SetLocale(Locale::PtBr));
        en_btn = en_btn.on_press(Message::SetLocale(Locale::EnUs));
    }

    let language_block = column![
        text(s.settings_language_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        row![pt_btn, en_btn].spacing(6).width(Fill),
    ]
    .spacing(6)
    .width(Fill);

    // 3. Config Directory path + Copy Path button
    let copy_path_label = if data.config_path_copied {
        s.settings_path_copied
    } else {
        s.settings_copy_path
    };
    let copy_path_btn = button(
        container(text(copy_path_label).size(11).font(FONT_UI_MEDIUM))
            .id(Id::new(SETTINGS_COPY_PATH_ID)),
    )
    .padding(Padding::from([5, 10]))
    .style(theme::secondary_button(true))
    .on_press(Message::CopyConfigPath);

    let config_dir_card = container(
        column![
            row![
                text(s.settings_config_dir_label)
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(AG_TEXT_MUTED),
                space::horizontal(),
                copy_path_btn,
            ]
            .align_y(Alignment::Center)
            .width(Fill),
            container(
                text(data.config_dir.clone())
                    .size(11)
                    .font(FONT_MONO)
                    .color(AG_TEXT),
            )
            .width(Fill)
            .padding(8)
            .style(theme::settings_well),
        ]
        .spacing(8)
        .width(Fill),
    )
    .width(Fill)
    .padding(12)
    .style(theme::settings_card);

    // 4. Graphics Backend readout (wgpu (GPU) vs tiny-skia (CPU fallback))
    let renderer_card = container(diagnostic_inline_row(
        s.settings_renderer_label,
        data.renderer_backend.detailed_label().to_string(),
    ))
    .width(Fill)
    .padding(12)
    .style(theme::settings_card);

    column![
        section_title,
        preview_card,
        language_block,
        config_dir_card,
        renderer_card,
    ]
    .spacing(10)
    .width(Fill)
    .into()
}

fn view_maintenance_and_about<'a>(s: Strings, data: &SettingsViewData<'a>) -> Element<'a, Message> {
    let section_title = text(s.settings_maintenance_section)
        .size(12)
        .font(FONT_UI_SEMIBOLD)
        .color(AG_TEXT_MUTED);

    let reset_label = if data.factory_resetting {
        s.settings_factory_resetting
    } else {
        s.settings_factory_reset_button
    };
    let mut reset_btn = button(text(reset_label).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([9, 12]))
        .style(theme::danger_outline_button(data.can_factory_reset));
    if data.can_factory_reset {
        reset_btn = reset_btn.on_press(Message::RequestFactoryReset);
    }

    let maintenance_card = container(
        column![
            reset_btn,
            text(s.settings_factory_reset_hint)
                .size(11)
                .font(FONT_UI)
                .color(AG_TEXT_MUTED),
        ]
        .spacing(8)
        .width(Fill),
    )
    .width(Fill)
    .padding(12)
    .style(theme::settings_card);

    let about_card = container(
        column![
            text(s.settings_about_title)
                .size(12)
                .font(FONT_UI_SEMIBOLD)
                .color(AG_TEXT),
            diagnostic_inline_row(s.settings_version_label, format!("v{APP_VERSION}")),
            diagnostic_stacked_row(s.settings_repository_label, APP_REPOSITORY.to_string()),
            diagnostic_inline_row(s.settings_license_label, "MIT".to_string()),
            column![
                text(s.settings_fonts_label)
                    .size(11)
                    .font(FONT_UI)
                    .color(AG_TEXT_MUTED),
                text(s.settings_fonts_license)
                    .size(11)
                    .font(FONT_UI)
                    .color(AG_TEXT),
                text("THIRD_PARTY_LICENSES.md")
                    .size(11)
                    .font(FONT_MONO)
                    .color(AG_TEXT_MUTED),
            ]
            .spacing(2)
            .width(Fill),
        ]
        .spacing(8)
        .width(Fill),
    )
    .width(Fill)
    .padding(12)
    .style(theme::settings_card);

    column![section_title, maintenance_card, about_card]
        .spacing(10)
        .width(Fill)
        .into()
}

/// Centered dark obsidian confirmation modal for software Factory Reset (`ui-spec.md` §3.3 #7).
pub fn view_factory_reset_modal<'a>(s: Strings) -> Element<'a, Message> {
    let cancel_btn = button(text(s.modal_cancel).size(12).font(FONT_UI_MEDIUM))
        .padding(Padding::from([9, 14]))
        .style(theme::secondary_button(true))
        .on_press(Message::CancelFactoryReset);

    let confirm_btn = button(
        text(s.modal_factory_reset_confirm)
            .size(12)
            .font(FONT_UI_SEMIBOLD),
    )
    .padding(Padding::from([9, 14]))
    .style(theme::danger_button(true))
    .on_press(Message::ConfirmFactoryReset);

    let dialog = container(
        column![
            text(s.modal_factory_reset_title)
                .size(16)
                .font(FONT_UI_SEMIBOLD)
                .color(AG_TEXT),
            text(s.modal_factory_reset_body)
                .size(13)
                .font(FONT_UI)
                .color(AG_TEXT_MUTED),
            row![space::horizontal(), cancel_btn, confirm_btn]
                .spacing(10)
                .align_y(Alignment::Center)
                .width(Fill),
        ]
        .spacing(16)
        .width(Fill),
    )
    .width(Length::Fixed(460.0))
    .padding(22)
    .style(theme::modal_card);

    opaque(
        container(dialog)
            .width(Fill)
            .height(Fill)
            .center_x(Fill)
            .center_y(Fill)
            .style(theme::modal_backdrop),
    )
}

fn diagnostic_inline_row<'a>(label: &'static str, value: String) -> Element<'a, Message> {
    row![
        text(label).size(12).font(FONT_UI).color(AG_TEXT_MUTED),
        space::horizontal(),
        text(value).size(12).font(FONT_MONO).color(AG_TEXT),
    ]
    .align_y(Alignment::Center)
    .width(Fill)
    .into()
}

fn diagnostic_stacked_row<'a>(label: &'static str, value: String) -> Element<'a, Message> {
    column![
        text(label).size(11).font(FONT_UI).color(AG_TEXT_MUTED),
        text(value).size(11).font(FONT_MONO).color(AG_TEXT),
    ]
    .spacing(2)
    .width(Fill)
    .into()
}

fn divider<'a>() -> Element<'a, Message> {
    container(space::horizontal())
        .width(Fill)
        .height(1)
        .style(theme::divider_rule)
        .into()
}

fn telemetry_card<'a>(label: &'static str, value: String) -> Element<'a, Message> {
    container(
        column![
            text(label).size(11).font(FONT_UI).color(AG_TEXT_MUTED),
            text(value).size(13).font(FONT_MONO).color(AG_TEXT),
        ]
        .spacing(4),
    )
    .width(Fill)
    .padding(Padding::from([10, 12]))
    .style(theme::card_container)
    .into()
}
