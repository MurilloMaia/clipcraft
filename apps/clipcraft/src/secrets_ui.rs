//! The Secrets screen (Slate, spec §6.3) and the "Save to Secrets" / "Change value…" dialogs:
//! the list in the middle column, the selected secret on the right.

use crate::app::{How, Pick, ShelfApp};
use crate::i18n::{t, tf};
use crate::icons::Icon;
use crate::snippets_ui::{Answer, confirm_in_place, hairline, search_box};
use crate::store;
use crate::sync::LockExt;
use crate::theme::{self as th, Hint, Step, Weight, tok};
use crate::tour_ui::{Anchor, TourAnchor};
use crate::widgets::{self as w, Kind, RowSpec, TileKind, field_label, name_field};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Layout, Margin, Panel, RichText, Sense, pos2, vec2,
};

/// The Secrets screen's state.
#[derive(Default)]
pub(crate) struct SecretsState {
    /// The selected secret, shown in the detail panel.
    pub(crate) selected: Option<u64>,
    /// Every secret's name by id, copied from the store as History is drawn: its search and
    /// its rows find and show a secret by name.
    pub(crate) names: std::collections::HashMap<u64, String>,
    /// Which store, at which version, `names` was built from (#384): it is rebuilt only when
    /// either changes, not every frame.
    names_key: Option<(usize, u64)>,
    /// How many times `names` was rebuilt, for the tests.
    #[cfg(test)]
    pub(crate) names_builds: u32,
    /// The search box's text.
    pub(crate) search: String,
    /// The secret whose value is shown, with the value (masked again after `REVEAL_SECS`).
    pub(crate) revealed: Option<(u64, String)>,
    /// When `revealed` was shown.
    pub(crate) shown_at: f64,
    /// "Save to Secrets" or "Change value…", while open.
    pub(crate) dialog: Option<SecretDraft>,
    /// The secret waiting for its "Delete?" to be answered.
    pub(crate) confirm_delete: Option<u64>,
}

impl SecretsState {
    /// Bring `names` up to date with `store` (the secrets' names and the titles of the snippets
    /// history items point to). Every change to a secret, a snippet or the history goes through
    /// `Store::touch`, which bumps `version`, so the names are rebuilt only after one;
    /// `owner` tells stores apart (practice mode swaps the store).
    pub(crate) fn refresh_names(&mut self, owner: usize, store: &store::Store) {
        let key = (owner, store.version);
        if self.names_key == Some(key) {
            return;
        }
        self.names = store
            .secrets
            .iter()
            .map(|x| (x.id, x.name.clone()))
            .collect();
        self.names.extend(store.linked_snippet_titles());
        self.names_key = Some(key);
        #[cfg(test)]
        {
            self.names_builds += 1;
        }
    }
}

pub struct SecretDraft {
    pub name: String,
    pub value: String,
    /// History item the value came from (removed from the history once saved).
    pub from_clip: Option<u64>,
    pub show: bool,
    /// Saving failed: a plain sentence in the reader's language, and the system's own words
    /// as the detail (#54).
    pub error: Option<(String, String)>,
    pub focus: bool,
    /// "Change value…" (#61): the secret whose value is replaced. The name is fixed and the
    /// value field starts empty.
    pub change: Option<u64>,
    /// "Change value…" asked "Replace the saved value?" and waits for the answer.
    pub confirm: bool,
}

/// The Secrets search box ("Find by name").
pub(crate) fn secret_search_id() -> egui::Id {
    egui::Id::unique("secret-search")
}

/// The check-picture hooks run once.
fn hooks_key() -> egui::Id {
    egui::Id::unique("secrets-hooks-done")
}

/// When a secret was last used, short as in the list rows ("2 d", "10 min", "now"), or "never".
pub(crate) fn last_used_short(at: u64, now: u64) -> String {
    if at == 0 {
        return t("never").to_string();
    }
    let d = now.saturating_sub(at);
    match d {
        0..=59 => t("now").to_string(),
        60..=3599 => tf("{} min", &[&(d / 60)]),
        3600..=86_399 => tf("{} h", &[&(d / 3600)]),
        _ => tf("{} d", &[&(d / 86_400)]),
    }
}

/// A dialog's body text: `Body` in `text_secondary`, wrapped. Shown as given.
fn dialog_body(ui: &mut egui::Ui, text: &str) {
    let pal = th::pal(ui.ctx());
    ui.add(
        egui::Label::new(
            RichText::new(text)
                .font(th::font_at(ui.ctx(), Step::Body, Weight::Regular))
                .color(pal.text_secondary),
        )
        .wrap(),
    );
}

/// A secret value typed into a dialog, with its Show / Hide button beside it. Returns the
/// field's response.
fn value_field(ui: &mut egui::Ui, value: &mut String, show: &mut bool) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let label = if *show { t("Hide") } else { t("Show") };
        let btn_w = ui
            .painter()
            .layout_no_wrap(
                label.to_string(),
                th::font_at(ui.ctx(), Step::Body, Weight::Medium),
                Color32::PLACEHOLDER,
            )
            .size()
            .x
            + 48.0;
        let r = ui.add(th::field(
            egui::TextEdit::singleline(value)
                .password(!*show)
                .desired_width(ui.available_width() - btn_w - 8.0),
        ));
        if w::button_icon(
            ui,
            Kind::Secondary,
            Some(if *show { Icon::EyeOff } else { Icon::Eye }),
            label,
        )
        .clicked()
        {
            *show = !*show;
        }
        r
    })
    .inner
}

/// The width of a dialog's content (spec §4.9: 400 to confirm, 480 for a form; padding 20).
fn dialog_inner(width: f32) -> f32 {
    width - 40.0
}

impl ShelfApp {
    /// The "Change value…" dialog (`07-05`), then "Replace the value saved in …?" (`07-06`)
    /// before the old value is overwritten, with Cancel as the safe default; a vault error
    /// shows as an error toast and the dialog stays open so nothing typed is lost.
    fn change_value_ui(&mut self, ctx: &egui::Context, mut d: SecretDraft, id: u64) {
        let mut keep_open = true;
        let mut write = false;
        let place = self.store.lock_or_recover().vault.place();
        let modal_id = egui::Id::unique("secret-change-dialog");
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = crate::detail::BLOCK_GAP;
            if d.confirm {
                ui.set_width(dialog_inner(tok::DIALOG_W_CONFIRM));
                th::dialog_title(ui, &tf("Replace the value saved in {}?", &[&t(place)]));
                dialog_body(ui, t("The old value can't be brought back. The name, the pin and the history entry stay as they are."));
                w::status(ui, w::StatusKind::Danger, t("This can't be undone."));
                let b = w::dialog_buttons(ui, "Cancel", "Replace value", Kind::DangerFill, None);
                // Cancel is the safe default (it has the focus: Enter or Space presses it).
                crate::views::focus_once(ui, modal_id, &b.cancel);
                if b.cancel.hint_action("dialog.cancel").clicked() {
                    d.confirm = false;
                    crate::views::forget_focus(ui.ctx(), modal_id);
                }
                if b.confirm.clicked() {
                    write = true;
                }
                return;
            }
            ui.set_width(dialog_inner(tok::DIALOG_W_FORM));
            th::dialog_title(ui, &tf("Change the value of “{}”", &[&d.name]));
            dialog_body(ui, &tf("The new value replaces the old one in {}. The name and everything else stay.", &[&t(place)]));
            let value_r = ui
                .vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = crate::detail::FIELD_GAP;
                    field_label(ui, t("New value"));
                    value_field(ui, &mut d.value, &mut d.show)
                })
                .inner;
            name_field(&value_r, t("New value"));
            if d.focus {
                value_r.request_focus();
                d.focus = false;
            }
            // ast-grep-ignore: no-raw-key (Enter in a text row adds what was typed)
            let enter_in_field = value_r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let b = w::dialog_buttons(ui, "Cancel", "Save new value", Kind::Primary, None);
            if b.cancel.hint_action("dialog.cancel").clicked() {
                keep_open = false;
            }
            let can = !d.value.is_empty();
            if can && (b.confirm.hint_action("dialog.press").clicked() || enter_in_field) {
                d.confirm = true;
                d.show = false;
            }
        });
        if resp.should_close() {
            // Esc on the question goes back to the field; otherwise it closes the dialog.
            if d.confirm && !write {
                d.confirm = false;
            } else {
                keep_open = false;
            }
            crate::views::forget_focus(ctx, modal_id);
        }
        if write {
            crate::views::forget_focus(ctx, modal_id);
            let res = crate::store::change_secret_value_in(&self.store, id, &d.value);
            match res {
                Ok(()) => {
                    self.secrets.revealed = None;
                    self.toasts
                        .success(ctx, tf("Changed the value of “{}”", &[&d.name]));
                    keep_open = false;
                }
                Err(e) => {
                    self.toasts.error(
                        ctx,
                        t("Couldn't save the new value in the system vault."),
                        Some(e.to_string()),
                    );
                    d.confirm = false;
                }
            }
        }
        if keep_open {
            self.secrets.dialog = Some(d);
        }
    }

    /// "Save to Secrets" (`07-04`) and "New secret": a name and a value.
    pub(crate) fn secret_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.secrets.dialog.take() else {
            return;
        };
        if let Some(id) = d.change {
            return self.change_value_ui(ctx, d, id);
        }
        let mut keep_open = true;
        let mut saved: Option<u64> = None;
        let place = self.store.lock_or_recover().vault.place();
        let resp = th::dialog(ctx, egui::Id::unique("secret-dialog")).show(ctx, |ui| {
            ui.set_width(dialog_inner(tok::DIALOG_W_FORM));
            ui.spacing_mut().item_spacing.y = crate::detail::BLOCK_GAP;
            th::dialog_title(ui, t("Save to Secrets"));
            dialog_body(
                ui,
                &tf(
                    "Kept in {} under a name you choose. It stays until you delete it.",
                    &[&t(place)],
                ),
            );
            let r = ui
                .vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = crate::detail::FIELD_GAP;
                    field_label(ui, t("Name"));
                    let r = ui.add(
                        th::field(egui::TextEdit::singleline(&mut d.name))
                            .desired_width(f32::INFINITY),
                    );
                    name_field(&r, t("Name"));
                    crate::detail::note(ui, t("e.g. Bank card, Wi-Fi at home, GitHub token"));
                    r
                })
                .inner;
            if d.focus {
                r.request_focus();
                d.focus = false;
            }
            let value_r = ui
                .vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = crate::detail::FIELD_GAP;
                    field_label(ui, t("Secret"));
                    value_field(ui, &mut d.value, &mut d.show)
                })
                .inner;
            name_field(&value_r, t("Secret"));
            // Enter saves only from the two fields (a single-line field gives up the focus on
            // Enter). On a button, Enter presses that button, so it never saves by surprise.
            let enter_in_field = (r.lost_focus() || value_r.lost_focus())
                // ast-grep-ignore: no-raw-key (Enter in a text row adds what was typed)
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if let Some((plain, detail)) = &d.error {
                w::status(ui, w::StatusKind::Danger, plain);
                crate::detail::note(ui, detail);
            }
            let b = w::dialog_buttons(ui, "Cancel", "Save", Kind::Primary, None);
            if b.cancel.hint_action("dialog.cancel").clicked() {
                keep_open = false;
            }
            let can = !d.value.is_empty() && !d.name.trim().is_empty();
            if can && (b.confirm.hint_action("dialog.press").clicked() || enter_in_field) {
                let res = crate::store::add_secret_in(&self.store, &d.name, &d.value);
                match res {
                    Ok(id) => saved = Some(id),
                    Err(e) => {
                        d.error = Some((
                            t("Couldn't save the secret in the system vault.").to_string(),
                            e.to_string(),
                        ));
                    }
                }
            }
        });
        if resp.should_close() {
            keep_open = false;
        }
        if let Some(id) = saved {
            self.secret_saved(ctx, id, d.from_clip, &d.name);
            keep_open = false;
        }
        if keep_open {
            self.secrets.dialog = Some(d);
        }
    }

    /// After a secret `id` was saved (by "Save to Secrets", "New secret", or a tour's Show
    /// me): the item it came from becomes its name-only entry in the history, the secret is
    /// selected, and a toast says so.
    pub(crate) fn secret_saved(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        from_clip: Option<u64>,
        name: &str,
    ) {
        {
            // The value now lives in the vault; the history keeps only the name, with a padlock.
            let mut st = self.store.lock_or_recover();
            // add_secret already replaced matching plain copies; if the value was edited,
            // the item it came from still becomes the secret's entry.
            if let Some(cid) = from_clip
                && st.clips.iter().any(|c| c.id == cid && c.text().is_some())
            {
                let others: Vec<u64> = st
                    .clips
                    .iter()
                    .filter(|c| c.secret_id() == Some(id))
                    .map(|c| c.id)
                    .collect();
                for o in others {
                    st.remove(o);
                }
                st.convert_to_secret_ref(cid, id);
            }
        }
        self.secrets.selected = Some(id);
        self.secrets.revealed = None;
        self.tours.observe(crate::tours::TourEvent::SecretSaved);
        self.toasts
            .success(ctx, tf("Saved “{}” to Secrets", &[&name.trim()]));
    }

    /// Save the history item `clip` to Secrets under the name "Save to Secrets" suggests,
    /// without asking (the `secrets` tour's Show me, in practice mode: its memory-only vault).
    /// Returns the secret's id.
    pub(crate) fn save_clip_as_secret(&mut self, ctx: &egui::Context, clip: u64) -> Option<u64> {
        let (name, value) = self.secret_draft(clip)?;
        let id = crate::store::add_secret_in(&self.store, &name, &value).ok()?;
        self.secret_saved(ctx, id, Some(clip), &name);
        Some(id)
    }

    /// Check pictures only, once: `CLIPCRAFT_CHANGE_SECRET=1|confirm` and
    /// `CLIPCRAFT_OPEN_DIALOG=change-value|replace-value` open "Change value…" on the selected
    /// secret (at its question for `confirm` / `replace-value`), `CLIPCRAFT_CONFIRM=delete-secret`
    /// asks "Delete this secret?" in place, and `CLIPCRAFT_SHOW_SECRET=1` shows its value (the
    /// sample vault is in memory).
    fn secret_hooks(&mut self, ctx: &egui::Context, secrets: &[crate::secrets::SecretMeta]) {
        if self.screenshot.is_none()
            || ctx.data(|d| d.get_temp::<bool>(hooks_key()).unwrap_or(false))
        {
            return;
        }
        ctx.data_mut(|d| d.insert_temp(hooks_key(), true));
        let Some(x) = self
            .secrets
            .selected
            .and_then(|id| secrets.iter().find(|x| x.id == id))
        else {
            return;
        };
        let var = crate::hooks::var;
        let change = match (
            var("CLIPCRAFT_CHANGE_SECRET").as_deref(),
            var("CLIPCRAFT_OPEN_DIALOG").as_deref(),
        ) {
            (Some("confirm"), _) | (_, Some("replace-value")) => Some(true),
            (Some(_), _) | (_, Some("change-value")) => Some(false),
            _ => None,
        };
        if let Some(confirm) = change {
            self.secrets.open_change_value(x.id, &x.name);
            if let Some(d) = self.secrets.dialog.as_mut() {
                d.value = "new value".into();
                d.confirm = confirm;
            }
        }
        if var("CLIPCRAFT_CONFIRM").as_deref() == Some("delete-secret") {
            self.secrets.confirm_delete = Some(x.id);
        }
        if var("CLIPCRAFT_SHOW_SECRET").is_some() {
            self.toggle_secret_shown(ctx, x.id);
        }
    }

    /// Delete a secret for good (after it was confirmed).
    fn delete_secret_now(&mut self, ctx: &egui::Context, id: u64) {
        let res = crate::store::delete_secret_in(&self.store, id);
        match res {
            Ok(()) => {
                self.tours.observe(crate::tours::TourEvent::Deleted(
                    crate::tours::ItemKind::Secret,
                ));
                self.toasts.success(ctx, t("Secret deleted"));
            }
            Err(e) => self.toasts.error(
                ctx,
                t("Couldn't delete the secret from the system vault."),
                Some(e.to_string()),
            ),
        }
        self.secrets.confirm_delete = None;
        self.secrets.revealed = None;
    }

    pub(crate) fn secrets_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let keys = self.list_keys(ctx);
        let (secrets, pinned, place, ttl, wipe, auto_paste) = {
            let s = self.store.lock_or_recover();
            let pinned: std::collections::HashSet<u64> = s
                .clips
                .iter()
                .filter(|c| c.pinned)
                .filter_map(super::store::Clip::secret_id)
                .collect();
            (
                s.secrets.clone(),
                pinned,
                s.vault.place(),
                s.settings.sensitive_ttl_secs as u64,
                s.settings.clear_clipboard_on_expire,
                s.settings.auto_paste,
            )
        };
        if self
            .secrets
            .selected
            .is_none_or(|id| !secrets.iter().any(|x| x.id == id))
        {
            self.secrets.selected = secrets.first().map(|x| x.id);
        }
        self.secret_hooks(ctx, &secrets);
        // A shown value is masked again after `REVEAL_SECS` (the app checks it every frame too).
        if self.secrets.revealed.is_some()
            && crate::app::reveal_over(self.secrets.shown_at, ctx.input(|i| i.time))
        {
            self.secrets.revealed = None;
        }
        // A pending "Delete this secret?" belongs to the secret it was asked for.
        if self.secrets.confirm_delete.is_some()
            && self.secrets.confirm_delete != self.secrets.selected
        {
            self.secrets.confirm_delete = None;
        }
        // Keyboard: ↑ ↓ move, Enter uses it (pastes if that's on), ⌘/Ctrl+Enter copies.
        let q = self.secrets.search.trim().to_lowercase();
        let ids: Vec<u64> = secrets
            .iter()
            .filter(|x| q.is_empty() || x.name.to_lowercase().contains(&q))
            .map(|x| x.id)
            .collect();
        if keys.up || keys.down {
            self.secrets.selected =
                crate::keys::step(&ids, self.secrets.selected, if keys.up { -1 } else { 1 });
            self.secrets.revealed = None;
            self.shell.scroll_to_sel = true;
        }
        if let Some(n) = keys.quick
            && let Some(id) = ids.get(n)
        {
            self.secrets.selected = Some(*id);
            self.pick(ctx, Pick::Secret(*id), How::Use);
        }
        if (keys.enter || keys.copy_only)
            && let Some(id) = self.secrets.selected
        {
            self.pick(
                ctx,
                Pick::Secret(id),
                if keys.enter { How::Use } else { How::CopyOnly },
            );
        }
        // ⌘N new, ⌘I show / hide, ⌘P pin in history, ⌘⌫ delete (press twice to confirm).
        if keys.new {
            self.secrets.open_dialog(None, "", "");
        }
        if let Some(id) = self.secrets.selected {
            if keys.show {
                self.toggle_secret_shown(ctx, id);
            }
            if keys.pin {
                let mut s = self.store.lock_or_recover();
                let pinned = s.secret_pinned(id);
                s.set_secret_pinned(id, !pinned);
            }
            if keys.delete {
                if self.secrets.confirm_delete == Some(id) {
                    self.delete_secret_now(ctx, id);
                } else {
                    self.secrets.confirm_delete = Some(id);
                }
            }
        }
        let note = tf(
            "Secrets are stored in {}, not in ClipCraft's files.",
            &[&t(place)],
        );

        // No secrets yet (`03-04`): the whole content says what they are for.
        if secrets.is_empty() {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(Margin::same(16)),
                )
                .show(ui, |ui| {
                    ui.add_space((ui.available_height() / 2.0 - 90.0).max(16.0));
                    let text = format!(
                        "{} {}",
                        t("Keep passwords, card numbers and keys safe with a name."),
                        note
                    );
                    w::empty_state(ui, Icon::Lock, t("No secrets yet"), &text, |ui| {
                        if w::button_icon(ui, Kind::Secondary, Some(Icon::Plus), "New secret")
                            .hint_action("secrets.new")
                            .clicked()
                        {
                            self.secrets.open_dialog(None, "", "");
                        }
                    });
                });
            return;
        }

        // ---------------------------------------------------------------- detail (right)
        let (details_default, details_min, details_max) =
            crate::shell::detail_size(ctx.content_rect().width());
        // The detail panel is hidden while the list shows nothing (spec §4.15).
        if let Some(meta) = self
            .secrets
            .selected
            .filter(|id| ids.contains(id))
            .and_then(|id| secrets.iter().find(|x| x.id == id).cloned())
        {
            Panel::right("secret-details")
                .resizable(true)
                .default_size(details_default)
                .min_size(details_min)
                .max_size(details_max)
                .frame(
                    egui::Frame::new()
                        .fill(th::surface_fill(ctx))
                        .inner_margin(Margin::same(16)),
                )
                .show(ui, |ui| {
                    self.secret_detail(
                        ui,
                        ctx,
                        &meta,
                        pinned.contains(&meta.id),
                        place,
                        auto_paste,
                        wipe,
                        ttl,
                    );
                });
        }

        // ---------------------------------------------------------------- list (middle)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                let col_w = ui.available_width();
                ui.set_max_width(col_w);
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    // The note under the list: where the values really are.
                    crate::detail::note(ui, &note);
                    ui.add_space(8.0);
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        // Search + New secret, as above the Snippets list.
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let g = ui.painter().layout_no_wrap(
                                t("New secret").to_string(),
                                th::font_at(ctx, Step::Body, Weight::Medium),
                                Color32::PLACEHOLDER,
                            );
                            let new_w = 12.0 + 24.0 + g.size().x + 12.0;
                            search_box(
                                ui,
                                &mut self.secrets.search,
                                secret_search_id(),
                                t("Find by name"),
                                (ui.available_width() - new_w - 8.0).max(120.0),
                            );
                            if w::button_icon(ui, Kind::Secondary, Some(Icon::Plus), "New secret")
                                .hint_action("secrets.new")
                                .clicked()
                            {
                                self.secrets.open_dialog(None, "", "");
                            }
                        });
                        ui.add_space(8.0);
                        if ids.is_empty() {
                            ui.add_space((ui.available_height() / 2.0 - 90.0).max(24.0));
                            let text = tf("Nothing matches “{}”", &[&self.secrets.search.trim()]);
                            w::empty_state(ui, Icon::Search, t("No matches"), &text, |ui| {
                                if w::button(ui, Kind::Secondary, "Clear search").clicked() {
                                    self.secrets.search.clear();
                                }
                            });
                            return;
                        }
                        let now = crate::store::now_secs();
                        egui::ScrollArea::vertical()
                            .id_salt("secrets")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                // A 2-point inset inside the clip, so focus rings are whole (spec §7.1).
                                egui::Frame::new()
                                    .inner_margin(Margin::same(2))
                                    .show(ui, |ui| {
                                        ui.set_max_width(col_w - 4.0);
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        for (n, x) in secrets
                                            .iter()
                                            .filter(|x| ids.contains(&x.id))
                                            .enumerate()
                                        {
                                            let time = last_used_short(x.last_used, now);
                                            let on = self.secrets.selected == Some(x.id);
                                            // Read by its name only: a secret's value never reaches a screen reader.
                                            let r = w::list_row(
                                                ui,
                                                &RowSpec {
                                                    index: Some(n + 1),
                                                    icon: Icon::Lock,
                                                    tile: TileKind::Secret,
                                                    title: &x.name,
                                                    masked: false,
                                                    quiet: crate::widgets::Quiet::default(),
                                                    badge: None,
                                                    pinned: pinned.contains(&x.id),
                                                    time: Some(&time),
                                                    temporary: false,
                                                    selected: on,
                                                    pick: None,
                                                    source_icon: None,
                                                    marks_after_fill: false,
                                                },
                                            );
                                            if let Some(keys) = crate::keymap::quick(n + 1) {
                                                th::paint_hint_in(
                                                    ui,
                                                    r.rect.shrink2(vec2(4.0, 6.0)),
                                                    &keys,
                                                );
                                            }
                                            if on && self.shell.scroll_to_sel {
                                                crate::shell::reveal_above_strip(ui, r.rect);
                                            }
                                            crate::keys::note_row_focus(ctx, &r);
                                            if r.clicked()
                                                || (r.gained_focus()
                                                    && self.secrets.selected != Some(x.id))
                                            {
                                                self.secrets.selected = Some(x.id);
                                                self.secrets.revealed = None;
                                            }
                                            if r.double_clicked() {
                                                self.pick(ctx, Pick::Secret(x.id), How::Use);
                                            }
                                            // Right-click: "Paste" and "Copy only", as in History (#27).
                                            let mut how = None;
                                            r.context_menu(|ui| how = crate::app::use_menu(ui));
                                            if let Some(how) = how {
                                                self.secrets.selected = Some(x.id);
                                                self.pick(ctx, Pick::Secret(x.id), how);
                                            }
                                        }
                                    });
                                // Room at the end while the shortcut strip covers the bottom (spec §5.3).
                                crate::shell::pad_for_strip(ui);
                            });
                    });
                });
            });
        self.shell.scroll_to_sel = false;
    }

    /// The selected secret (`03-01` … `03-03`): name, Paste · Copy only · Pin · Delete (asks in
    /// place), the name field, the masked value with Show / Hide and its countdown, "Change
    /// value…", the details and the note.
    #[allow(
        clippy::too_many_arguments,
        reason = "a drawing helper: each part comes from a different place in the caller"
    )]
    fn secret_detail(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        meta: &crate::secrets::SecretMeta,
        pinned: bool,
        place: &str,
        auto_paste: bool,
        wipe: bool,
        ttl: u64,
    ) {
        let pal = th::pal(ctx);
        // Header: the lock tile and the name.
        ui.horizontal(|ui| {
            ui.set_height(tok::CONTROL_H);
            ui.spacing_mut().item_spacing.x = 8.0;
            let (tile, _) = ui.allocate_exact_size(vec2(tok::TILE, tok::TILE), Sense::hover());
            w::kind_tile(ui.painter(), tile, Icon::Lock, TileKind::Secret);
            let room = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(room, tok::CONTROL_H), Sense::hover());
            th::text_elided(
                ui.painter(),
                pos2(r.left(), r.center().y),
                Align2::LEFT_CENTER,
                &meta.name,
                th::font_at(ctx, Step::Heading, Weight::SemiBold),
                pal.text_primary,
                room,
            );
        });
        ui.add_space(8.0);
        // Paste · Copy only · Pin · flexible space · Delete.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some(how) = crate::app::use_buttons(ui, auto_paste) {
                self.pick(ctx, Pick::Secret(meta.id), how);
            }
            let pin_name = if pinned {
                "Unpin from history"
            } else {
                "Pin in history"
            };
            if w::icon_button_with(ui, Icon::Pin, pin_name, pinned, false)
                .hint_action("secrets.pin")
                .on_hover_text(t(
                    "Pinned secrets stay at the top of the history and the menu, by name only",
                ))
                .clicked()
            {
                self.store
                    .lock_or_recover()
                    .set_secret_pinned(meta.id, !pinned);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let asking = self.secrets.confirm_delete == Some(meta.id);
                if crate::snippets_ui::delete_button(ui, "Delete secret", asking)
                    .hint_action("list.delete")
                    .clicked()
                {
                    self.secrets.confirm_delete = if asking { None } else { Some(meta.id) };
                }
            });
        });
        if self.secrets.confirm_delete == Some(meta.id) {
            ui.add_space(8.0);
            match confirm_in_place(
                ui,
                egui::Id::unique(("delete-secret", meta.id)),
                t("Delete this secret? You can't undo this."),
                t("Delete secret"),
            ) {
                Answer::Confirm => {
                    self.delete_secret_now(ctx, meta.id);
                    return;
                }
                Answer::Cancel => self.secrets.confirm_delete = None,
                Answer::Waiting => {}
            }
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().id_salt("secret-detail").auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(Margin { left: 2, right: 2 + th::SCROLL_HANDLE_ROOM as i8, top: 2, bottom: 2 }).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                field_label(ui, t("Name"));
                let mut name = meta.name.clone();
                let r = ui.add(th::field(egui::TextEdit::singleline(&mut name)).desired_width(f32::INFINITY));
                name_field(&r, t("Name"));
                if r.changed() {
                    let mut s = self.store.lock_or_recover();
                    if let Some(m) = s.secrets.iter_mut().find(|x| x.id == meta.id) {
                        m.name = name;
                    }
                    s.touch();
                }
                ui.add_space(4.0);
                field_label(ui, t("Secret"));
                let shown = self.secrets.revealed.as_ref().filter(|(id, _)| *id == meta.id).map(|(_, v)| v.clone());
                egui::Frame::new().fill(pal.window).corner_radius(CornerRadius::same(tok::R_CARD)).inner_margin(Margin::same(12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // Painted, not a label: the value is never put in the accessibility tree.
                    let text = shown.clone().unwrap_or_else(|| "••••••••••••".into());
                    let g = ui.painter().layout(text, th::font_at(ctx, Step::Mono, Weight::Regular), pal.text_primary, ui.available_width());
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y.max(20.0)), Sense::hover());
                    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, pal.text_primary);
                    let said = if shown.is_some() { t("Secret value, shown") } else { t("Secret value, hidden") };
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, said));
                    ui.horizontal(|ui| {
                        if let Some(v) = &shown {
                            let n = v.chars().count();
                            crate::detail::note(ui, &crate::i18n::tn(n, "{} character", "{} characters"));
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (icon, label) = if shown.is_some() { (Icon::EyeOff, "Hide") } else { (Icon::Eye, "Show") };
                            if w::button_icon(ui, Kind::Secondary, Some(icon), label).hint_action("secrets.show").tour_anchor(Anchor::SecretShow).clicked() {
                                self.toggle_secret_shown(ctx, meta.id);
                            }
                        });
                    });
                });
                if shown.is_some() {
                    // The countdown until the value is masked again.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        crate::views::reveal_ring(ui, self.secrets.shown_at);
                        let left = (crate::app::REVEAL_SECS - (ui.input(|i| i.time) - self.secrets.shown_at)).clamp(0.0, crate::app::REVEAL_SECS).ceil() as u64;
                        crate::detail::note(ui, &tf("Hidden again in {} s", &[&left]));
                    });
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                ui.add_space(4.0);
                // Change value… (#61): a new value under the same name, pin and history entry.
                if w::button_icon(ui, Kind::Secondary, Some(Icon::Pencil), "Change value…").on_hover_text(t("Save a new value under the same name")).clicked() {
                    self.secrets.open_change_value(meta.id, &meta.name);
                }
                hairline(ui);
                let now = crate::store::now_secs();
                egui::Grid::new("secret-info").num_columns(2).min_col_width(104.0).spacing([12.0, 6.0]).show(ui, |ui| {
                    let label = |ui: &mut egui::Ui, s: &str| field_label(ui, s);
                    let value = |ui: &mut egui::Ui, s: &str| {
                        ui.add(egui::Label::new(RichText::new(s).font(th::font_at(ctx, Step::Body, Weight::Regular)).color(pal.text_primary)).wrap());
                    };
                    label(ui, t("Saved on"));
                    value(ui, &store::shown_date(meta.created));
                    ui.end_row();
                    label(ui, t("Last used"));
                    value(ui, &last_used_short(meta.last_used, now));
                    ui.end_row();
                    label(ui, t("Times used"));
                    value(ui, &meta.uses.to_string());
                    ui.end_row();
                    label(ui, t("Stored in"));
                    // Wrapped, so a long vault name never widens the narrow panel.
                    ui.add(egui::Label::new(RichText::new(t(place)).font(th::font_at(ctx, Step::Body, Weight::Regular)).color(pal.text_primary)).wrap()).tour_anchor(Anchor::SecretStoredIn);
                    ui.end_row();
                });
                let note = if wipe {
                    tf("When you copy a secret it never enters the history, and it is wiped from the clipboard after {} (set in Settings).", &[&crate::views::short_dur(ttl)])
                } else {
                    t("When you copy a secret it never enters the history.").to_string()
                };
                crate::detail::note(ui, &note);
                crate::shell::pad_for_strip(ui);
            });
        });
    }

    /// Detail pane for a secret shown in the history: name only, value on request. It has the
    /// same fixed row as every other History item (#28): the use buttons, Pin, "More ▾" (with
    /// "Open in Secrets") and Delete at the right end, which removes it from the history only.
    /// Show / Hide sits on the value box, like a password field's eye.
    pub(crate) fn secret_preview(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        c: &crate::store::Clip,
        sid: u64,
    ) {
        // The secret variant of History's detail panel (spec §6.1, `01-06`): its name only, the
        // value masked until Show (masked again after 10 s, on Hide and when the window loses
        // the focus, and never read out while masked), Open in Secrets.
        use crate::detail::{GAP, Tile, content_box, header, meta_text, note};
        use crate::theme::{Hint, Step, Weight};
        use crate::widgets::{BadgeKind, Kind, MenuFlags, TileKind};
        let t = crate::i18n::t;
        let pal = crate::theme::pal(ctx);
        let (name, place, meta) = {
            let s = self.store.lock_or_recover();
            (
                s.secret_name(sid).unwrap_or("Secret").to_string(),
                s.vault.place(),
                s.secrets.iter().find(|x| x.id == sid).cloned(),
            )
        };
        ui.spacing_mut().item_spacing.y = crate::detail::BLOCK_GAP;
        header(
            ui,
            &Tile::Icon(crate::icons::Icon::Lock, TileKind::Secret),
            &name,
            &[(t("Secret"), BadgeKind::Secret)],
        );
        let shown = self
            .secrets
            .revealed
            .as_ref()
            .filter(|(id, _)| *id == sid)
            .map(|(_, v)| v.clone());
        let auto_paste = self.store.lock_or_recover().settings.auto_paste;
        let mut open = false;
        let opts = crate::detail::RowOptions {
            pin: Some(c.pinned),
            delete: "Remove from history",
            asking: false,
        };
        let press = crate::detail::action_row(ui, auto_paste, &opts, |ui| {
            if crate::widgets::menu_item(
                ui,
                Some(crate::icons::Icon::External),
                "Open in Secrets",
                crate::keymap::shown("history.open_secrets").as_deref(),
                MenuFlags::default(),
            )
            .clicked()
            {
                open = true;
                ui.close();
            }
        });
        if let Some(how) = press.how {
            self.pick(ctx, Pick::Secret(sid), how);
        }
        if press.pin {
            self.toggle_pin(c.id);
        }
        if press.delete {
            // The secret itself stays saved in Secrets.
            self.delete_from_list(ctx, c.id);
            return;
        }
        let mono = crate::theme::font_at(ctx, Step::Mono, Weight::Regular);
        content_box(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                let label = if shown.is_some() { "Hide" } else { "Show" };
                let w = crate::widgets::button_width(ui, label)
                    + 24.0
                    + if shown.is_some() { 30.0 } else { 0.0 };
                let room = (ui.available_width() - w).max(40.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(room, crate::theme::tok::CONTROL_H),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(room);
                        match &shown {
                            // Shown on purpose: it can be selected and read.
                            Some(v) => {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(v).font(mono.clone()).color(pal.text_primary),
                                    )
                                    .wrap()
                                    .selectable(true),
                                );
                            }
                            None => {
                                ui.label(
                                    RichText::new("••••••••••••")
                                        .font(mono.clone())
                                        .color(pal.text_primary),
                                );
                            }
                        }
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    let icon = if shown.is_some() {
                        crate::icons::Icon::EyeOff
                    } else {
                        crate::icons::Icon::Eye
                    };
                    if crate::widgets::button_icon(ui, Kind::Secondary, Some(icon), label)
                        .hint_action("secrets.show")
                        .on_hover_text(t(label))
                        .clicked()
                    {
                        self.toggle_secret_shown(ctx, sid);
                    }
                    if shown.is_some() {
                        crate::views::reveal_ring(ui, self.secrets.shown_at);
                    }
                });
            });
        });
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = crate::detail::META_ROW_GAP;
            crate::detail::details_heading(ui);
            if let Some(m) = &meta {
                meta_text(ui, t("Saved on"), &store::shown_date(m.created));
                let last = if m.last_used == 0 {
                    t("never").to_string()
                } else {
                    store::shown_date(m.last_used)
                };
                meta_text(ui, t("Last used"), &last);
                meta_text(ui, t("Times used"), &m.uses.to_string());
            }
            meta_text(ui, t("Stored in"), place);
        });
        note(
            ui,
            t(
                "The secret itself stays saved in Secrets. When you copy a secret it never enters the history.",
            ),
        );
        // "Open in Secrets" beside "Remove from history" (under it in the narrow panel).
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(GAP, GAP);
            if crate::widgets::button(ui, Kind::Secondary, "Remove from history").clicked() {
                self.delete_from_list(ctx, c.id);
            }
            if crate::widgets::text_button(ui, "Open in Secrets", None)
                .hint_action("history.open_secrets")
                .clicked()
            {
                open = true;
            }
        });
        if open {
            self.tab = crate::app::Tab::Secrets;
            self.secrets.selected = Some(sid);
        }
    }
}

impl SecretsState {
    pub(crate) fn open_dialog(&mut self, from_clip: Option<u64>, name: &str, value: &str) {
        self.dialog = Some(SecretDraft {
            name: name.to_string(),
            value: value.to_string(),
            from_clip,
            show: false,
            error: None,
            focus: true,
            change: None,
            confirm: false,
        });
    }

    /// "Change value…" on a secret: the same kind of dialog as "Save to Secrets", with the name
    /// fixed and an empty, hidden value field.
    pub(crate) fn open_change_value(&mut self, id: u64, name: &str) {
        self.revealed = None;
        self.dialog = Some(SecretDraft {
            name: name.to_string(),
            value: String::new(),
            from_clip: None,
            show: false,
            error: None,
            focus: true,
            change: Some(id),
            confirm: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{ShelfApp, Tab};
    use crate::snippets_ui::screen_tests::*;
    use crate::sync::LockExt;
    use eframe::egui;

    fn draw(app: &mut ShelfApp, ui: &mut egui::Ui, ctx: &egui::Context) {
        app.secrets_tab(ui, ctx);
        app.secret_dialog_ui(ctx);
    }

    /// #247: ⌘F puts the focus in "Find by name" and selects its text.
    #[test]
    fn find_focuses_and_selects_the_search_box() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Secrets);
        app.secrets.search = "bank".into();
        let id = super::secret_search_id();
        frame(&ctx, &mut app, 1.0, vec![], draw);
        ctx.memory_mut(|m| m.surrender_focus(id));
        frame(&ctx, &mut app, 1.1, vec![], draw);
        assert!(!ctx.memory(|m| m.has_focus(id)));
        frame(
            &ctx,
            &mut app,
            1.2,
            vec![find_press(egui::Modifiers::NONE)],
            draw,
        );
        assert!(all_selected(&ctx, id, "bank"));
    }

    /// Every sample secret value, from the in-memory vault.
    fn values(app: &ShelfApp) -> Vec<String> {
        let s = app.store.lock_or_recover();
        s.secrets
            .iter()
            .map(|m| s.vault.get(m.id).unwrap())
            .collect()
    }

    /// Show reveals the value for 10 s, with its countdown; then it is masked again on its own.
    #[test]
    fn a_shown_secret_is_masked_again_after_ten_seconds() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Secrets);
        let id = app
            .secrets
            .selected
            .or_else(|| app.store.lock_or_recover().secrets.first().map(|m| m.id))
            .unwrap();
        let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
        assert!(has(&nodes, crate::i18n::t("Secret value, hidden")));
        frame(
            &ctx,
            &mut app,
            2.0,
            vec![click(named(&nodes, crate::i18n::t("Show")))],
            draw,
        );
        assert_eq!(
            app.secrets.revealed.as_ref().map(|(x, _)| *x),
            Some(id),
            "Show reveals it"
        );
        let nodes = frame(&ctx, &mut app, 7.0, vec![], draw);
        assert!(app.secrets.revealed.is_some(), "still shown after 5 s");
        assert!(has(&nodes, crate::i18n::t("Secret value, shown")));
        assert!(
            has(&nodes, &crate::i18n::tf("Hidden again in {} s", &[&5])),
            "the countdown says when"
        );
        frame(&ctx, &mut app, 12.1, vec![], draw);
        assert!(app.secrets.revealed.is_none(), "masked again after 10 s");
        // Hide masks it at once.
        let nodes = frame(&ctx, &mut app, 13.0, vec![], draw);
        frame(
            &ctx,
            &mut app,
            13.5,
            vec![click(named(&nodes, crate::i18n::t("Show")))],
            draw,
        );
        let nodes = frame(&ctx, &mut app, 14.0, vec![], draw);
        frame(
            &ctx,
            &mut app,
            14.5,
            vec![click(named(&nodes, crate::i18n::t("Hide")))],
            draw,
        );
        assert!(app.secrets.revealed.is_none());
    }

    /// "Change value…" (#61): asks "Replace the value…?" before it writes, Cancel goes back to
    /// the field, and the confirm writes the new value to the (in-memory) vault, keeping the name.
    #[test]
    fn change_value_asks_then_writes_the_vault() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Secrets);
        let id = app.store.lock_or_recover().secrets[0].id;
        app.secrets.selected = Some(id);
        let (name, old) = {
            let s = app.store.lock_or_recover();
            (s.secrets[0].name.clone(), s.vault.get(id).unwrap())
        };
        let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
        frame(
            &ctx,
            &mut app,
            1.1,
            vec![click(named(&nodes, crate::i18n::t("Change value…")))],
            draw,
        );
        assert_eq!(
            app.secrets.dialog.as_ref().and_then(|d| d.change),
            Some(id),
            "the dialog opens for this secret"
        );
        app.secrets.dialog.as_mut().unwrap().value = "new-pass-2".into();
        let nodes = frame(&ctx, &mut app, 1.2, vec![], draw);
        frame(
            &ctx,
            &mut app,
            1.3,
            vec![click(named(&nodes, crate::i18n::t("Save new value")))],
            draw,
        );
        assert!(
            app.secrets.dialog.as_ref().is_some_and(|d| d.confirm),
            "it asks before overwriting"
        );
        assert_eq!(
            app.store.lock_or_recover().vault.get(id).unwrap(),
            old,
            "nothing written yet"
        );
        // Cancel goes back to the field.
        let nodes = frame(&ctx, &mut app, 1.4, vec![], draw);
        assert!(has(&nodes, crate::i18n::t("This can't be undone.")));
        frame(
            &ctx,
            &mut app,
            1.5,
            vec![click(named(&nodes, crate::i18n::t("Cancel")))],
            draw,
        );
        assert!(
            app.secrets
                .dialog
                .as_ref()
                .is_some_and(|d| !d.confirm && d.value == "new-pass-2"),
            "Cancel keeps what was typed"
        );
        // Save, then Replace value.
        let nodes = frame(&ctx, &mut app, 1.6, vec![], draw);
        frame(
            &ctx,
            &mut app,
            1.7,
            vec![click(named(&nodes, crate::i18n::t("Save new value")))],
            draw,
        );
        let nodes = frame(&ctx, &mut app, 1.8, vec![], draw);
        frame(
            &ctx,
            &mut app,
            1.9,
            vec![click(named(&nodes, crate::i18n::t("Replace value")))],
            draw,
        );
        assert!(app.secrets.dialog.is_none(), "the dialog closes");
        let s = app.store.lock_or_recover();
        assert_eq!(s.vault.get(id).unwrap(), "new-pass-2");
        assert_eq!(s.secrets.iter().find(|m| m.id == id).unwrap().name, name);
    }

    /// Deleting a secret asks in place first (`03-03`); its confirm deletes it from the vault.
    #[test]
    fn delete_secret_asks_in_place_first() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Secrets);
        let id = app.store.lock_or_recover().secrets[0].id;
        app.secrets.selected = Some(id);
        let label = crate::i18n::t("Delete secret");
        let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
        frame(&ctx, &mut app, 1.1, vec![click(named(&nodes, label))], draw);
        let nodes = frame(&ctx, &mut app, 1.2, vec![], draw);
        assert_eq!(app.secrets.confirm_delete, Some(id), "the first click asks");
        assert!(
            app.store.lock_or_recover().vault.get(id).is_ok(),
            "and deletes nothing"
        );
        assert!(has(
            &nodes,
            crate::i18n::t("Delete this secret? You can't undo this.")
        ));
        let buttons = all_named(&nodes, label);
        assert_eq!(buttons.len(), 2);
        frame(&ctx, &mut app, 1.3, vec![click(buttons[1].0)], draw);
        let s = app.store.lock_or_recover();
        assert!(!s.secrets.iter().any(|m| m.id == id));
        assert!(s.vault.get(id).is_err(), "gone from the vault too");
    }

    /// Rows are read by the secret's name, as list items; no value ever reaches the tree, not
    /// even while one is shown on screen.
    #[test]
    fn rows_are_named_and_no_value_reaches_a_screen_reader() {
        let ctx = crate::theme::a11y_check::context();
        let mut app = app(&ctx, Tab::Secrets);
        let names: Vec<String> = app
            .store
            .lock_or_recover()
            .secrets
            .iter()
            .map(|m| m.name.clone())
            .collect();
        let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
        for name in &names {
            let rows: Vec<_> = all_named(&nodes, name)
                .into_iter()
                .filter(|(_, n)| n.role() == egui::accesskit::Role::ListItem)
                .collect();
            assert_eq!(rows.len(), 1, "one row named {name:?}");
        }
        frame(
            &ctx,
            &mut app,
            1.1,
            vec![click(named(&nodes, crate::i18n::t("Show")))],
            draw,
        );
        assert!(app.secrets.revealed.is_some());
        let nodes = frame(&ctx, &mut app, 1.2, vec![], draw);
        let said = spoken(&nodes);
        for v in values(&app) {
            assert!(
                !said.contains(&v),
                "a secret value reached the accessibility tree: {said}"
            );
        }
    }

    #[test]
    fn last_used_is_short() {
        use super::last_used_short;
        assert_eq!(last_used_short(0, 1000), "never");
        assert_eq!(last_used_short(990, 1000), "now");
        assert_eq!(last_used_short(1000 - 600, 1000), "10 min");
        assert_eq!(last_used_short(1_000_000 - 2 * 86_400, 1_000_000), "2 d");
    }
}
