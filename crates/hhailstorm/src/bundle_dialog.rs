//! Thin async `rfd` file-dialog `iced::Task` wrappers for Profile Bundle export/import.
//!
//! Kept intentionally thin and unmocked at the OS edge per `ADR-0005`.

use iced::Task;
use uuid::Uuid;

use crate::app::Message;

pub(crate) fn pick_export_bundle_path(
    profile_id: Uuid,
    suggested_filename: String,
    title: &'static str,
    filter_label: &'static str,
) -> Task<Message> {
    Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .set_title(title)
                .set_file_name(&suggested_filename)
                .add_filter(filter_label, &["json"])
                .save_file()
                .await
                .map(|handle| handle.path().to_path_buf())
        },
        move |path| Message::ExportDialogFinished { profile_id, path },
    )
}

pub(crate) fn pick_import_bundle_path(
    title: &'static str,
    filter_label: &'static str,
) -> Task<Message> {
    Task::perform(
        async move {
            rfd::AsyncFileDialog::new()
                .set_title(title)
                .add_filter(filter_label, &["json"])
                .pick_file()
                .await
                .map(|handle| handle.path().to_path_buf())
        },
        Message::ImportDialogFinished,
    )
}
