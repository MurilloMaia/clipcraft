//! The check-picture hooks of the Snippets screen: which tab a hook opens and what the
//! screen does on its first frame (`--screenshot` only).

use super::folders::set_popover_open;
use crate::app::{ShelfApp, Tab};
use crate::detail::MoreHook;
use crate::hotkeys::HotAction;
use crate::shortcuts::RecKey;
use crate::store::Folder;
use eframe::egui::{self, vec2};

/// The check-picture hooks run once.
fn hooks_key() -> egui::Id {
    egui::Id::unique("snippets-hooks-done")
}

/// Check pictures only (spec §8.2): the screen a P5 hook opens. `CLIPCRAFT_OPEN_POPOVER=folder`
/// (and `folder-recording`), `insert`, `insert-help` and `autocomplete[:word]` and `CLIPCRAFT_CONFIRM=delete-folder|delete-snippet` open Snippets;
/// `CLIPCRAFT_CONFIRM=delete-secret` and `CLIPCRAFT_OPEN_DIALOG=change-value|replace-value` open
/// Secrets. The screens themselves do the rest on their first frame.
pub(crate) fn hook_tab(var: impl Fn(&str) -> Option<String>) -> Option<Tab> {
    // CLIPCRAFT_PICK picks rows of the Snippets screen (and of the pop-up's Snippets tab).
    if var("CLIPCRAFT_PICK").is_some()
        || var("CLIPCRAFT_DRAG").is_some()
        || var("CLIPCRAFT_FOLDER").is_some()
    {
        return Some(Tab::Snippets);
    }
    // The placeholder list under a typed `{`: `autocomplete`, or `autocomplete:da` with "da" typed.
    if var("CLIPCRAFT_OPEN_POPOVER").is_some_and(|v| v.starts_with("autocomplete")) {
        return Some(Tab::Snippets);
    }
    // A snippet's More actions menu, with a submenu open or not (#417).
    if var("CLIPCRAFT_OPEN_POPOVER")
        .as_deref()
        .and_then(MoreHook::parse)
        .is_some()
    {
        return Some(Tab::Snippets);
    }
    match (
        var("CLIPCRAFT_OPEN_POPOVER").as_deref(),
        var("CLIPCRAFT_CONFIRM").as_deref(),
        var("CLIPCRAFT_OPEN_DIALOG").as_deref(),
    ) {
        (Some("folder" | "folder-recording" | "insert" | "insert-help"), _, _)
        | (_, Some("delete-folder" | "delete-snippet"), _) => Some(Tab::Snippets),
        (_, Some("delete-secret"), _) | (_, _, Some("change-value" | "replace-value")) => {
            Some(Tab::Secrets)
        }
        _ => None,
    }
}

impl ShelfApp {
    /// Check pictures only: open the Folder pop-over (`CLIPCRAFT_OPEN_POPOVER=folder`, or
    /// `folder-recording` with its recorder listening) or an in-place confirmation
    /// (`CLIPCRAFT_CONFIRM=delete-folder|delete-snippet`), once.
    pub(super) fn snippet_hooks(&mut self, ctx: &egui::Context, folders: &[Folder]) {
        if self.screenshot.is_none()
            || ctx.data(|d| d.get_temp::<bool>(hooks_key()).unwrap_or(false))
        {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(hooks_key(), true));
        let var = crate::hooks::var;
        let folder = if self.snippets.all {
            None
        } else {
            self.snippets
                .sel_folder
                .filter(|id| folders.iter().any(|f| f.id == *id))
        };
        // CLIPCRAFT_FOLDER=3 (the 3rd folder of the list, in the sidebar's order) or `all`.
        if let Some(v) = var("CLIPCRAFT_FOLDER") {
            if v == "all" {
                self.snippets.all = true;
            } else if let Some(f) = v
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .and_then(|i| folders.get(i))
            {
                self.snippets.all = false;
                self.snippets.sel_folder = Some(f.id);
                self.snippets.sel_snippet = f.snippets.first().map(|sn| sn.id);
            }
        }
        match var("CLIPCRAFT_OPEN_POPOVER").as_deref() {
            Some("folder") => set_popover_open(ctx, true),
            // The Insert picker of the snippet's text, or its "?" reference (#403).
            Some("insert") => super::insert::request_open(ctx, super::insert::Hook::Picker),
            Some("insert-help") => super::insert::request_open(ctx, super::insert::Hook::Help),
            // The list of placeholders under a typed `{`, optionally with a word typed (#408).
            Some(v) if v.starts_with("autocomplete") => super::autocomplete::request_open(
                ctx,
                v.strip_prefix("autocomplete:").unwrap_or_default(),
            ),
            // The More actions menu of the selected snippet, or with a submenu open (#417).
            Some(v) if MoreHook::parse(v).is_some() => {
                if let Some(h) = MoreHook::parse(v) {
                    h.request(ctx);
                }
            }
            Some("folder-recording") => {
                set_popover_open(ctx, true);
                self.recorder.key =
                    Some(folder.map_or(RecKey::Action(HotAction::Snippets), RecKey::Folder));
                self.recorder.alive = true;
            }
            _ => {}
        }
        // CLIPCRAFT_PICK=3,1,2: those rows of the list (counted from 1) are picked, in that order.
        if let Some(list) = var("CLIPCRAFT_PICK") {
            let rows: Vec<u64> = folders
                .iter()
                .filter(|f| self.snippets.all || Some(f.id) == self.snippets.sel_folder)
                .flat_map(|f| f.snippets.iter().map(|sn| sn.id))
                .collect();
            for n in list
                .split(',')
                .filter_map(|n| n.trim().parse::<usize>().ok())
            {
                if let Some(id) = n.checked_sub(1).and_then(|i| rows.get(i)) {
                    self.snippets.picks.toggle(*id, None);
                    self.snippets.sel_snippet = Some(*id);
                }
            }
        }
        // CLIPCRAFT_DRAG=2,4: the 2nd row is held in a drag, with the drop line before the 4th
        // (the second number is optional: the end of the list).
        if let Some(v) = var("CLIPCRAFT_DRAG") {
            let mut n = v.split(',').filter_map(|n| n.trim().parse::<usize>().ok());
            let rows: Vec<u64> = folders
                .iter()
                .filter(|f| self.snippets.all || Some(f.id) == self.snippets.sel_folder)
                .flat_map(|f| f.snippets.iter().map(|sn| sn.id))
                .collect();
            if let Some(id) = n
                .next()
                .and_then(|n| n.checked_sub(1))
                .and_then(|i| rows.get(i))
            {
                self.snippets.sel_snippet = Some(*id);
                self.snippets.dnd.drag = Some(crate::reorder::Drag {
                    ids: vec![*id],
                    grab: vec2(60.0, 15.0),
                    cancelled: false,
                    hook_gap: Some(n.next().map_or(rows.len(), |g| g.saturating_sub(1))),
                });
            }
        }
        match var("CLIPCRAFT_CONFIRM").as_deref() {
            Some("delete-folder") if folder.is_some() => {
                set_popover_open(ctx, true);
                self.snippets.confirm_delete_folder = folder;
            }
            Some("delete-snippet") => {
                self.snippets.confirm_delete_snippet = self.snippets.sel_snippet;
            }
            _ => {}
        }
    }
}
