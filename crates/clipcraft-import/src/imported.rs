//! What an import reports: the counts of what was added and skipped and the shortcuts that came
//! with the file, and the sentence that says it.

/// "Added 1 folder with 3 snippets." (singular and plural right in both languages, #40).
pub fn added_message(folders: usize, snippets: usize) -> String {
    use clipcraft_i18n::{tf, tn};
    tf(
        "Added {} with {}.",
        &[
            &tn(folders, "{} folder", "{} folders"),
            &tn(snippets, "{} snippet", "{} snippets"),
        ],
    )
}

/// What an import did (see `merge_folders`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// Folders that did not exist yet and were added.
    pub new_folders: usize,
    /// Snippets added (to new or to existing folders).
    pub snippets: usize,
    /// Snippets left out because the same one (title, text, picture) was already there.
    pub skipped: usize,
    /// Shortcuts left empty because another folder, snippet or app action already uses them.
    pub cleared_shortcuts: usize,
    /// Shortcuts removed because they may not be global shortcuts at all
    /// (`hotkeys::check_shortcut`: a plain key, or one the system relies on such as ⌘V).
    pub refused_shortcuts: usize,
    /// Shortcuts that could be used, brought in switched off: the added items have no shortcut
    /// until the person says yes (`turn_on_shortcuts`).
    pub offered: Vec<OfferedShortcut>,
    /// How many of `offered` were turned on.
    pub turned_on: usize,
    /// Folders that were here and shared with AI tools, now kept away from them because a folder
    /// of the file that the person kept away was merged into them (the person's own import or
    /// restore; never an AI tool's).
    pub kept_now: usize,
}

impl Imported {
    /// How many shortcuts came with the added folders and snippets.
    pub fn file_shortcuts(&self) -> usize {
        self.cleared_shortcuts + self.refused_shortcuts + self.offered.len()
    }
}

/// A shortcut that came with an imported folder or snippet and could be used, waiting for the
/// person's yes before it is set on the item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedShortcut {
    /// The added folder, or the one that holds the added snippet.
    pub folder: u64,
    /// The added snippet (None: the folder's own shortcut).
    pub snippet: Option<u64>,
    /// The folder's name or the snippet's title, for the question.
    pub label: String,
    /// The shortcut as it was in the file.
    pub hotkey: String,
}

/// The message after an import: what was added, then what was skipped, then how many shortcuts
/// came with the file and what became of each. `folder`: the folder it was imported into (from
/// its own pop-over).
pub fn imported_message(r: &Imported, folder: Option<&str>) -> String {
    use clipcraft_i18n::{t, tf, tn};
    let mut parts = vec![if r.snippets == 0 && r.new_folders == 0 {
        t("Nothing new: those snippets are already here.").to_string()
    } else if let Some(name) = folder {
        tf(
            "Added to “{}”: {}.",
            &[&name, &tn(r.snippets, "{} snippet", "{} snippets")],
        )
    } else if r.new_folders == 0 {
        tf("Added {}.", &[&tn(r.snippets, "{} snippet", "{} snippets")])
    } else {
        added_message(r.new_folders, r.snippets)
    }];
    if r.skipped > 0 && (r.snippets > 0 || r.new_folders > 0) {
        parts.push(tn(
            r.skipped,
            "{} was already there and was skipped.",
            "{} were already there and were skipped.",
        ));
    }
    if r.file_shortcuts() > 0 {
        parts.push(tn(
            r.file_shortcuts(),
            "The file came with {} shortcut.",
            "The file came with {} shortcuts.",
        ));
    }
    if r.turned_on > 0 {
        parts.push(tn(r.turned_on, "{} was turned on.", "{} were turned on."));
    }
    let left_off = r.offered.len() - r.turned_on.min(r.offered.len());
    if left_off > 0 {
        parts.push(tn(
            left_off,
            "{} was left off: set it on the Snippets screen if you want it.",
            "{} were left off: set them on the Snippets screen if you want them.",
        ));
    }
    if r.refused_shortcuts > 0 {
        parts.push(tn(
            r.refused_shortcuts,
            "{} wasn't allowed (a plain key or one the system uses, like copy or paste) and was removed.",
            "{} weren't allowed (plain keys or ones the system uses, like copy or paste) and were removed.",
        ));
    }
    if r.cleared_shortcuts > 0 {
        parts.push(tn(
            r.cleared_shortcuts,
            "{} shortcut was already in use and was left empty.",
            "{} shortcuts were already in use and were left empty.",
        ));
    }
    if r.kept_now > 0 {
        parts.push(kept_now_message(r.kept_now));
    }
    parts.join(" ")
}

/// The sentence about the folders a merge kept away from AI tools ([`Imported::kept_now`]).
fn kept_now_message(n: usize) -> String {
    clipcraft_i18n::tn(
        n,
        "{} folder you already had is now kept away from AI tools, as it was in the file.",
        "{} folders you already had are now kept away from AI tools, as they were in the file.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_message_counts_in_both_languages() {
        use clipcraft_i18n::{Language, set_language};
        set_language(Language::English);
        assert_eq!(added_message(1, 1), "Added 1 folder with 1 snippet.");
        assert_eq!(added_message(2, 5), "Added 2 folders with 5 snippets.");
        set_language(Language::Portuguese);
        assert_eq!(added_message(1, 3), "1 pasta e 3 snippets adicionados.");
        set_language(Language::English);
    }
}
