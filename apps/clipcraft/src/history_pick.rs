//! Picking several History items and using them together (#223, step 1).
//!
//! The picks are a [`clipcraft_selection::Selection`], the same type and the same keys and clicks as
//! the Snippets screen: Shift-click or Shift+↑↓ a range, ⌘-click (Ctrl-click) or ⇧Space (Ctrl+Space)
//! one more or one less, ⌘↑↓ move without changing the picks, Esc clears them. This file holds
//! what is specific to History items: what can be joined into one text and what is left out
//! (pictures, saved secrets), and the actions on the whole selection (paste, copy, pin, make
//! temporary, add to snippets, delete with one Undo). Plain functions where it can be, so the
//! rules are tested without drawing anything.

use crate::app::{How, ShelfApp};
use crate::store::{Clip, Store};
use crate::sync::LockExt;
use clipcraft_selection::JoinSeparator;
use eframe::egui;

/// What a selection of History items becomes when pasted together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JoinPlan {
    /// The text items to join, in pick order: (id, text).
    pub texts: Vec<(u64, String)>,
    /// Pictures in the selection: they can't be joined with text, so they are left out.
    pub pictures: usize,
    /// Saved secrets in the selection. A secret is never joined into plain text.
    pub secrets: usize,
    /// A temporary or hidden item is among the texts: the joined text is put on the clipboard
    /// marked as private, as that item is on its own.
    pub concealed: bool,
}

impl JoinPlan {
    /// The text to put on the clipboard.
    pub fn joined(&self, sep: JoinSeparator) -> String {
        let parts: Vec<String> = self.texts.iter().map(|(_, t)| t.clone()).collect();
        clipcraft_selection::join(&parts, sep)
    }

    /// What was left out, for the toast: "1 picture, 2 secrets". None when nothing was.
    pub fn left_out(&self) -> Option<String> {
        let mut parts = Vec::new();
        if self.pictures > 0 {
            parts.push(crate::i18n::tn(self.pictures, "{} picture", "{} pictures"));
        }
        if self.secrets > 0 {
            parts.push(crate::i18n::tn(self.secrets, "{} secret", "{} secrets"));
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The toast after a paste or a copy that left something out.
    pub fn left_out_message(&self) -> Option<String> {
        self.left_out().map(|what| {
            crate::i18n::tf(
                "Left out: {}. Pictures and secrets can't be joined into text.",
                &[&what],
            )
        })
    }
}

/// The items `ids` (in this order) of `clips` as a joined paste. Ids that are not items are
/// skipped; a secret is counted, never read.
pub fn join_plan(clips: &[Clip], ids: &[u64]) -> JoinPlan {
    let mut plan = JoinPlan::default();
    for id in ids {
        let Some(c) = clips.iter().find(|c| c.id == *id) else {
            continue;
        };
        if c.secret_id().is_some() {
            plan.secrets += 1;
        } else if c.is_image() {
            plan.pictures += 1;
        } else if let Some(t) = c.text() {
            plan.concealed |= c.sensitive.is_some();
            plan.texts.push((c.id, t.to_string()));
        } else if let Some(paths) = c.files() {
            // Joined with other items, copied files are their paths, one to a line (#221).
            plan.texts
                .push((c.id, clipcraft_model::files::as_text(paths)));
        }
    }
    plan
}

/// What a bulk action did, to say so in a toast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Done {
    /// The action turned temporary on (false: it kept them).
    pub on: bool,
    /// How many items changed.
    pub changed: usize,
    /// How many were left alone because the action doesn't apply to them.
    pub skipped: usize,
}

impl Store {
    /// Pin or unpin every item of `ids` (#223). Pinning a temporary item keeps it, as pinning
    /// it alone does. Returns the ids that changed.
    pub fn set_pinned_many(&mut self, ids: &[u64], pinned: bool) -> Vec<u64> {
        let mut changed = Vec::new();
        for id in ids {
            if let Some(c) = self.clips.iter_mut().find(|c| c.id == *id)
                && c.set_pinned(pinned)
            {
                changed.push(*id);
            }
        }
        if !changed.is_empty() {
            self.touch();
        }
        changed
    }

    /// Make a text item temporary (`on`) or keep it. False for pictures, secrets and an item
    /// that is already so. Making one temporary unpins it and its row leaves the disk, so the
    /// log is cleaned too.
    pub fn set_clip_temporary(&mut self, id: u64, on: bool) -> bool {
        let ttl = self.settings.sensitive_ttl_secs as u64;
        let Some(x) = self.clips.iter_mut().find(|x| x.id == id) else {
            return false;
        };
        if x.secret_id().is_some()
            || x.is_image()
            || x.files().is_some()
            || x.sensitive.is_some() == on
        {
            return false;
        }
        if on {
            x.sensitive = Some(crate::store::Sensitive::Manual);
            x.set_pinned(false);
            x.expires_at = Some(crate::store::now_secs() + ttl);
            // Its row is deleted by the next save: its text mustn't stay in the log either.
            self.request_scrub(crate::db::Scrub::Checkpoint);
        } else {
            x.sensitive = None;
            x.expires_at = None;
        }
        self.touch();
        true
    }
}

/// The rows of `visible` the selection stands for: the picks in list order, or the focus row.
pub fn acting_ids(
    picks: &clipcraft_selection::Selection,
    visible: &[u64],
    focus: Option<u64>,
) -> Vec<u64> {
    if picks.is_multi() {
        picks.in_list_order(visible)
    } else {
        focus.into_iter().collect()
    }
}

/// The row to select after `gone` were deleted from `visible`: the first one left after the last
/// deleted row, else the last one left before the first. None when nothing is left.
pub fn next_after_delete(visible: &[u64], gone: &[u64]) -> Option<u64> {
    let last = visible.iter().rposition(|x| gone.contains(x))?;
    let first = visible.iter().position(|x| gone.contains(x))?;
    visible[last + 1..]
        .iter()
        .find(|x| !gone.contains(x))
        .or_else(|| visible[..first].iter().rev().find(|x| !gone.contains(x)))
        .copied()
}

impl ShelfApp {
    /// Use several History items at once, joined in the order given with Settings' separator
    /// (#223). A saved secret is never joined into the text and a picture can't be, and the
    /// toast says so. The joined text goes to the clipboard marked as seen, so it is never saved
    /// as a new item; each text item counts as used, as it does alone.
    pub(crate) fn use_clips_joined(&mut self, ctx: &egui::Context, ids: &[u64], how: How) {
        self.use_clips_joined_as(ctx, ids, how, None);
    }

    /// `use_clips_joined`, with the joined text changed by a "Paste as" transform (#224). The
    /// items stay as they are. A hidden (temporary) item is left out of a transformed paste.
    pub(crate) fn use_clips_joined_as(
        &mut self,
        ctx: &egui::Context,
        ids: &[u64],
        how: How,
        transform: Option<clipcraft_text::transform::Transform>,
    ) {
        if self.practising() {
            if let Some(first) = ids.first() {
                self.practice_pick(ctx, crate::app::Pick::Clip(*first), how);
            }
            return;
        }
        self.use_clips_joined_with(ctx, ids, how, transform, None);
    }

    /// The plan of `ids` for a joined paste, and the separator.
    fn clips_plan(
        &self,
        ids: &[u64],
        transform: Option<clipcraft_text::transform::Transform>,
    ) -> (JoinPlan, JoinSeparator) {
        let s = self.store.lock_or_recover();
        let mut plan = join_plan(&s.clips, ids);
        if transform.is_some() {
            plan.texts
                .retain(|(id, _)| s.clips.iter().any(|c| c.id == *id && c.sensitive.is_none()));
            plan.concealed = false;
        }
        (plan, s.settings.join_separator)
    }

    /// An item pasted from a snippet is that snippet when its turn comes, as when it is pasted
    /// alone (#386): the fields of all such items are asked first, in one sheet (Esc: nothing
    /// is pasted), then `{selection}` is read, then `use_clips_joined_filled` joins them.
    /// `answers`: what the sheet gave.
    pub(crate) fn use_clips_joined_with(
        &mut self,
        ctx: &egui::Context,
        ids: &[u64],
        how: How,
        transform: Option<clipcraft_text::transform::Transform>,
        answers: Option<&[(String, String)]>,
    ) {
        if self.practising() {
            return;
        }
        let (plan, _) = self.clips_plan(ids, transform);
        let linked: Vec<crate::turn::Linked> = {
            let s = self.store.lock_or_recover();
            plan.texts
                .iter()
                .filter_map(|(id, _)| s.linked_text_snippet(*id))
                .collect()
        };
        if !linked.is_empty() {
            let paste = match how {
                How::Use => {
                    crate::app::pastes_on_choosing(self.store.lock_or_recover().settings.auto_paste)
                }
                How::CopyOnly => false,
                How::Paste => true,
            };
            if answers.is_none() {
                let labels = crate::turn::asks_of(linked.iter().map(|l| l.content.as_str()));
                if !labels.is_empty() {
                    self.dialogs.ask = Some(crate::ask_ui::AskSheet::new(
                        labels,
                        crate::ask_ui::AskJob::ClipsJoined {
                            ids: ids.to_vec(),
                            how,
                            transform,
                        },
                        paste,
                    ));
                    return;
                }
            }
            let wants_selection = linked
                .iter()
                .any(|l| crate::turn::needs(&l.content).selection);
            if wants_selection && self.own_field_active() {
                // Going into a field of ClipCraft's own window: no other app's selection is
                // read, `{selection}` is empty and the paste says so, as for one snippet (#382).
                self.popup.own_selection_note = true;
            } else if wants_selection
                && self.start_selection(
                    ctx,
                    crate::selection::Then::ClipsJoined {
                        ids: ids.to_vec(),
                        how,
                        transform,
                        answers: answers.map(<[_]>::to_vec),
                    },
                    paste,
                )
            {
                return;
            }
        }
        self.use_clips_joined_filled(ctx, ids, how, transform, answers, None);
    }

    /// `use_clips_joined_with`, once the answers and `{selection}` are known.
    pub(crate) fn use_clips_joined_filled(
        &mut self,
        ctx: &egui::Context,
        ids: &[u64],
        how: How,
        transform: Option<clipcraft_text::transform::Transform>,
        answers: Option<&[(String, String)]>,
        selection: Option<&str>,
    ) {
        if self.practising() {
            return;
        }
        let paste = match how {
            How::Use => {
                crate::app::pastes_on_choosing(self.store.lock_or_recover().settings.auto_paste)
            }
            How::CopyOnly => false,
            How::Paste => true,
        };
        let (mut plan, sep) = self.clips_plan(ids, transform);
        if plan.texts.is_empty() {
            self.toasts.info(
                ctx,
                crate::i18n::t(
                    "Nothing to paste together: pictures and secrets can't be joined into text.",
                ),
            );
            return;
        }
        // Into a field of ClipCraft's own window only a set that is all plain text goes in; with
        // a picture, files, a secret or a hidden item among them, the joined text is only copied
        // and the notice says so (#382). Set every time, so a stale answer never stays.
        let declined = paste && self.own_field_active() && !self.all_plain_text(ids);
        self.popup.own_declined = declined;
        // Each item pasted from a snippet is filled in now, as it is when pasted alone; a
        // snippet that is gone leaves its stored text.
        let current = self.clipboard_text_now();
        let mut filled: Vec<(u64, crate::turn::Linked, String)> = Vec::new();
        {
            let s = self.store.lock_or_recover();
            for (id, text) in &mut plan.texts {
                if let Some(l) = s.linked_text_snippet(*id) {
                    let out = crate::turn::expand(
                        &l.content,
                        current.as_deref(),
                        selection,
                        answers.unwrap_or(&[]),
                    );
                    text.clone_from(&out.text);
                    filled.push((*id, l, out.text));
                }
            }
        }
        let mut text = plan.joined(sep);
        if let Some(t) = transform {
            // A decode that fails, or a pattern that is not valid: nothing is pasted.
            let Some(changed) = self.transformed(ctx, t, &text) else {
                return;
            };
            text = changed;
        }
        {
            // Before the clipboard is written: using an item remembers it as the last one seen.
            let mut s = self.store.lock_or_recover();
            for (id, _) in &plan.texts {
                if !filled.iter().any(|(clip, ..)| clip == id) {
                    s.mark_used(*id);
                }
            }
        }
        self.history.flash = plan
            .texts
            .last()
            .map(|(id, _)| (*id, ctx.input(|i| i.time)));
        if self.set_clipboard_text(&text, plan.concealed) {
            {
                // As using the snippet alone does: it counts as used, and the paste is kept
                // (not one whose `{clipboard}` took in a text ClipCraft does not keep itself).
                let mut s = self.store.lock_or_recover();
                for (_, l, t) in filled.iter().rev() {
                    s.count_snippet_use(l.id);
                    if s.paste_may_be_kept(&l.content, current.as_deref()) {
                        s.record_snippet_paste(l.id, t.clone());
                    }
                }
            }
            self.after_use(ctx, paste, 0);
            if !declined && let Some(msg) = plan.left_out_message() {
                self.toasts.info(ctx, msg);
            }
        } else {
            self.popup.own_declined = false;
            self.toasts.clipboard_error(ctx);
        }
        if self.popup.open.is_some() {
            if !paste {
                self.hide_window(ctx);
            }
            self.restore_full_layout(ctx);
        }
    }

    /// ⌘P on a selection: pin all of them, or unpin all when they are all pinned already.
    pub(crate) fn pin_clips(&mut self, ids: &[u64]) {
        let all_pinned = {
            let s = self.store.lock_or_recover();
            ids.iter()
                .filter_map(|id| s.clips.iter().find(|c| c.id == *id))
                .all(|c| c.pinned)
        };
        let changed = self
            .store
            .lock_or_recover()
            .set_pinned_many(ids, !all_pinned);
        for id in changed {
            self.tours.observe(if all_pinned {
                crate::tours::TourEvent::Unpinned(id)
            } else {
                crate::tours::TourEvent::Pinned(id)
            });
        }
    }

    /// ⌘T on a selection: make the texts temporary, or keep them when they all are already.
    /// Pictures and saved secrets are skipped. Returns what was done.
    pub(crate) fn temporary_clips(&mut self, ids: &[u64]) -> Done {
        let mut s = self.store.lock_or_recover();
        let texts: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| {
                s.clips
                    .iter()
                    .any(|c| c.id == *id && c.text().is_some() && c.secret_id().is_none())
            })
            .collect();
        let skipped = ids.len() - texts.len();
        let all_temporary = !texts.is_empty()
            && texts
                .iter()
                .all(|id| s.clips.iter().any(|c| c.id == *id && c.sensitive.is_some()));
        let mut changed = Vec::new();
        for id in &texts {
            if s.set_clip_temporary(*id, !all_temporary) {
                changed.push(*id);
            }
        }
        drop(s);
        for id in &changed {
            self.tours.observe(if all_temporary {
                crate::tours::TourEvent::Kept(*id)
            } else {
                crate::tours::TourEvent::MadeTemporary(*id)
            });
        }
        Done {
            on: !all_temporary,
            changed: changed.len(),
            skipped,
        }
    }

    /// The toast after ⌘T on a selection.
    pub(crate) fn say_temporary(&mut self, ctx: &egui::Context, done: Done) {
        use crate::i18n::{t, tn};
        let said = match (done.changed, done.on) {
            (0, _) => None,
            (n, true) => Some(tn(n, "{} item made temporary", "{} items made temporary")),
            (n, false) => Some(tn(n, "{} item kept", "{} items kept")),
        };
        let left = (done.skipped > 0).then(|| {
            tn(
                done.skipped,
                "{} item left out: pictures and secrets can't be temporary.",
                "{} items left out: pictures and secrets can't be temporary.",
            )
        });
        match (said, left) {
            (Some(a), Some(b)) => self.toasts.info(ctx, format!("{a}. {b}")),
            (Some(a), None) => self.toasts.success(ctx, a),
            (None, Some(b)) => self.toasts.info(ctx, b),
            (None, None) => self.toasts.info(ctx, t("Nothing changed")),
        }
    }

    /// "Add to snippets" for a selection: each text and picture becomes a snippet in `folder`
    /// (the selected one, or the first), in pick order. Temporary items and saved secrets are
    /// left out, and the toast says so.
    pub(crate) fn add_clips_to_folder(
        &mut self,
        ctx: &egui::Context,
        ids: &[u64],
        folder: Option<u64>,
    ) {
        let mut folder = folder;
        let (mut added, mut skipped) = (0usize, 0usize);
        let mut last = None;
        for id in ids {
            let one = {
                let mut s = self.store.lock_or_recover();
                s.add_snippet_from_clip(*id, folder)
                    .and_then(|sid| s.snippet(sid).map(|(f, _)| (sid, f.id, f.name.clone())))
            };
            match one {
                Some((sid, fid, name)) => {
                    added += 1;
                    folder = Some(fid);
                    last = Some((sid, fid, name));
                }
                None => skipped += 1,
            }
        }
        let Some((sid, fid, name)) = last else {
            self.toasts.error(
                ctx,
                crate::i18n::t("This item can't be a snippet: only text and pictures can."),
                None,
            );
            return;
        };
        self.tours.observe(crate::tours::TourEvent::SnippetCreated);
        self.snippets.sel_folder = Some(fid);
        self.snippets.all = false;
        self.snippets.sel_snippet = Some(sid);
        let said = crate::i18n::tf(
            if added == 1 {
                "{} snippet added to “{}”"
            } else {
                "{} snippets added to “{}”"
            },
            &[&added, &name],
        );
        if skipped > 0 {
            self.toasts.info(
                ctx,
                format!(
                    "{said}. {}",
                    crate::i18n::tn(
                        skipped,
                        "{} item left out: temporary items and secrets can't be snippets.",
                        "{} items left out: temporary items and secrets can't be snippets.",
                    )
                ),
            );
        } else {
            self.toasts.success(ctx, said);
        }
    }
}

impl ShelfApp {
    /// The detail panel while several items are picked: how many, the order they paste in,
    /// Paste / Copy only, Pin, Make temporary, Add to snippets, Delete and Clear selection.
    pub(crate) fn history_multi_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        clips: &[Clip],
        st: &crate::store::Settings,
    ) {
        use crate::i18n::{t, tf};
        use crate::icons::Icon;
        use crate::snippets_ui::paint_pick_badge;
        use crate::theme::{self as th, Step, Weight};
        use crate::widgets::field_label;
        use crate::widgets::{self as w, Kind};
        use eframe::egui::{RichText, Sense, vec2};
        let pal = th::pal(ctx);
        let ids = self.history.picks.ids().to_vec();
        let plan = join_plan(clips, &ids);
        let count = tf("{} items selected", &[&ids.len()]);
        ui.spacing_mut().item_spacing.y = 12.0;
        let head = ui.label(
            RichText::new(&count)
                .font(th::font_at(ctx, Step::Heading, Weight::SemiBold))
                .color(pal.text_primary),
        );
        head.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, &count));
        let mut use_how = None;
        let (mut pin, mut temporary, mut delete, mut clear) = (false, false, false, false);
        let (mut paste_as, mut one_by_one) = (false, false);
        let mut folder: Option<Option<u64>> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            use_how = crate::app::use_buttons(ui, crate::app::pastes_on_choosing(st.auto_paste));
        });
        let all_pinned = ids
            .iter()
            .filter_map(|id| clips.iter().find(|c| c.id == *id))
            .all(|c| c.pinned);
        let all_temporary = {
            let texts: Vec<&Clip> = ids
                .iter()
                .filter_map(|id| clips.iter().find(|c| c.id == *id))
                .filter(|c| c.text().is_some() && c.secret_id().is_none())
                .collect();
            !texts.is_empty() && texts.iter().all(|c| c.sensitive.is_some())
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            use crate::theme::Hint as _;
            pin = w::button_icon(
                ui,
                Kind::Secondary,
                Some(Icon::Pin),
                if all_pinned { "Unpin" } else { "Pin" },
            )
            .hint_action("history.pin")
            .clicked();
            temporary = w::button_icon(
                ui,
                Kind::Secondary,
                Some(Icon::Timer),
                if all_temporary {
                    "Keep them (not temporary)"
                } else {
                    "Make temporary"
                },
            )
            .hint_action("history.temporary")
            .on_hover_text(t(
                "Temporary items delete themselves after the time set in Settings",
            ))
            .clicked();
            // The joined text changed on the way out (#224).
            paste_as = w::button_icon(ui, Kind::Secondary, Some(Icon::Paste), "Paste as…")
                .hint_action("paste.as")
                .on_hover_text(t(
                    "Paste them together, changed: trimmed, one line, case, quoted…",
                ))
                .clicked();
            // Each paste gives the next item (#257).
            one_by_one = w::button_icon(ui, Kind::Secondary, Some(Icon::Paste), "Paste one by one")
                .hint_action("queue.start")
                .on_hover_text(t(
                    "Each paste in the front app gives the next item, in the order you picked them",
                ))
                .clicked();
        });
        let folders: Vec<(u64, String)> = {
            let s = self.store.lock_or_recover();
            s.folders
                .iter()
                .map(|f| (f.id, crate::folder_tree::pick_label(&s.folders, f.id)))
                .collect()
        };
        field_label(ui, t("Add to snippets"));
        th::field_scope(ui, |ui| {
            let combo = egui::ComboBox::from_id_salt("history-picks-folder")
                .selected_text(t("Choose a folder"))
                .width(220.0)
                .wrap_mode(egui::TextWrapMode::Truncate)
                .icon(w::select_chevron)
                .show_ui(ui, |ui| {
                    for (id, name) in &folders {
                        if ui.selectable_label(false, name.clone()).clicked() {
                            folder = Some(Some(*id));
                        }
                    }
                    if folders.is_empty() && ui.selectable_label(false, t("New folder")).clicked() {
                        folder = Some(None);
                    }
                });
            w::name_control(combo.response, Some(t("Add to snippets")));
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            use crate::theme::Hint as _;
            delete = w::button_icon(ui, Kind::Secondary, Some(Icon::Trash), "Delete")
                .hint_action("list.delete")
                .clicked();
            clear = w::button(ui, Kind::Secondary, "Clear selection")
                .hint_action("list.escape")
                .clicked();
        });
        if let Some(left) = plan.left_out() {
            crate::detail::note(
                ui,
                &tf(
                    "Left out when pasted together: {}. Pictures and secrets can't be joined into text.",
                    &[&left],
                ),
            );
        }
        crate::detail::note(
            ui,
            &tf(
                "Pasted in this order, one after another. Between them: {}. Change it in Settings.",
                &[&t(st.join_separator.label())],
            ),
        );
        egui::ScrollArea::vertical()
            .id_salt("history-picks")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for (n, id) in ids.iter().enumerate() {
                    let Some(c) = clips.iter().find(|c| c.id == *id) else {
                        continue;
                    };
                    let revealed = self.history.reveal.contains_key(id);
                    let title = crate::views::spoken_title(c, st, revealed, &self.secrets.names);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        paint_pick_badge(ui.painter(), r.center(), n + 1, &pal);
                        ui.add(
                            egui::Label::new(
                                RichText::new(title)
                                    .font(th::font_at(ctx, Step::Body, Weight::Regular))
                                    .color(pal.text_primary),
                            )
                            .truncate(),
                        );
                    });
                }
            });
        let acting = self.history.picks.in_list_order(&self.history.visible);
        if let Some(how) = use_how {
            self.use_clips_joined(ctx, &ids, how);
        }
        if one_by_one {
            self.start_queue(ctx, &ids);
        }
        if paste_as {
            self.open_transform_chooser(ctx, crate::transform_ui::Target::Clips(ids.clone()));
        }
        if pin {
            self.pin_clips(&acting);
        }
        if temporary {
            let done = self.temporary_clips(&acting);
            self.say_temporary(ctx, done);
        }
        if let Some(f) = folder {
            let target = match f {
                Some(id) => Some(id),
                None => self.snippets.sel_folder,
            };
            self.add_clips_to_folder(ctx, &acting, target);
        }
        if clear {
            self.history.picks.clear();
        }
        if delete {
            self.delete_clips(ctx, &acting);
            self.history.selected = None;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
