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
                How::Use => self.store.lock_or_recover().settings.auto_paste,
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
            How::Use => self.store.lock_or_recover().settings.auto_paste,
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
            text = t.apply(&text);
            let mut s = self.store.lock_or_recover();
            s.settings.last_transform = Some(t);
            s.touch();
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
            use_how = crate::app::use_buttons(ui, st.auto_paste);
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
mod tests {
    use super::*;
    use crate::store::Sensitive;

    fn store() -> Store {
        let mut s = Store::empty(None);
        s.add_text("one".into());
        s.add_text("two".into());
        s.add_text("three".into());
        s
    }

    fn id_of(s: &Store, text: &str) -> u64 {
        s.clips.iter().find(|c| c.text() == Some(text)).unwrap().id
    }

    #[test]
    fn texts_are_joined_in_pick_order_with_each_separator() {
        let s = store();
        let ids = [id_of(&s, "three"), id_of(&s, "one"), id_of(&s, "two")];
        let plan = join_plan(&s.clips, &ids);
        assert_eq!(plan.left_out(), None);
        for (sep, want) in [
            (JoinSeparator::NewLine, "three\none\ntwo"),
            (JoinSeparator::BlankLine, "three\n\none\n\ntwo"),
            (JoinSeparator::Space, "three one two"),
            (JoinSeparator::Nothing, "threeonetwo"),
        ] {
            assert_eq!(plan.joined(sep), want, "{sep:?}");
        }
        // Unknown ids are skipped, and one item is just itself.
        let one = join_plan(&s.clips, &[999, ids[1]]);
        assert_eq!(one.joined(JoinSeparator::BlankLine), "one");
    }

    #[test]
    fn secrets_and_pictures_are_never_joined_and_are_counted() {
        let mut s = store();
        s.add_image(2, 2, vec![0; 16], 77);
        s.add_secret_ref(5);
        s.add_secret_ref(6);
        let pic = s.clips.iter().find(|c| c.is_image()).unwrap().id;
        let secrets: Vec<u64> = s
            .clips
            .iter()
            .filter(|c| c.secret_id().is_some())
            .map(|c| c.id)
            .collect();
        let mut ids = vec![id_of(&s, "one"), pic];
        ids.extend(&secrets);
        ids.push(id_of(&s, "two"));
        let plan = join_plan(&s.clips, &ids);
        assert_eq!(plan.joined(JoinSeparator::NewLine), "one\ntwo");
        assert_eq!((plan.pictures, plan.secrets), (1, 2));
        crate::i18n::set_language(crate::i18n::Language::English);
        assert_eq!(plan.left_out().as_deref(), Some("1 picture, 2 secrets"));
        assert!(plan.left_out_message().unwrap().contains("Left out"));
        // Only secrets and pictures: nothing to join.
        let none = join_plan(&s.clips, &secrets);
        assert!(none.texts.is_empty());
        assert_eq!(none.left_out().as_deref(), Some("2 secrets"));
    }

    #[test]
    fn a_temporary_item_makes_the_joined_text_private() {
        let mut s = store();
        let two = id_of(&s, "two");
        s.set_clip_temporary(two, true);
        let plan = join_plan(&s.clips, &[id_of(&s, "one"), two]);
        assert!(plan.concealed);
        assert_eq!(plan.texts.len(), 2);
        let plain = join_plan(&s.clips, &[id_of(&s, "one"), id_of(&s, "three")]);
        assert!(!plain.concealed);
    }

    #[test]
    fn pinning_many_pins_or_unpins_all_and_keeps_temporary_ones() {
        let mut s = store();
        let ids: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
        s.clips[1].sensitive = Some(Sensitive::Manual);
        s.clips[1].expires_at = Some(123);
        s.dirty = false;
        assert_eq!(s.set_pinned_many(&ids, true).len(), 3);
        assert!(s.dirty);
        assert!(s.clips.iter().all(|c| c.pinned));
        assert_eq!(s.clips[1].expires_at, None, "pinned: it stays");
        // Again: nothing changes.
        s.dirty = false;
        assert!(s.set_pinned_many(&ids, true).is_empty());
        assert!(!s.dirty);
        assert_eq!(s.set_pinned_many(&ids[..2], false).len(), 2);
        assert!(!s.clips[0].pinned && s.clips[2].pinned);
    }

    #[test]
    fn making_temporary_skips_pictures_and_secrets() {
        let mut s = store();
        s.add_image(2, 2, vec![0; 16], 77);
        s.add_secret_ref(5);
        let pic = s.clips.iter().find(|c| c.is_image()).unwrap().id;
        let secret = s.clips.iter().find(|c| c.secret_id().is_some()).unwrap().id;
        let one = id_of(&s, "one");
        s.clips.iter_mut().find(|c| c.id == one).unwrap().pinned = true;
        assert!(!s.set_clip_temporary(pic, true));
        assert!(!s.set_clip_temporary(secret, true));
        assert!(s.set_clip_temporary(one, true));
        let c = s.clips.iter().find(|c| c.id == one).unwrap();
        assert!(c.sensitive.is_some() && c.expires_at.is_some() && !c.pinned);
        assert!(!s.set_clip_temporary(one, true), "already temporary");
        assert!(s.set_clip_temporary(one, false));
        let c = s.clips.iter().find(|c| c.id == one).unwrap();
        assert!(c.sensitive.is_none() && c.expires_at.is_none());
        assert!(!s.set_clip_temporary(999, true));
    }

    #[test]
    fn several_deleted_items_come_back_with_one_undo() {
        let mut s = store();
        s.add_text("four".into());
        s.add_text("five".into());
        // Newest first: five, four, three, two, one.
        let order: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
        s.clips[1].pinned = true; // four
        let picks = [order[3], order[1], order[4]]; // two, four, one: not in list order
        let taken = s.take_clips(&picks);
        assert_eq!(taken.len(), 3);
        assert_eq!(s.clips.len(), 2);
        assert_eq!(s.restore_clips(taken), 3);
        let back: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
        assert_eq!(back, order, "every item is back in its place");
        assert!(s.clips[1].pinned, "with its pin");
        // Unknown ids are skipped.
        assert!(s.take_clips(&[999]).is_empty());
    }

    #[test]
    fn after_a_delete_the_next_row_is_selected_else_the_one_before() {
        let v = [1, 2, 3, 4, 5];
        assert_eq!(
            next_after_delete(&v, &[2, 4]),
            Some(5),
            "after the last deleted"
        );
        assert_eq!(
            next_after_delete(&v, &[4, 5]),
            Some(3),
            "none after: the one before"
        );
        assert_eq!(next_after_delete(&v, &[1, 2]), Some(3));
        assert_eq!(next_after_delete(&v, &[1, 2, 3, 4, 5]), None);
        assert_eq!(next_after_delete(&v, &[9]), None, "nothing deleted here");
    }

    #[test]
    fn acting_ids_are_the_picks_in_list_order_or_the_focus_row() {
        let mut p = clipcraft_selection::Selection::default();
        let visible = [1, 2, 3, 4];
        assert_eq!(acting_ids(&p, &visible, Some(2)), [2]);
        assert!(acting_ids(&p, &visible, None).is_empty());
        p.toggle(3, Some(1));
        p.toggle(4, None);
        assert_eq!(p.ids(), [1, 3, 4]);
        assert_eq!(acting_ids(&p, &visible, Some(2)), [1, 3, 4]);
    }
}

/// Headless checks of picking several items on the History screen: the real `ShelfApp` driven
/// with pointer and key events, as the Snippets screen's are (#248).
#[cfg(test)]
pub(crate) mod screen_tests {
    use crate::app::{ShelfApp, Tab};
    use crate::snippets_ui::screen_tests::{self as st, Nodes, app, has};
    use crate::sync::LockExt;
    use eframe::egui::{self, Modifiers as M};

    /// History with five texts in the order alpha, bravo, charlie, delta, echo (the first one
    /// selected); returns the app and the ids in that order.
    pub(crate) fn five(ctx: &egui::Context) -> (ShelfApp, Vec<u64>) {
        let mut app = app(ctx, Tab::History);
        let ids = {
            let mut s = app.store.lock_or_recover();
            s.clips.clear();
            s.secrets.clear();
            s.settings.save_duplicates = false;
            for t in ["echo", "delta", "charlie", "bravo", "alpha"] {
                s.add_text(t.into());
            }
            s.clips.iter().map(|c| c.id).collect::<Vec<u64>>()
        };
        app.history.selected = Some(ids[0]);
        app.history.search.clear();
        app.history.filter = crate::history_ui::Filter::All;
        (app, ids)
    }

    pub(crate) fn draw(app: &mut ShelfApp, ui: &mut egui::Ui, ctx: &egui::Context) {
        app.history_tab(ui, ctx);
        // The dialogs are drawn after the screen, as `update` does.
        app.edit_text_dialog(ctx);
    }

    pub(crate) fn frame_mods(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        t: f64,
        mods: M,
        events: Vec<egui::Event>,
    ) -> Nodes {
        let mut all = vec![egui::Event::ModifiersChanged(mods)];
        all.extend(events);
        st::frame(ctx, app, t, all, draw)
    }

    pub(crate) fn key_with(key: egui::Key, modifiers: M) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    pub(crate) fn row_center(nodes: &Nodes, label: &str) -> egui::Pos2 {
        let b = nodes
            .iter()
            .filter(|(_, n)| n.role() == egui::accesskit::Role::ListItem)
            .find(|(_, n)| {
                n.label()
                    .is_some_and(|l| l == label || l.starts_with(&format!("{label},")))
            })
            .and_then(|(_, n)| n.bounds())
            .unwrap_or_else(|| panic!("no row {label:?}: {}", st::spoken(nodes)));
        egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32)
    }

    /// Click the row named `label` with `mods` held; returns the frame after.
    pub(crate) fn click_row(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        t: &mut f64,
        label: &str,
        mods: M,
    ) -> Nodes {
        let nodes = frame_mods(ctx, app, *t, mods, vec![]);
        let at = row_center(&nodes, label);
        *t += 0.1;
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: mods,
        };
        frame_mods(
            ctx,
            app,
            *t,
            mods,
            vec![egui::Event::PointerMoved(at), button(true), button(false)],
        );
        *t += 0.1;
        frame_mods(ctx, app, *t, M::NONE, vec![])
    }

    pub(crate) fn press(
        ctx: &egui::Context,
        app: &mut ShelfApp,
        t: &mut f64,
        key: egui::Key,
        mods: M,
    ) {
        *t += 0.1;
        frame_mods(ctx, app, *t, M::NONE, vec![key_with(key, mods)]);
    }

    /// Shift-click picks a range, ⌘-click (Ctrl-click) adds or takes out one, a plain click is
    /// only that row, and ⌘-click no longer copies (that is ⌘Enter now).
    #[test]
    fn shift_click_picks_a_range_and_command_click_toggles() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = five(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "bravo", M::NONE);
        assert!(
            app.history.picks.ids().is_empty(),
            "a plain click: nothing extra"
        );
        assert_eq!(app.history.selected, Some(ids[1]));
        click_row(&ctx, &mut app, &mut t, "delta", M::SHIFT);
        assert_eq!(app.history.picks.ids(), [ids[1], ids[2], ids[3]]);
        let nodes = click_row(&ctx, &mut app, &mut t, "charlie", M::COMMAND);
        assert_eq!(app.history.picks.ids(), [ids[1], ids[3]]);
        assert!(
            has(&nodes, "bravo, 1 of 2 selected"),
            "{}",
            st::spoken(&nodes)
        );
        assert!(has(&nodes, "delta, 2 of 2 selected"));
        assert!(has(&nodes, "2 items selected"), "the panel says how many");
        click_row(&ctx, &mut app, &mut t, "charlie", M::COMMAND);
        assert_eq!(
            app.history.picks.ids(),
            [ids[1], ids[3], ids[2]],
            "again: at the end"
        );
        assert_eq!(app.clipboard.writes, 0, "⌘-click never copies");
        let nodes = click_row(&ctx, &mut app, &mut t, "echo", M::NONE);
        assert!(
            app.history.picks.ids().is_empty(),
            "a plain click clears the picks"
        );
        assert_eq!(app.history.selected, Some(ids[4]));
        assert!(!has(&nodes, "2 items selected"));
    }

    /// ⇧↑ ⇧↓ grow and shrink a range; ⌘↓ (Ctrl) moves without changing it and the toggle key
    /// adds the row the focus reached; a plain arrow picks only that row.
    #[test]
    fn keys_pick_a_range_move_and_toggle() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = five(&ctx);
        let mut t = 1.0;
        frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
        press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::SHIFT);
        press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::SHIFT);
        assert_eq!(app.history.picks.ids(), [ids[0], ids[1], ids[2]]);
        press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::SHIFT);
        assert_eq!(app.history.picks.ids(), [ids[0], ids[1]]);
        press(&ctx, &mut app, &mut t, egui::Key::ArrowUp, M::SHIFT);
        assert!(app.history.picks.ids().is_empty(), "one row: nothing extra");
        assert_eq!(app.history.selected, Some(ids[0]));
        press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::NONE);
        assert_eq!(app.history.selected, Some(ids[1]));
        press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::COMMAND);
        press(&ctx, &mut app, &mut t, egui::Key::ArrowDown, M::COMMAND);
        assert_eq!(app.history.selected, Some(ids[3]));
        assert_eq!(
            app.history.picks.ids(),
            [ids[1]],
            "the row it left stays picked"
        );
        let (mods, key) = crate::keys::toggle_keys();
        press(&ctx, &mut app, &mut t, key, mods);
        assert_eq!(app.history.picks.ids(), [ids[1], ids[3]]);
        press(&ctx, &mut app, &mut t, key, mods);
        assert_eq!(app.history.picks.ids(), [ids[1]], "toggled off again");
    }

    /// With text in the search box the toggle key (⇧Space) is left to the text; an empty
    /// search box counts as the list.
    #[test]
    fn the_toggle_key_waits_while_the_search_has_text() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = five(&ctx);
        frame_mods(&ctx, &mut app, 1.0, M::NONE, vec![]);
        ctx.memory_mut(|m| m.request_focus(crate::history_ui::history_search_id()));
        frame_mods(&ctx, &mut app, 1.1, M::NONE, vec![]);
        let (mods, key) = crate::keys::toggle_keys();
        let mut t = 1.2;
        press(&ctx, &mut app, &mut t, key, mods);
        assert_eq!(app.history.picks.ids(), [ids[0]], "empty search: it picks");
        app.history.picks.clear();
        app.history.search = "a".into();
        ctx.memory_mut(|m| m.request_focus(crate::history_ui::history_search_id()));
        frame_mods(&ctx, &mut app, 2.0, M::NONE, vec![]);
        app.history.selected = Some(ids[0]);
        press(&ctx, &mut app, &mut t, key, mods);
        assert!(
            app.history.picks.ids().is_empty(),
            "text in the box: a typed space"
        );
        let mut t2 = 3.0;
        press(&ctx, &mut app, &mut t2, egui::Key::Space, M::NONE);
        assert!(app.history.picks.len() <= 1, "Space alone never picks");
    }

    /// Enter pastes the picks joined in pick order with Settings' separator; ⌘Enter only copies;
    /// nothing joined becomes a History item.
    #[test]
    fn enter_pastes_the_picks_joined_in_pick_order() {
        use clipcraft_selection::JoinSeparator as J;
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = five(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "charlie", M::NONE);
        click_row(&ctx, &mut app, &mut t, "alpha", M::COMMAND);
        click_row(&ctx, &mut app, &mut t, "delta", M::COMMAND);
        assert_eq!(app.history.picks.ids(), [ids[2], ids[0], ids[3]]);
        let before = app.store.lock_or_recover().clips.len();
        for (sep, want) in [
            (J::NewLine, "charlie\nalpha\ndelta"),
            (J::BlankLine, "charlie\n\nalpha\n\ndelta"),
            (J::Space, "charlie alpha delta"),
            (J::Nothing, "charliealphadelta"),
        ] {
            app.store.lock_or_recover().settings.join_separator = sep;
            press(&ctx, &mut app, &mut t, egui::Key::Enter, M::COMMAND);
            assert_eq!(app.clipboard.last_text.as_deref(), Some(want), "{sep:?}");
            assert_eq!(app.history.picks.len(), 3, "the picks stay after a copy");
        }
        assert_eq!(
            app.store.lock_or_recover().clips.len(),
            before,
            "the joined text is not a History item"
        );
        // Enter does the same (here: copies, as in a check picture), and each item counts as used.
        app.store.lock_or_recover().settings.join_separator = J::NewLine;
        press(&ctx, &mut app, &mut t, egui::Key::Enter, M::NONE);
        assert_eq!(
            app.clipboard.last_text.as_deref(),
            Some("charlie\nalpha\ndelta")
        );
        let s = app.store.lock_or_recover();
        for id in [ids[2], ids[3], ids[0]] {
            assert_eq!(s.clips.iter().find(|c| c.id == id).unwrap().uses, 5);
        }
        assert_eq!(s.clips.iter().find(|c| c.id == ids[1]).unwrap().uses, 0);
    }

    /// Pictures and secrets in a mixed selection are left out of the joined text, and the toast
    /// says what.
    #[test]
    fn a_mixed_selection_leaves_out_pictures_and_secrets_and_says_so() {
        crate::i18n::set_language(crate::i18n::Language::English);
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = five(&ctx);
        let (pic, secret) = {
            let mut s = app.store.lock_or_recover();
            s.add_image(2, 2, vec![0; 16], 4242);
            s.add_secret_ref(77);
            let pic = s.clips.iter().find(|c| c.is_image()).unwrap().id;
            let secret = s.clips.iter().find(|c| c.secret_id().is_some()).unwrap().id;
            (pic, secret)
        };
        app.history.picks.toggle(ids[0], None);
        app.history.picks.toggle(pic, None);
        app.history.picks.toggle(secret, None);
        app.history.picks.toggle(ids[2], None);
        let order = app.history.picks.ids().to_vec();
        app.use_clips_joined(&ctx, &order, crate::app::How::CopyOnly);
        assert_eq!(app.clipboard.last_text.as_deref(), Some("alpha\ncharlie"));
        let toast = app
            .toasts
            .current
            .as_ref()
            .map(|t| t.msg.clone())
            .unwrap_or_default();
        assert!(toast.contains("1 picture, 1 secret"), "{toast}");
        // Nothing but a picture and a secret: nothing is written.
        app.clipboard.last_text = None;
        app.use_clips_joined(&ctx, &[pic, secret], crate::app::How::Use);
        assert_eq!(app.clipboard.last_text, None);
        let toast = app
            .toasts
            .current
            .as_ref()
            .map(|t| t.msg.clone())
            .unwrap_or_default();
        assert!(toast.contains("Nothing to paste together"), "{toast}");
    }

    /// Delete takes every picked item, one Undo brings them all back in place; the next row is
    /// selected.
    #[test]
    fn delete_removes_all_picked_and_one_undo_restores_them() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = five(&ctx);
        let mut t = 1.0;
        click_row(&ctx, &mut app, &mut t, "bravo", M::NONE);
        click_row(&ctx, &mut app, &mut t, "delta", M::COMMAND);
        click_row(&ctx, &mut app, &mut t, "echo", M::COMMAND);
        assert_eq!(app.history.picks.ids(), [ids[1], ids[3], ids[4]]);
        press(&ctx, &mut app, &mut t, egui::Key::Backspace, M::COMMAND);
        let left: Vec<u64> = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(left, [ids[0], ids[2]], "the three are gone");
        assert!(app.history.picks.ids().is_empty());
        assert_eq!(
            app.history.selected,
            Some(ids[0]),
            "the row before is selected"
        );
        assert!(app.undo_open(&ctx), "one Undo for all");
        app.undo_delete(&ctx);
        let back: Vec<u64> = app
            .store
            .lock_or_recover()
            .clips
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(back, ids, "all of them, in their places");
    }

    /// Esc puts the picks away first; the next Esc clears the search, as before.
    #[test]
    fn esc_clears_the_picks_before_the_search() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = five(&ctx);
        let mut t = 1.0;
        app.history.search = "a".into();
        app.history.picks.toggle(ids[1], Some(ids[0]));
        assert!(app.history.picks.is_multi());
        press(&ctx, &mut app, &mut t, egui::Key::Escape, M::NONE);
        assert!(app.history.picks.ids().is_empty());
        assert_eq!(app.history.search, "a", "the search is still there");
        press(&ctx, &mut app, &mut t, egui::Key::Escape, M::NONE);
        assert_eq!(app.history.search, "", "the second Esc does what it did");
    }

    /// ⌘P pins all picked items (or unpins when all are), ⌘T makes the texts temporary,
    /// ⇧⌘S adds them to snippets in list order.
    #[test]
    fn pin_temporary_and_add_to_snippets_act_on_the_whole_selection() {
        let ctx = crate::theme::a11y_check::context();
        let (mut app, ids) = five(&ctx);
        let mut t = 1.0;
        frame_mods(&ctx, &mut app, 0.5, M::NONE, vec![]);
        app.history.picks.toggle(ids[3], None);
        app.history.picks.toggle(ids[1], None);
        press(&ctx, &mut app, &mut t, egui::Key::P, M::COMMAND);
        {
            let s = app.store.lock_or_recover();
            let pinned: Vec<u64> = s.clips.iter().filter(|c| c.pinned).map(|c| c.id).collect();
            assert_eq!(pinned.len(), 2);
            assert!(pinned.contains(&ids[1]) && pinned.contains(&ids[3]));
        }
        press(&ctx, &mut app, &mut t, egui::Key::P, M::COMMAND);
        assert!(
            app.store.lock_or_recover().clips.iter().all(|c| !c.pinned),
            "all pinned: unpinned"
        );
        press(&ctx, &mut app, &mut t, egui::Key::T, M::COMMAND);
        let temporary = |app: &ShelfApp| {
            app.store
                .lock_or_recover()
                .clips
                .iter()
                .filter(|c| c.sensitive.is_some())
                .count()
        };
        assert_eq!(temporary(&app), 2);
        press(&ctx, &mut app, &mut t, egui::Key::T, M::COMMAND);
        assert_eq!(temporary(&app), 0, "all temporary: kept");
        let folder = app.store.lock_or_recover().folders.first().map(|f| f.id);
        app.snippets.sel_folder = folder;
        let count = |app: &ShelfApp| {
            app.store
                .lock_or_recover()
                .folders
                .iter()
                .map(|f| f.snippets.len())
                .sum::<usize>()
        };
        let before = count(&app);
        press(&ctx, &mut app, &mut t, egui::Key::S, M::COMMAND | M::SHIFT);
        assert_eq!(count(&app), before + 2);
        let s = app.store.lock_or_recover();
        let f = s
            .folders
            .iter()
            .find(|f| Some(f.id) == app.snippets.sel_folder)
            .unwrap();
        let last: Vec<&str> = f
            .snippets
            .iter()
            .rev()
            .take(2)
            .rev()
            .map(|sn| sn.content.as_str())
            .collect();
        assert_eq!(last, ["bravo", "delta"], "in list order");
    }
}
