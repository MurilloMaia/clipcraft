//! The snippets a new install starts with.

use clipcraft_model::{Folder, Snippet};

/// The snippets a new install starts with (and a data folder whose snippets can't be read, for
/// that session), in the language in use; `next_id` is the next free id, and is advanced past the
/// ones used.
pub fn starter_folders(next_id: &mut u64) -> Vec<Folder> {
    let mut id = || {
        let v = *next_id;
        *next_id += 1;
        v
    };
    vec![
        Folder {
            id: id(),
            name: clipcraft_i18n::t("Replies").into(),
            enabled: true,
            snippets: vec![
                Snippet {
                    id: id(),
                    title: clipcraft_i18n::t("Thanks").into(),
                    content: clipcraft_i18n::t(
                        "Thanks for getting in touch! I'll get back to you soon.",
                    )
                    .into(),
                    ..Default::default()
                },
                Snippet {
                    id: id(),
                    title: clipcraft_i18n::t("Signature").into(),
                    content: clipcraft_i18n::t("Best regards,\nYour Name").into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
        Folder {
            id: id(),
            name: clipcraft_i18n::t("Stamps").into(),
            enabled: true,
            snippets: vec![
                Snippet {
                    id: id(),
                    title: clipcraft_i18n::t("Today's date").into(),
                    content: "{date}".into(),
                    ..Default::default()
                },
                Snippet {
                    id: id(),
                    title: clipcraft_i18n::t("Date and time").into(),
                    content: "{date} {time}".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
    ]
}
