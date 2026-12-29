//! `Perfis` / `Profiles` sidebar state machine and view hierarchy.
//!
//! Matches `docs/design/ui-spec.md` §3.1.

use iced::widget::{
    Id, button, column, container, mouse_area, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Element, Fill, Padding};
use openhailstorm_core::domain::Profile;
use uuid::Uuid;

use crate::i18n::Strings;
use crate::macros::next_duplicate_label;
use crate::theme::{
    self, AG_TEXT, AG_TEXT_MUTED, FONT_MONO, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
    STATUS_SYNCED, STATUS_WARN,
};

pub const PROFILE_RENAME_INPUT_ID: &str = "profile-rename-input";

pub fn profile_menu_button_id(index: usize) -> String {
    format!("profile-menu-{index}")
}

#[derive(Debug, Clone)]
pub enum ProfileEvent {
    CreateNew,
    Import,
    Select(Uuid),
    ToggleMenu(Uuid),
    StartRename(Uuid),
    RenameInputChanged(String),
    CommitRename,
    CancelRename,
    Duplicate(Uuid),
    Export(Uuid),
    MoveUp(Uuid),
    MoveDown(Uuid),
    Delete(Uuid),
}

#[derive(Debug, Clone)]
pub(crate) enum ProfileEffect {
    None,
    CreateNew,
    Import,
    Select(Uuid),
    StartRename(Uuid),
    CommitRename { id: Uuid, name: String },
    Duplicate(Uuid),
    Export(Uuid),
    MoveUp(Uuid),
    MoveDown(Uuid),
    Delete(Uuid),
}

#[derive(Debug, Clone)]
struct ProfileRenameState {
    id: Uuid,
    buffer: String,
}

#[derive(Debug, Clone, Default)]
pub struct ProfilesUiState {
    open_menu: Option<Uuid>,
    rename: Option<ProfileRenameState>,
}

impl ProfilesUiState {
    pub(crate) fn close_transient(&mut self) {
        self.open_menu = None;
        self.rename = None;
    }

    pub(crate) fn is_renaming(&self) -> bool {
        self.rename.is_some()
    }

    pub(crate) fn cancel_transient(&mut self) -> bool {
        if self.rename.take().is_some() {
            return true;
        }
        self.open_menu.take().is_some()
    }

    pub(crate) fn start_rename(&mut self, id: Uuid, current_name: &str) {
        self.open_menu = None;
        self.rename = Some(ProfileRenameState {
            id,
            buffer: current_name.to_string(),
        });
    }

    pub(crate) fn update(&mut self, event: ProfileEvent) -> ProfileEffect {
        match event {
            ProfileEvent::CreateNew => {
                self.close_transient();
                ProfileEffect::CreateNew
            }
            ProfileEvent::Import => {
                self.close_transient();
                ProfileEffect::Import
            }
            ProfileEvent::Select(id) => {
                self.close_transient();
                ProfileEffect::Select(id)
            }
            ProfileEvent::ToggleMenu(id) => {
                self.rename = None;
                self.open_menu = if self.open_menu == Some(id) {
                    None
                } else {
                    Some(id)
                };
                ProfileEffect::None
            }
            ProfileEvent::StartRename(id) => ProfileEffect::StartRename(id),
            ProfileEvent::RenameInputChanged(value) => {
                if let Some(rename) = &mut self.rename {
                    rename.buffer = value;
                }
                ProfileEffect::None
            }
            ProfileEvent::CommitRename => match self.rename.take() {
                Some(rename) => ProfileEffect::CommitRename {
                    id: rename.id,
                    name: rename.buffer,
                },
                None => ProfileEffect::None,
            },
            ProfileEvent::CancelRename => {
                self.rename = None;
                ProfileEffect::None
            }
            ProfileEvent::Duplicate(id) => {
                self.close_transient();
                ProfileEffect::Duplicate(id)
            }
            ProfileEvent::Export(id) => {
                self.close_transient();
                ProfileEffect::Export(id)
            }
            ProfileEvent::MoveUp(id) => {
                self.open_menu = None;
                ProfileEffect::MoveUp(id)
            }
            ProfileEvent::MoveDown(id) => {
                self.open_menu = None;
                ProfileEffect::MoveDown(id)
            }
            ProfileEvent::Delete(id) => {
                self.close_transient();
                ProfileEffect::Delete(id)
            }
        }
    }
}

pub(crate) fn next_default_profile_name(prefix: &str, profiles: &[Profile]) -> String {
    for n in 2usize.. {
        let candidate = format!("{prefix} {n}");
        if !profiles.iter().any(|p| p.name == candidate) {
            return candidate;
        }
    }
    format!("{prefix} 2")
}

pub(crate) fn next_duplicate_profile_name(
    base_name: &str,
    suffix: &str,
    profiles: &[Profile],
) -> String {
    next_duplicate_label(base_name, suffix, |candidate| {
        profiles.iter().any(|p| p.name == candidate)
    })
}

pub(crate) struct ProfilesSectionParams<'a> {
    pub profiles: &'a [Profile],
    pub active_id: Uuid,
    pub active_dirty: bool,
    pub synced_profile_id: Option<Uuid>,
    pub locked: bool,
    pub dialog_open: bool,
    pub strings: Strings,
}

pub(crate) fn view_profiles_section<'a>(
    state: &'a ProfilesUiState,
    params: ProfilesSectionParams<'a>,
) -> Element<'a, ProfileEvent> {
    let ProfilesSectionParams {
        profiles,
        active_id,
        active_dirty,
        synced_profile_id,
        locked,
        dialog_open,
        strings: s,
    } = params;
    let can_file_io = !locked && !dialog_open;

    let mut new_btn = button(text(s.profiles_new).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([4, 7]))
        .style(theme::sidebar_button(!locked));
    if !locked {
        new_btn = new_btn.on_press(ProfileEvent::CreateNew);
    }

    let mut import_btn = button(text(s.profiles_import).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([4, 7]))
        .style(theme::sidebar_button(can_file_io));
    if can_file_io {
        import_btn = import_btn.on_press(ProfileEvent::Import);
    }

    let header = row![
        text(s.profiles_header)
            .size(11)
            .font(FONT_UI_SEMIBOLD)
            .color(AG_TEXT_MUTED),
        space::horizontal(),
        row![new_btn, import_btn].spacing(4),
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let count = profiles.len();
    let mut list = column![].spacing(4).width(Fill);

    for (idx, profile) in profiles.iter().enumerate() {
        let is_active = profile.id == active_id;
        let is_dirty = is_active && active_dirty;
        let is_synced = synced_profile_id == Some(profile.id);
        let menu_open = state.open_menu == Some(profile.id);
        let rename_buf = state
            .rename
            .as_ref()
            .filter(|r| r.id == profile.id)
            .map(|r| r.buffer.as_str());

        if let Some(buf) = rename_buf {
            let valid = !buf.trim().is_empty();
            let input = text_input("", buf)
                .id(PROFILE_RENAME_INPUT_ID)
                .on_input(ProfileEvent::RenameInputChanged)
                .on_submit(ProfileEvent::CommitRename)
                .size(12)
                .font(FONT_UI)
                .padding(Padding::from([5, 8]))
                .style(theme::hex_text_input(valid));

            let mut ok_btn = button(text("✓").size(11).font(FONT_MONO))
                .padding(Padding::from([5, 7]))
                .style(theme::sidebar_button(valid && !locked));
            if valid && !locked {
                ok_btn = ok_btn.on_press(ProfileEvent::CommitRename);
            }

            let cancel_btn = button(text("×").size(11).font(FONT_MONO))
                .padding(Padding::from([5, 7]))
                .style(theme::sidebar_button(true))
                .on_press(ProfileEvent::CancelRename);

            list = list.push(
                row![input, ok_btn, cancel_btn]
                    .spacing(4)
                    .align_y(Alignment::Center)
                    .width(Fill),
            );
            continue;
        }

        let mut row_items = row![
            text(&profile.name)
                .size(13)
                .font(if is_active { FONT_UI_MEDIUM } else { FONT_UI })
                .color(if is_active { AG_TEXT } else { AG_TEXT_MUTED }),
            space::horizontal(),
        ]
        .align_y(Alignment::Center)
        .spacing(5);

        if is_dirty {
            row_items = row_items.push(text("●").size(9).color(STATUS_WARN));
        }
        if is_synced {
            row_items = row_items.push(text("●").size(9).color(STATUS_SYNCED));
        }

        let mut select_btn = button(row_items)
            .width(Fill)
            .padding(Padding::from([8, 10]))
            .style(theme::nav_button(is_active));
        if !locked {
            select_btn = select_btn.on_press(ProfileEvent::Select(profile.id));
        }

        let mut select_area = mouse_area(select_btn);
        if !locked {
            select_area = select_area.on_right_press(ProfileEvent::ToggleMenu(profile.id));
        }

        let mut menu_btn = button(text("···").size(12).font(FONT_MONO))
            .padding(Padding::from([7, 7]))
            .style(theme::nav_button(menu_open));
        if !locked {
            menu_btn = menu_btn.on_press(ProfileEvent::ToggleMenu(profile.id));
        }

        let menu_trigger = container(menu_btn).id(Id::from(profile_menu_button_id(idx)));

        let mut entry = column![
            row![select_area, menu_trigger]
                .spacing(4)
                .align_y(Alignment::Center)
                .width(Fill)
        ]
        .spacing(4)
        .width(Fill);

        if menu_open {
            let can_move_up = idx > 0 && !locked;
            let can_move_down = idx + 1 < count && !locked;
            let can_delete = count > 1 && !locked;

            let mut rename_btn = button(text(s.profile_rename).size(11).font(FONT_UI))
                .width(Fill)
                .padding(Padding::from([5, 8]))
                .style(theme::secondary_button(!locked));
            let mut dup_btn = button(text(s.profile_duplicate).size(11).font(FONT_UI))
                .width(Fill)
                .padding(Padding::from([5, 8]))
                .style(theme::secondary_button(!locked));
            let mut export_btn = button(text(s.profile_export).size(11).font(FONT_UI))
                .width(Fill)
                .padding(Padding::from([5, 8]))
                .style(theme::secondary_button(can_file_io));
            let mut up_btn = button(text(s.profile_move_up).size(11).font(FONT_UI))
                .width(Fill)
                .padding(Padding::from([5, 8]))
                .style(theme::secondary_button(can_move_up));
            let mut down_btn = button(text(s.profile_move_down).size(11).font(FONT_UI))
                .width(Fill)
                .padding(Padding::from([5, 8]))
                .style(theme::secondary_button(can_move_down));
            let mut delete_btn = button(text(s.profile_delete).size(11).font(FONT_UI_MEDIUM))
                .width(Fill)
                .padding(Padding::from([5, 8]))
                .style(theme::danger_button(can_delete));

            if !locked {
                rename_btn = rename_btn.on_press(ProfileEvent::StartRename(profile.id));
                dup_btn = dup_btn.on_press(ProfileEvent::Duplicate(profile.id));
            }
            if can_file_io {
                export_btn = export_btn.on_press(ProfileEvent::Export(profile.id));
            }
            if can_move_up {
                up_btn = up_btn.on_press(ProfileEvent::MoveUp(profile.id));
            }
            if can_move_down {
                down_btn = down_btn.on_press(ProfileEvent::MoveDown(profile.id));
            }
            if can_delete {
                delete_btn = delete_btn.on_press(ProfileEvent::Delete(profile.id));
            }

            let menu_card = container(
                column![
                    row![rename_btn, dup_btn].spacing(4).width(Fill),
                    row![up_btn, down_btn].spacing(4).width(Fill),
                    export_btn,
                    delete_btn,
                ]
                .spacing(4)
                .width(Fill),
            )
            .width(Fill)
            .padding(6)
            .style(theme::sidebar_menu_card);

            entry = entry.push(menu_card);
        }

        list = list.push(entry);
    }

    column![
        header,
        scrollable(list).height(Fill).style(theme::dark_scrollable),
    ]
    .spacing(8)
    .height(Fill)
    .into()
}
