//! Size on disk and "Free up space…" (#234): how much room the history database, the pictures
//! and the snippets take, and clean-up by kind (pictures or text) and by age or size.
//!
//! Clean-up is a [`Plan`] first: [`Store::cleanup_plan`] says exactly which items a rule would
//! remove, and the dialog shows it; what is applied is that same list (the dialog makes the plan
//! again when "Remove" is pressed and applies nothing if it differs from what was shown). A
//! pinned item, a secret and a hidden or temporary item are never in a plan.

use crate::store::{Clip, ClipData, Store};
use std::path::Path;

/// What a clean-up looks at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Pictures,
    Text,
}

/// Which of that kind a clean-up removes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limit {
    /// Last copied more than this many days ago.
    OlderThanDays(u32),
    /// Taking more than this many bytes (a picture: its file; a text: its length).
    LargerThan(u64),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rule {
    pub kind: Kind,
    pub limit: Limit,
}

/// What a [`Rule`] would remove.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Plan {
    /// The items, in the order of the history.
    pub ids: Vec<u64>,
    /// How much room they take (pictures: the files; text: the characters).
    pub bytes: u64,
    /// When the oldest and the newest were last copied.
    pub oldest: Option<u64>,
    pub newest: Option<u64>,
    /// Pictures held in memory so an Undo can bring them back, over this many bytes: no Undo
    /// (and the dialog says so).
    pub undoable: bool,
}

/// An Undo keeps the removed pictures in memory for a few seconds; past this much (decoded) it
/// isn't offered, and the dialog says the removal can't be undone.
pub const UNDO_PICTURE_BYTES: u64 = 256 * 1024 * 1024;

impl Store {
    /// The size of picture `id`'s file (what it takes on disk), or what it would take decoded
    /// when it has no file (yet).
    fn picture_bytes(&self, c: &Clip) -> u64 {
        let on_disk = self
            .image_path(c.id)
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len());
        on_disk.unwrap_or_else(|| match c.data {
            ClipData::Image { width, height } => (width as u64) * (height as u64) * 4,
            _ => 0,
        })
    }

    /// What `rule` would remove at `now`. Only plain items of the kind: never a pinned item, a
    /// secret, or a hidden (temporary) item.
    pub fn cleanup_plan(&self, rule: Rule, now: u64) -> Plan {
        let mut plan = Plan {
            undoable: true,
            ..Plan::default()
        };
        let mut decoded = 0u64;
        for c in &self.clips {
            if c.pinned || c.sensitive.is_some() {
                continue;
            }
            let (matches_kind, own) = match (&c.data, rule.kind) {
                (ClipData::Text(t), Kind::Text) => (true, t.len() as u64),
                (ClipData::Image { .. }, Kind::Pictures) => (true, 0),
                _ => (false, 0),
            };
            if !matches_kind {
                continue;
            }
            let size = if rule.kind == Kind::Pictures {
                self.picture_bytes(c)
            } else {
                own
            };
            let hit = match rule.limit {
                Limit::OlderThanDays(d) => {
                    d > 0 && now.saturating_sub(c.created) > u64::from(d) * 86_400
                }
                Limit::LargerThan(b) => size > b,
            };
            if !hit {
                continue;
            }
            plan.ids.push(c.id);
            plan.bytes += size;
            plan.oldest = Some(plan.oldest.map_or(c.created, |o| o.min(c.created)));
            plan.newest = Some(plan.newest.map_or(c.created, |o| o.max(c.created)));
            if let ClipData::Image { width, height } = c.data {
                decoded += (width as u64) * (height as u64) * 4;
            }
        }
        plan.undoable = decoded <= UNDO_PICTURE_BYTES;
        plan
    }

    /// Remove the items of a plan for good (no Undo), then have the next save tidy history.db's
    /// files so removed text doesn't stay in them. Returns how many went. Items that are no
    /// longer plain (pinned since, hidden since) are skipped, as are ids that are gone.
    pub fn apply_cleanup(&mut self, ids: &[u64]) -> usize {
        let mut n = 0;
        for id in ids {
            let plain = self
                .clips
                .iter()
                .any(|c| c.id == *id && !c.pinned && c.sensitive.is_none());
            if plain {
                self.remove(*id);
                n += 1;
            }
        }
        if n > 0 {
            // A vacuum, so the file shrinks and nothing removed is left in it or its log.
            self.request_scrub(crate::db::Scrub::Vacuum);
        }
        n
    }
}

/// How much room the data takes, in bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Sizes {
    /// history.db with its log.
    pub database: u64,
    /// Of that, the full-text index.
    pub index: u64,
    /// `images/`.
    pub pictures: u64,
    pub picture_files: usize,
    /// `snippets/` and `snippets.json`.
    pub snippets: u64,
}

/// The size of a file, or of everything in a folder; 0 for what isn't there.
fn tree_bytes(path: &Path) -> (u64, usize) {
    let mut total = (0, 0);
    let mut stack = vec![path.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(meta) = std::fs::metadata(&p) else {
            continue;
        };
        if meta.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        } else {
            total.0 += meta.len();
            total.1 += 1;
        }
    }
    total
}

/// Measure the data folder `dir` (reads sizes only); `index` is the full-text index's share of
/// the database, from the database itself.
pub fn measure(dir: &Path, index: u64) -> Sizes {
    let database: u64 = ["history.db", "history.db-wal", "history.db-shm"]
        .iter()
        .map(|f| tree_bytes(&dir.join(f)).0)
        .sum();
    let (pictures, picture_files) = tree_bytes(&dir.join("images"));
    let snippets = tree_bytes(&dir.join("snippets")).0 + tree_bytes(&dir.join("snippets.json")).0;
    Sizes {
        database,
        index: index.min(database),
        pictures,
        picture_files,
        snippets,
    }
}

// ------------------------------------------------------------------ the screens

use crate::app::ShelfApp;
use crate::i18n::{t, tf, tn};
use crate::settings_ui::{group, note};
use crate::sync::LockExt;
use crate::theme as th;
use crate::widgets::{self as w, Kind as Btn, StatusKind};
use eframe::egui;
use std::sync::{Arc, Mutex};

/// The measuring: what was found, and whether a measuring is running.
#[derive(Default)]
struct Meter {
    sizes: Option<Sizes>,
    running: bool,
}

fn meter_id() -> egui::Id {
    egui::Id::unique("storage-meter")
}

fn dialog_state_id() -> egui::Id {
    egui::Id::unique("storage-cleanup-dialog")
}

/// The choices in "Free up space".
#[derive(Clone, Copy, PartialEq, Debug)]
struct Choice {
    kind: Kind,
    by_age: bool,
    days: u32,
    /// Megabytes for pictures, kilobytes for text.
    size: u32,
}

impl Choice {
    fn new() -> Self {
        Self {
            kind: Kind::Pictures,
            by_age: true,
            days: 90,
            size: 5,
        }
    }

    fn rule(self) -> Rule {
        let unit: u64 = if self.kind == Kind::Pictures {
            1_048_576
        } else {
            1024
        };
        Rule {
            kind: self.kind,
            limit: if self.by_age {
                Limit::OlderThanDays(self.days)
            } else {
                Limit::LargerThan(u64::from(self.size) * unit)
            },
        }
    }
}

impl ShelfApp {
    /// Settings → Backup & data → Storage: what the data takes, and "Free up space…".
    pub(crate) fn storage_section(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let top = ui.cursor().top();
        group(ui, "Storage");
        note(
            ui,
            "How much room ClipCraft's data takes on this computer. “Free up space…” shows what a clean-up would remove before it removes anything.",
        );
        crate::settings_ui::anchor_since(ui, crate::tours::SettingKey::Storage, top);
        let meter: Arc<Mutex<Meter>> = ctx.data_mut(|d| {
            d.get_temp_mut_or_insert_with(meter_id(), Arc::<Mutex<Meter>>::default)
                .clone()
        });
        let (dir, disk) = {
            let s = self.store.lock_or_recover();
            (s.data_dir.clone(), s.disk.clone())
        };
        let no_folder = dir.is_none();
        // Where the data is (it was under Privacy & secrets → Your data until #345).
        if let Some(d) = &dir {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(d.display().to_string())
                        .font(th::font_at(ui.ctx(), th::Step::Mono, th::Weight::Regular))
                        .color(th::pal(ui.ctx()).text_secondary),
                )
                .wrap(),
            );
        }
        let (found, running) = {
            let m = meter.lock_or_recover();
            (m.sizes, m.running)
        };
        if found.is_none()
            && !running
            && let Some(dir) = dir
        {
            meter.lock_or_recover().running = true;
            let (meter, ctx) = (meter.clone(), ctx.clone());
            std::thread::spawn(move || {
                // The index's share comes from the database, which the saver may be using: ask
                // only once it is free.
                let index = disk
                    .lock_or_recover()
                    .db
                    .as_ref()
                    .map_or(0, crate::db::HistoryDb::index_bytes);
                let sizes = measure(&dir, index);
                let mut m = meter.lock_or_recover();
                m.sizes = Some(sizes);
                m.running = false;
                ctx.request_repaint();
            });
        }
        let size = crate::about_ui::human_size;
        match found {
            Some(m) => {
                crate::data_ui::line(
                    ui,
                    &tf(
                        "History database: {} (the search index is {} of it)",
                        &[&size(m.database), &size(m.index)],
                    ),
                    false,
                );
                crate::data_ui::line(
                    ui,
                    &tf(
                        "Pictures: {} in {}",
                        &[
                            &size(m.pictures),
                            &tn(m.picture_files, "{} file", "{} files"),
                        ],
                    ),
                    false,
                );
                crate::data_ui::line(ui, &tf("Snippets: {}", &[&size(m.snippets)]), false);
            }
            None if no_folder => {
                crate::data_ui::line(ui, t("memory only (sample data)"), false);
            }
            None => crate::data_ui::line(ui, t("Measuring…"), false),
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if w::button(ui, Btn::Secondary, "Free up space…").clicked() {
                ctx.data_mut(|d| d.insert_temp(dialog_state_id(), Choice::new()));
            }
            if found.is_some() && w::button(ui, Btn::Secondary, "Measure again").clicked() {
                meter.lock_or_recover().sizes = None;
            }
        });
    }

    /// "Free up space": choose what to remove, see what that is, and confirm.
    pub(crate) fn storage_dialog(&mut self, ctx: &egui::Context) {
        let modal_id = egui::Id::unique("storage-cleanup-modal");
        let Some(mut c) = ctx.data(|d| d.get_temp::<Choice>(dialog_state_id())) else {
            crate::views::forget_focus(ctx, modal_id);
            return;
        };
        let now = crate::store::now_secs();
        // Made again every frame: the history may have changed since the choice.
        let plan = self.store.lock_or_recover().cleanup_plan(c.rule(), now);
        let (mut cancel, mut confirm) = (false, false);
        let resp = th::dialog(ctx, modal_id).show(ctx, |ui| {
            ui.set_width(th::tok::DIALOG_W_FORM + 80.0);
            ui.spacing_mut().item_spacing.y = 10.0;
            th::dialog_title(ui, t("Free up space"));
            crate::settings_ui::dialog_body(
                ui,
                t("Choose what to remove. Nothing is removed until you press Remove."),
            );
            ui.horizontal(|ui| {
                crate::settings_ui::pick_named(
                    ui,
                    Some(t("What to remove")),
                    &mut c.kind,
                    &[(Kind::Pictures, "Pictures"), (Kind::Text, "Text")],
                    140.0,
                );
                crate::settings_ui::pick_named(
                    ui,
                    Some(t("Which ones")),
                    &mut c.by_age,
                    &[(true, "Older than"), (false, "Larger than")],
                    140.0,
                );
                th::field_scope(ui, |ui| {
                    ui.spacing_mut().interact_size.x = 56.0;
                    if c.by_age {
                        ui.add(egui::DragValue::new(&mut c.days).range(1..=3650));
                    } else {
                        ui.add(egui::DragValue::new(&mut c.size).range(1..=100_000));
                    }
                });
                ui.label(if c.by_age {
                    t("days").to_string()
                } else if c.kind == Kind::Pictures {
                    t("MB").to_string()
                } else {
                    t("KB").to_string()
                });
            });
            let what = if c.kind == Kind::Pictures {
                tn(plan.ids.len(), "{} picture", "{} pictures")
            } else {
                tn(plan.ids.len(), "{} text", "{} texts")
            };
            if plan.ids.is_empty() {
                w::status(ui, StatusKind::Info, t("Nothing matches."));
            } else {
                let mut text = tf(
                    "This removes {} ({}).",
                    &[&what, &crate::about_ui::human_size(plan.bytes)],
                );
                if let (Some(a), Some(b)) = (plan.oldest, plan.newest) {
                    text.push(' ');
                    text.push_str(&tf(
                        "Copied between {} and {}.",
                        &[&crate::store::shown_day(a), &crate::store::shown_day(b)],
                    ));
                }
                w::status(ui, StatusKind::Warning, &text);
                crate::settings_ui::dialog_body(
                    ui,
                    if plan.undoable {
                        t("You can undo it for a few seconds.")
                    } else {
                        t("This is too big to undo.")
                    },
                );
            }
            w::status(
                ui,
                StatusKind::Info,
                t("Pinned items, snippets and secrets are never removed."),
            );
            let b = w::dialog_buttons(ui, "Cancel", "Remove", Btn::DangerFill, None);
            let cancel_btn = th::Hint::hint_action(b.cancel, "dialog.cancel");
            crate::views::focus_once(ui, modal_id, &cancel_btn);
            cancel = cancel_btn.clicked();
            confirm = b.confirm.clicked() && !plan.ids.is_empty();
            cancel |= b.confirm.clicked() && plan.ids.is_empty();
        });
        cancel |= resp.should_close();
        if cancel {
            ctx.data_mut(|d| d.remove::<Choice>(dialog_state_id()));
            crate::views::forget_focus(ctx, modal_id);
            return;
        }
        ctx.data_mut(|d| d.insert_temp(dialog_state_id(), c));
        if !confirm {
            return;
        }
        // The list that was shown is the list that goes: made once more, and only applied when
        // it is the same.
        let again = self.store.lock_or_recover().cleanup_plan(c.rule(), now);
        if again.ids != plan.ids {
            return;
        }
        ctx.data_mut(|d| d.remove::<Choice>(dialog_state_id()));
        crate::views::forget_focus(ctx, modal_id);
        if plan.undoable {
            self.delete_clips(ctx, &plan.ids);
            self.store
                .lock_or_recover()
                .request_scrub(crate::db::Scrub::Vacuum);
        } else {
            let n = self.store.lock_or_recover().apply_cleanup(&plan.ids);
            self.toasts
                .info(ctx, tn(n, "{} item removed", "{} items removed"));
        }
        ctx.data_mut(|d| {
            if let Some(m) = d.get_temp::<Arc<Mutex<Meter>>>(meter_id()) {
                m.lock_or_recover().sizes = None;
            }
        });
    }
}

#[cfg(test)]
mod tests;
