//! Screen 4 (`Macros`) inspector view hierarchy and dedicated Mouse Capture Box canvas.

use hhailstorm_core::domain::{
    Layer, MAX_MACRO_EVENTS, MAX_MACRO_SLOTS, MIN_MACRO_REPEAT_COUNT, Macro, MacroError,
    MacroInput, MacroLibrary, MacroMouseButton, PlaybackMode, ProfileLayers,
};
use hhailstorm_core::hid_keys::{hid_usage_label, search_hid_keys};
use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Stroke, Text};
use iced::widget::{
    Canvas, Id, button, column, container, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Color, Element, Fill, Length, Padding, Point, Rectangle, Size};
use uuid::Uuid;

use super::{AddEventKind, MacrosEvent, MacrosState, PlaybackModeChoice, RecordingDelayMode};
use crate::i18n::Strings;
use crate::stage::rounded_rect_path;
use crate::theme::{
    self, AG_BORDER_STRONG, AG_INPUT, AG_TEXT, AG_TEXT_MUTED, FONT_MONO, FONT_UI, FONT_UI_MEDIUM,
    FONT_UI_SEMIBOLD, STATUS_ERROR, STATUS_WARN,
};

pub const MACRO_MOUSE_CAPTURE_ID: &str = "macro-mouse-capture-box";
const MACRO_RENAME_INPUT_ID: &str = "macro-rename-input";
const MACRO_FIXED_DELAY_INPUT_ID: &str = "macro-fixed-delay-input";
const MACRO_REPEAT_COUNT_INPUT_ID: &str = "macro-repeat-count-input";
const MACRO_ADD_EVENT_SEARCH_ID: &str = "macro-add-event-search";
const MACRO_ADD_EVENT_DELAY_ID: &str = "macro-add-event-delay";

pub(crate) fn view_inspector<'a>(
    state: &'a MacrosState,
    library: &'a MacroLibrary,
    layers: &'a ProfileLayers,
    s: Strings,
    locked: bool,
) -> (Element<'a, MacrosEvent>, Element<'a, MacrosEvent>) {
    let recording = state.recorder.active;
    let edit_locked = locked || recording;

    // 1. Header: Editor de Macros + (+ Nova) + (Gravar / Parar)
    let mut new_btn = button(text(s.mac_new).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 9]))
        .style(theme::secondary_button(!edit_locked));
    if !edit_locked {
        new_btn = new_btn.on_press(MacrosEvent::NewMacro);
    }

    let at_event_cap = state
        .working
        .as_ref()
        .is_some_and(|w| w.events.len() >= MAX_MACRO_EVENTS);
    let can_toggle_record = !locked && (recording || !at_event_cap);
    let record_label = if recording { s.mac_stop } else { s.mac_record };
    let mut record_btn = button(text(record_label).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 10]))
        .style(move |t, st| {
            if recording {
                theme::danger_button(can_toggle_record)(t, st)
            } else {
                theme::secondary_button(can_toggle_record)(t, st)
            }
        });
    if can_toggle_record {
        record_btn = record_btn.on_press(MacrosEvent::ToggleRecording);
    }

    let header = row![
        text(s.mac_title)
            .size(16)
            .font(FONT_UI_SEMIBOLD)
            .color(AG_TEXT),
        space::horizontal(),
        new_btn,
        record_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill)
    .into();

    let mut body = column![].spacing(12).width(Fill);

    // 2. Macro Library List
    body = body.push(view_library_section(state, library, s, edit_locked));

    if let Some(err) = &state.validation_error {
        let msg = match err {
            MacroError::EmptyEvents => s.mac_validation_empty_events.to_string(),
            MacroError::EmptyName => s.mac_validation_empty_name.to_string(),
            other => other.to_string(),
        };
        body = body.push(
            container(text(msg).size(11).font(FONT_UI_MEDIUM).color(STATUS_ERROR))
                .width(Fill)
                .padding(Padding::from([8, 10]))
                .style(theme::error_banner_container),
        );
    }

    if let Some(working) = &state.working {
        // 3. Profile Trigger Card
        body = body.push(view_triggers_card(state, working, layers, s, edit_locked));

        // 4. Recording Bar (visible while recording)
        if recording {
            body = body.push(view_recording_bar(state, working, s, locked));
        }

        // 5. Event Sequence Card
        body = body.push(view_event_sequence(state, working, s, edit_locked));

        // 6. 4-Way Playback Mode Selector
        body = body.push(view_playback_mode_section(state, working, s, edit_locked));
    }

    (header, body.into())
}

fn view_library_section<'a>(
    state: &'a MacrosState,
    library: &'a MacroLibrary,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let mut list_items: Vec<(Uuid, String, usize, bool)> = library
        .ordered()
        .into_iter()
        .map(|m| {
            if state.selected_id == Some(m.id)
                && let Some(w) = &state.working
            {
                (m.id, w.name.clone(), w.events.len(), w != m)
            } else {
                (m.id, m.name.clone(), m.events.len(), false)
            }
        })
        .collect();

    if state.is_new_unsaved
        && let Some(w) = &state.working
    {
        list_items.push((w.id, w.name.clone(), w.events.len(), true));
    }

    let mut rows = column![].spacing(4).width(Fill);
    if list_items.is_empty() {
        rows = rows.push(
            text(s.mac_library_empty)
                .size(12)
                .font(FONT_UI)
                .color(AG_TEXT_MUTED),
        );
    } else {
        for (id, name, event_count, dirty) in list_items {
            let is_selected = state.selected_id == Some(id);
            let rename_buf = state
                .rename
                .as_ref()
                .filter(|r| r.id == id)
                .map(|r| r.buffer.as_str());

            let row_el: Element<'a, MacrosEvent> = if let Some(buf) = rename_buf {
                let valid = !buf.trim().is_empty();
                let input = text_input("", buf)
                    .id(MACRO_RENAME_INPUT_ID)
                    .on_input(MacrosEvent::RenameInputChanged)
                    .on_submit(MacrosEvent::CommitRename)
                    .size(12)
                    .font(FONT_UI)
                    .padding(Padding::from([5, 8]))
                    .style(theme::hex_text_input(valid));

                let ok_btn = button(text("✓").size(11).font(FONT_MONO))
                    .padding(Padding::from([5, 8]))
                    .style(theme::secondary_button(valid))
                    .on_press(MacrosEvent::CommitRename);

                let cancel_btn = button(text("×").size(11).font(FONT_MONO))
                    .padding(Padding::from([5, 8]))
                    .style(theme::secondary_button(true))
                    .on_press(MacrosEvent::CancelRename);

                row![input, ok_btn, cancel_btn]
                    .spacing(4)
                    .align_y(Alignment::Center)
                    .width(Fill)
                    .into()
            } else {
                let mut select_row = row![text(name).size(12).font(if is_selected {
                    FONT_UI_MEDIUM
                } else {
                    FONT_UI
                }),]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Fill);

                if dirty {
                    select_row = select_row.push(text("●").size(9).color(STATUS_WARN));
                }
                select_row = select_row.push(space::horizontal()).push(
                    text(format!("{event_count}/{MAX_MACRO_EVENTS}"))
                        .size(11)
                        .font(FONT_MONO)
                        .color(AG_TEXT_MUTED),
                );

                let mut select_btn = button(select_row)
                    .width(Fill)
                    .padding(Padding::from([7, 9]))
                    .style(theme::effect_tile_button(is_selected, locked));
                if !locked {
                    select_btn = select_btn.on_press(MacrosEvent::SelectMacro(id));
                }

                let mut rename_btn = button(text(s.mac_rename).size(10).font(FONT_UI))
                    .padding(Padding::from([4, 6]))
                    .style(theme::secondary_button(!locked));
                let mut dup_btn = button(text(s.mac_duplicate).size(10).font(FONT_UI))
                    .padding(Padding::from([4, 6]))
                    .style(theme::secondary_button(
                        !locked && !state.is_new_unsaved_id(id),
                    ));
                let mut del_btn = button(text(s.mac_delete).size(10).font(FONT_UI))
                    .padding(Padding::from([4, 6]))
                    .style(theme::danger_button(!locked));

                if !locked {
                    rename_btn = rename_btn.on_press(MacrosEvent::StartRename(id));
                    if !state.is_new_unsaved_id(id) {
                        dup_btn = dup_btn.on_press(MacrosEvent::DuplicateMacro(id));
                    }
                    del_btn = del_btn.on_press(MacrosEvent::RequestDeleteMacro(id));
                }

                column![
                    select_btn,
                    row![space::horizontal(), rename_btn, dup_btn, del_btn].spacing(4),
                ]
                .spacing(4)
                .width(Fill)
                .into()
            };

            rows = rows.push(row_el);
        }
    }

    column![
        text(s.mac_library_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        container(scrollable(rows).height(Length::Fixed(82.0)))
            .width(Fill)
            .padding(8)
            .style(theme::recessed_card_container),
    ]
    .spacing(6)
    .width(Fill)
    .into()
}

fn view_triggers_card<'a>(
    state: &'a MacrosState,
    working: &Macro,
    layers: &ProfileLayers,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let used_slots = layers.used_macro_slot_count();
    let slots_full = used_slots >= MAX_MACRO_SLOTS;
    let triggers = layers.keys_bound_to_macro(working.id);

    let header = row![
        text(s.mac_assigned_label)
            .size(11)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        space::horizontal(),
        text(format!(
            "{used_slots} / {MAX_MACRO_SLOTS} {}",
            s.kb_macro_budget_suffix
        ))
        .size(11)
        .font(FONT_MONO)
        .color(if slots_full { STATUS_WARN } else { AG_TEXT }),
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let mut content = column![header].spacing(8).width(Fill);

    if triggers.is_empty() {
        content = content.push(
            text(s.mac_assigned_none)
                .size(11)
                .font(FONT_UI)
                .color(AG_TEXT_MUTED),
        );
    } else {
        let mut chips_col = column![].spacing(4).width(Fill);
        for chunk in triggers.chunks(2) {
            let mut r = row![].spacing(6).width(Fill);
            for &(layer, key) in chunk {
                let layer_tag = match layer {
                    Layer::Base => s.kb_layer_base_short,
                    Layer::Fn => s.kb_layer_fn_short,
                };
                let mut unbind_btn = button(text("×").size(11).font(FONT_MONO).color(STATUS_WARN))
                    .padding(Padding::from([1, 5]))
                    .style(theme::secondary_button(!locked));
                if !locked {
                    unbind_btn = unbind_btn.on_press(MacrosEvent::UnbindTriggerKey(layer, key));
                }
                let chip = container(
                    row![
                        text(format!("{layer_tag} · {}", key.meta().label))
                            .size(11)
                            .font(FONT_MONO)
                            .color(AG_TEXT),
                        space::horizontal(),
                        unbind_btn,
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center)
                    .width(Fill),
                )
                .width(Fill)
                .padding(Padding::from([4, 6]))
                .style(theme::trigger_chip_container);
                r = r.push(chip);
            }
            if chunk.len() == 1 {
                r = r.push(space::horizontal().width(Fill));
            }
            chips_col = chips_col.push(r);
        }
        content = content.push(chips_col);
    }

    let mut base_btn = button(text(s.kb_layer_base_short).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([6, 10]))
        .style(theme::segmented_button(
            state.target_layer == Layer::Base,
            locked,
        ));
    let mut fn_btn = button(text(s.kb_layer_fn_short).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([6, 10]))
        .style(theme::segmented_button(
            state.target_layer == Layer::Fn,
            locked,
        ));
    if !locked {
        base_btn = base_btn.on_press(MacrosEvent::SetTargetLayer(Layer::Base));
        fn_btn = fn_btn.on_press(MacrosEvent::SetTargetLayer(Layer::Fn));
    }

    let can_pick = !locked && (state.picking_trigger_key || !slots_full);
    let pick_label = if state.picking_trigger_key {
        s.mac_cancel_pick
    } else {
        s.mac_assign_key
    };
    let mut pick_btn = button(text(pick_label).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([6, 10]))
        .style(theme::capture_button(state.picking_trigger_key, !can_pick));
    if can_pick {
        pick_btn = pick_btn.on_press(MacrosEvent::TogglePickTriggerKey);
    }

    content = content.push(
        row![base_btn, fn_btn, pick_btn]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill),
    );

    if slots_full && !state.picking_trigger_key {
        content = content.push(
            text(s.mac_slots_full_hint)
                .size(10)
                .font(FONT_UI_MEDIUM)
                .color(STATUS_WARN),
        );
    }

    container(content)
        .width(Fill)
        .padding(10)
        .style(theme::recessed_card_container)
        .into()
}

fn view_recording_bar<'a>(
    state: &'a MacrosState,
    working: &Macro,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let mut stop_btn = button(text(s.mac_stop_recording).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 10]))
        .style(theme::danger_button(!locked));
    if !locked {
        stop_btn = stop_btn.on_press(MacrosEvent::StopRecording);
    }

    let top_row = row![
        text("●").size(10).color(STATUS_ERROR),
        text(s.mac_recording_indicator)
            .size(12)
            .font(FONT_UI_SEMIBOLD)
            .color(STATUS_ERROR),
        text(format!(
            "{} / {MAX_MACRO_EVENTS} {}",
            working.events.len(),
            s.mac_events_unit
        ))
        .size(11)
        .font(FONT_MONO)
        .color(AG_TEXT),
        space::horizontal(),
        stop_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);

    let mut real_btn = button(text(s.mac_delay_real).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([6, 8]))
        .style(theme::segmented_button(
            state.recorder.delay_mode == RecordingDelayMode::RealTiming,
            locked,
        ));
    let mut fixed_btn = button(text(s.mac_delay_fixed).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([6, 8]))
        .style(theme::segmented_button(
            state.recorder.delay_mode == RecordingDelayMode::FixedDelay,
            locked,
        ));
    if !locked {
        real_btn = real_btn.on_press(MacrosEvent::SetDelayMode(RecordingDelayMode::RealTiming));
        fixed_btn = fixed_btn.on_press(MacrosEvent::SetDelayMode(RecordingDelayMode::FixedDelay));
    }

    let mut delay_row = row![real_btn, fixed_btn]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Fill);

    if state.recorder.delay_mode == RecordingDelayMode::FixedDelay {
        let fixed_input = text_input("20", &state.recorder.fixed_delay_input)
            .id(MACRO_FIXED_DELAY_INPUT_ID)
            .on_input(MacrosEvent::FixedDelayChanged)
            .width(Length::Fixed(56.0))
            .size(11)
            .font(FONT_MONO)
            .padding(Padding::from([5, 6]))
            .style(theme::hex_text_input(true));
        delay_row = delay_row
            .push(fixed_input)
            .push(text("ms").size(11).font(FONT_MONO).color(AG_TEXT_MUTED));
    }

    let mouse_box = container(
        Canvas::new(MouseCaptureCanvas {
            hint: s.mac_mouse_capture_hint,
            active: state.recorder.active && !locked,
        })
        .width(Fill)
        .height(Length::Fixed(52.0)),
    )
    .id(Id::new(MACRO_MOUSE_CAPTURE_ID))
    .width(Fill);

    container(
        column![top_row, delay_row, mouse_box]
            .spacing(8)
            .width(Fill),
    )
    .width(Fill)
    .padding(10)
    .style(theme::recording_bar_container)
    .into()
}

fn view_event_sequence<'a>(
    state: &'a MacrosState,
    working: &'a Macro,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let header = row![
        text(s.mac_sequence_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        space::horizontal(),
        text(format!(
            "{} / {MAX_MACRO_EVENTS} {}",
            working.events.len(),
            s.mac_events_unit
        ))
        .size(11)
        .font(FONT_MONO)
        .color(AG_TEXT),
    ]
    .width(Fill);

    let mut list_col = column![].spacing(4).width(Fill);
    if working.events.is_empty() {
        list_col = list_col.push(
            text(s.mac_sequence_empty)
                .size(11)
                .font(FONT_UI)
                .color(AG_TEXT_MUTED),
        );
    } else {
        let total = working.events.len();
        for (idx, ev) in working.events.iter().enumerate() {
            let dir = if ev.pressed { "↓" } else { "↑" };
            let target = match ev.input {
                MacroInput::Key { usage } => hid_usage_label(usage),
                MacroInput::Mouse { button } => s.macro_mouse_name(button).to_string(),
            };
            let delay_str = state
                .delay_inputs
                .get(idx)
                .map(String::as_str)
                .unwrap_or("0");

            let mut delay_input = text_input("0", delay_str)
                .width(Length::Fixed(52.0))
                .size(11)
                .font(FONT_MONO)
                .padding(Padding::from([4, 6]))
                .style(theme::hex_text_input(true));
            if !locked {
                delay_input = delay_input.on_input(move |v| MacrosEvent::EventDelayChanged(idx, v));
            }

            let can_up = !locked && idx > 0;
            let can_down = !locked && idx + 1 < total;
            let mut up_btn = button(text("↑").size(10).font(FONT_MONO))
                .padding(Padding::from([3, 6]))
                .style(theme::secondary_button(can_up));
            let mut down_btn = button(text("↓").size(10).font(FONT_MONO))
                .padding(Padding::from([3, 6]))
                .style(theme::secondary_button(can_down));
            let mut del_btn = button(text("×").size(10).font(FONT_MONO))
                .padding(Padding::from([3, 6]))
                .style(theme::danger_button(!locked));

            if can_up {
                up_btn = up_btn.on_press(MacrosEvent::MoveEventUp(idx));
            }
            if can_down {
                down_btn = down_btn.on_press(MacrosEvent::MoveEventDown(idx));
            }
            if !locked {
                del_btn = del_btn.on_press(MacrosEvent::DeleteEvent(idx));
            }

            list_col = list_col.push(
                row![
                    text(format!("{:02} · {dir} {target}", idx + 1))
                        .size(11)
                        .font(FONT_MONO)
                        .color(AG_TEXT),
                    space::horizontal(),
                    delay_input,
                    text("ms").size(10).font(FONT_MONO).color(AG_TEXT_MUTED),
                    up_btn,
                    down_btn,
                    del_btn,
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .width(Fill),
            );
        }
    }

    let can_add = !locked && working.events.len() < MAX_MACRO_EVENTS;
    let can_clear = !locked && !working.events.is_empty();

    let mut add_btn = button(text(s.mac_add_event).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([6, 8]))
        .style(theme::secondary_button(can_add));
    if can_add {
        add_btn = add_btn.on_press(MacrosEvent::ToggleAddEvent);
    }

    let mut clear_btn = button(text(s.mac_clear_events).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([6, 8]))
        .style(theme::danger_button(can_clear));
    if can_clear {
        clear_btn = clear_btn.on_press(MacrosEvent::ClearEvents);
    }

    let mut card_col = column![
        scrollable(list_col).height(Length::Fixed(92.0)),
        row![add_btn, clear_btn].spacing(6).width(Fill),
    ]
    .spacing(8)
    .width(Fill);

    if state.add_event.open && can_add {
        card_col = card_col.push(view_add_event_composer(state, s));
    }

    column![
        header,
        container(card_col)
            .width(Fill)
            .padding(8)
            .style(theme::recessed_card_container),
    ]
    .spacing(6)
    .width(Fill)
    .into()
}

fn view_add_event_composer<'a>(state: &'a MacrosState, s: Strings) -> Element<'a, MacrosEvent> {
    let comp = &state.add_event;
    let key_tab = button(text(s.mac_input_key).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([5, 8]))
        .style(theme::segmented_button(
            comp.kind == AddEventKind::Key,
            false,
        ))
        .on_press(MacrosEvent::SetAddEventKind(AddEventKind::Key));
    let mouse_tab = button(text(s.mac_input_mouse).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([5, 8]))
        .style(theme::segmented_button(
            comp.kind == AddEventKind::Mouse,
            false,
        ))
        .on_press(MacrosEvent::SetAddEventKind(AddEventKind::Mouse));

    let mut col = column![row![key_tab, mouse_tab].spacing(6).width(Fill)]
        .spacing(6)
        .width(Fill);

    match comp.kind {
        AddEventKind::Key => {
            let search = text_input(s.kb_search_placeholder, &comp.search)
                .id(MACRO_ADD_EVENT_SEARCH_ID)
                .on_input(MacrosEvent::AddEventSearchChanged)
                .size(11)
                .font(FONT_UI)
                .padding(Padding::from([5, 8]))
                .style(theme::hex_text_input(true));

            let matches = search_hid_keys(&comp.search);
            let mut key_rows = column![].spacing(4).width(Fill);
            for pair in matches.iter().take(24).collect::<Vec<_>>().chunks(2) {
                let mut r = row![].spacing(4).width(Fill);
                for entry in pair {
                    let selected = comp.key_usage == entry.usage;
                    r = r.push(
                        button(text(entry.label).size(10).font(FONT_MONO))
                            .width(Fill)
                            .padding(Padding::from([4, 6]))
                            .style(theme::effect_tile_button(selected, false))
                            .on_press(MacrosEvent::SetAddEventKeyUsage(entry.usage)),
                    );
                }
                if pair.len() == 1 {
                    r = r.push(space::horizontal().width(Fill));
                }
                key_rows = key_rows.push(r);
            }

            col = col
                .push(search)
                .push(scrollable(key_rows).height(Length::Fixed(56.0)));
        }
        AddEventKind::Mouse => {
            let mut r = row![].spacing(6).width(Fill);
            for btn in MacroMouseButton::ALL {
                let selected = comp.mouse_button == btn;
                r = r.push(
                    button(text(s.macro_mouse_name(btn)).size(11).font(FONT_UI_MEDIUM))
                        .width(Fill)
                        .padding(Padding::from([5, 6]))
                        .style(theme::segmented_button(selected, false))
                        .on_press(MacrosEvent::SetAddEventMouseButton(btn)),
                );
            }
            col = col.push(r);
        }
    }

    let down_btn = button(text(s.mac_event_down).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([5, 8]))
        .style(theme::segmented_button(comp.pressed, false))
        .on_press(MacrosEvent::SetAddEventPressed(true));
    let up_btn = button(text(s.mac_event_up).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([5, 8]))
        .style(theme::segmented_button(!comp.pressed, false))
        .on_press(MacrosEvent::SetAddEventPressed(false));

    let delay_input = text_input("20", &comp.delay_input)
        .id(MACRO_ADD_EVENT_DELAY_ID)
        .on_input(MacrosEvent::AddEventDelayChanged)
        .width(Length::Fixed(56.0))
        .size(11)
        .font(FONT_MONO)
        .padding(Padding::from([5, 6]))
        .style(theme::hex_text_input(true));

    let confirm_btn = button(
        text(s.mac_add_event_confirm)
            .size(11)
            .font(FONT_UI_SEMIBOLD),
    )
    .padding(Padding::from([5, 10]))
    .style(theme::primary_button(true))
    .on_press(MacrosEvent::ConfirmAddEvent);

    col = col
        .push(row![down_btn, up_btn].spacing(6).width(Fill))
        .push(
            row![
                delay_input,
                text("ms").size(11).font(FONT_MONO).color(AG_TEXT_MUTED),
                space::horizontal(),
                confirm_btn,
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill),
        );

    container(col)
        .width(Fill)
        .padding(8)
        .style(theme::inspector_card_container)
        .into()
}

fn view_playback_mode_section<'a>(
    state: &'a MacrosState,
    working: &Macro,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let modes = [
        (
            PlaybackModeChoice::PlayOnce,
            s.mac_mode_once,
            matches!(working.playback_mode, PlaybackMode::PlayOnce),
        ),
        (
            PlaybackModeChoice::Repeat,
            s.mac_mode_repeat,
            matches!(working.playback_mode, PlaybackMode::Repeat { .. }),
        ),
        (
            PlaybackModeChoice::WhileHeld,
            s.mac_mode_hold,
            matches!(working.playback_mode, PlaybackMode::WhileHeld),
        ),
        (
            PlaybackModeChoice::Toggle,
            s.mac_mode_toggle,
            matches!(working.playback_mode, PlaybackMode::Toggle),
        ),
    ];

    let mut seg_row = row![].spacing(4).width(Fill);
    for (choice, label, selected) in modes {
        let mut btn =
            button(
                text(label)
                    .size(11)
                    .font(if selected { FONT_UI_MEDIUM } else { FONT_UI }),
            )
            .width(Fill)
            .padding(Padding::from([7, 6]))
            .style(theme::segmented_button(selected, locked));
        if !locked {
            btn = btn.on_press(MacrosEvent::SelectPlaybackMode(choice));
        }
        seg_row = seg_row.push(btn);
    }

    let mut col = column![
        text(s.mac_playback_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        seg_row,
    ]
    .spacing(6)
    .width(Fill);

    if let PlaybackMode::Repeat { count } = working.playback_mode {
        let can_dec = !locked && count > MIN_MACRO_REPEAT_COUNT;
        let can_inc = !locked && count < u8::MAX;
        let mut dec_btn = button(text("−").size(12).font(FONT_MONO))
            .padding(Padding::from([5, 10]))
            .style(theme::secondary_button(can_dec));
        let mut inc_btn = button(text("+").size(12).font(FONT_MONO))
            .padding(Padding::from([5, 10]))
            .style(theme::secondary_button(can_inc));
        if can_dec {
            dec_btn = dec_btn.on_press(MacrosEvent::StepRepeatCount(-1));
        }
        if can_inc {
            inc_btn = inc_btn.on_press(MacrosEvent::StepRepeatCount(1));
        }

        let mut count_input = text_input("2", &state.repeat_count_input)
            .id(MACRO_REPEAT_COUNT_INPUT_ID)
            .width(Length::Fixed(58.0))
            .size(12)
            .font(FONT_MONO)
            .padding(Padding::from([5, 8]))
            .style(theme::hex_text_input(true));
        if !locked {
            count_input = count_input.on_input(MacrosEvent::RepeatCountChanged);
        }

        col = col.push(
            row![
                text(s.mac_repeat_label)
                    .size(11)
                    .font(FONT_UI)
                    .color(AG_TEXT_MUTED),
                space::horizontal(),
                dec_btn,
                count_input,
                inc_btn,
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill),
        );
    }

    col.into()
}

#[derive(Debug, Default)]
struct MouseCaptureCanvasState {
    hovered: bool,
    active_buttons: u8,
}

struct MouseCaptureCanvas {
    hint: &'static str,
    active: bool,
}

fn mouse_button_to_macro(button: mouse::Button) -> Option<(MacroMouseButton, u8)> {
    match button {
        mouse::Button::Left => Some((MacroMouseButton::Left, 0x01)),
        mouse::Button::Right => Some((MacroMouseButton::Right, 0x02)),
        mouse::Button::Middle => Some((MacroMouseButton::Middle, 0x04)),
        _ => None,
    }
}

impl canvas::Program<MacrosEvent> for MouseCaptureCanvas {
    type State = MouseCaptureCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<MacrosEvent>> {
        if !self.active {
            state.hovered = false;
            state.active_buttons = 0;
            return None;
        }

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                state.hovered = cursor.position_in(bounds).is_some();
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hovered = false;
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(btn)) => {
                let _local = cursor.position_in(bounds)?;
                let (macro_btn, mask) = mouse_button_to_macro(*btn)?;
                state.active_buttons |= mask;
                Some(
                    Action::publish(MacrosEvent::RecordedMouse {
                        button: macro_btn,
                        pressed: true,
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonReleased(btn)) => {
                let (macro_btn, mask) = mouse_button_to_macro(*btn)?;
                if state.active_buttons & mask != 0 {
                    state.active_buttons &= !mask;
                    return Some(
                        Action::publish(MacrosEvent::RecordedMouse {
                            button: macro_btn,
                            pressed: false,
                        })
                        .and_capture(),
                    );
                }
                None
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.active && cursor.position_in(bounds).is_some() {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let rect = Rectangle::new(
            Point::new(0.5, 0.5),
            Size::new(bounds.width - 1.0, bounds.height - 1.0),
        );
        let path = rounded_rect_path(rect, 8.0);
        frame.fill(&path, AG_INPUT);

        let border_col = if state.active_buttons != 0 {
            STATUS_WARN
        } else if state.hovered {
            STATUS_ERROR
        } else {
            AG_BORDER_STRONG
        };
        frame.stroke(
            &path,
            Stroke::default().with_color(border_col).with_width(1.2),
        );

        frame.fill_text(Text {
            content: self.hint.to_string(),
            position: Point::new(bounds.width * 0.5, bounds.height * 0.5),
            color: Color {
                a: if state.hovered { 1.0 } else { 0.85 },
                ..AG_TEXT_MUTED
            },
            size: iced::Pixels(11.0),
            font: FONT_UI,
            align_x: iced::widget::text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });

        vec![frame.into_geometry()]
    }
}
