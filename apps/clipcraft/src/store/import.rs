//! Adding what an import brings to the history: the room left, where pins go, and what is done with
//! each text (`Store::import_text`).

use super::{ImportText, SensitiveAction, Store, hash_files, hash_text, now_secs};

/// What an import may still add to the history (see [`Store::import_room`]).
pub struct ImportRoom {
    seen: std::collections::HashSet<u64>,
    room: usize,
    /// The highest place a pin has now: imported pins that come with a place go after it.
    pin_base: u32,
}

/// What an import does with one text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportVerdict {
    /// Added; `hidden`: it looks like a password or key, so it is kept temporary and hidden.
    Add { hidden: bool },
    /// The same text is already in the history (or came twice in the file).
    Already,
    /// Looks like a password or key, and Settings says never to keep those.
    LooksSecret,
    /// "Don't save text like this" matches it.
    Ignored,
    /// It is the value of a saved secret.
    SavedSecret,
    /// The history is full (nothing is removed to make room).
    Full,
    /// Saving text is off in Settings.
    SavingOff,
    /// Blank.
    Empty,
    /// Older than "Keep for N days": it would be removed again at once.
    TooOld,
}

impl Store {
    /// How much of the history an import may use: the places left under "Keep up to N items"
    /// (pinned items don't count), and the items it has already brought in or seen. Made by
    /// [`Self::import_room`], handed to every [`Self::import_text`] of one import.
    pub fn import_room(&self) -> ImportRoom {
        let unpinned = self.clips.iter().filter(|c| !c.pinned).count();
        ImportRoom {
            seen: self.clips.iter().map(|c| c.hash).collect(),
            room: self.settings.max_history.max(1).saturating_sub(unpinned),
            pin_base: self.clips.iter().map(|c| c.pin_order).max().unwrap_or(0),
        }
    }

    /// Give every pin the place it is shown in (what a drag does), without changing what is
    /// shown. An import whose pins come with places calls it first, so they go after the pins
    /// you have instead of in among them.
    pub fn place_pins(&mut self) {
        let order = self.pin_ids();
        for (i, id) in order.into_iter().enumerate() {
            if let Some(c) = self.clips.iter_mut().find(|c| c.id == id) {
                c.pin_order = i as u32 + 1;
            }
        }
        self.touch();
    }

    /// One text from another app or a backup (#217), through the rules copied text goes through:
    /// "Don't save text like this", a saved secret's value, text that looks like a password or
    /// key (kept temporary and hidden, or left out, as Settings says), and "Copying the same
    /// thing". An item already in the history is never added a second time or moved (so reading
    /// the same file twice adds nothing), and nothing is ever dropped to make room: when the
    /// history is full the item is left out (`Full`). `add` false only judges (the preview).
    pub fn import_text(
        &mut self,
        item: &ImportText,
        room: &mut ImportRoom,
        add: bool,
    ) -> ImportVerdict {
        let text = item.text.as_str();
        // Copied files take the rules that fit them: "Files" in Settings, and the ignore
        // patterns on each path. Their paths are checked as `add_files` will keep them.
        let files = match &item.files {
            Some(paths) => match clipcraft_model::files::clean(paths.clone()) {
                Some(clean) => Some(clean),
                None => return ImportVerdict::Empty,
            },
            None => None,
        };
        if let Some(paths) = &files {
            if !self.settings.save_files {
                return ImportVerdict::SavingOff;
            }
            if paths.iter().any(|p| self.ignored_by_pattern(p)) {
                return ImportVerdict::Ignored;
            }
        } else {
            if text.trim().is_empty() {
                return ImportVerdict::Empty;
            }
            if !self.settings.save_text {
                return ImportVerdict::SavingOff;
            }
            if self.ignored_by_pattern(text) {
                return ImportVerdict::Ignored;
            }
            // Not saved as plain text: it would show a secret's value in the history.
            if self.find_secret(text).is_some() {
                return ImportVerdict::SavedSecret;
            }
        }
        let sensitive = match files {
            Some(_) => None,
            None => self.sensitive_for(text),
        };
        if sensitive.is_some() && self.settings.sensitive_action == SensitiveAction::Ignore {
            return ImportVerdict::LooksSecret;
        }
        let hash = match &files {
            Some(paths) => hash_files(paths),
            None => hash_text(text),
        };
        if room.seen.contains(&hash) {
            return ImportVerdict::Already;
        }
        let pinned = item.pinned && sensitive.is_none();
        let days = self.settings.max_age_days as u64;
        let when = item.copied.unwrap_or_else(now_secs);
        if !pinned && days > 0 && now_secs().saturating_sub(when) > days * 86_400 {
            return ImportVerdict::TooOld;
        }
        if !pinned && room.room == 0 {
            return ImportVerdict::Full;
        }
        room.seen.insert(hash);
        if !pinned {
            room.room -= 1;
        }
        let hidden = sensitive.is_some();
        if add {
            let now = now_secs();
            let created = item.copied.unwrap_or(now).min(now);
            // `add_text_marked` applies the temporary rules. Its trim is switched off: the room
            // was checked above, and a pin (added unpinned, pinned just below) would otherwise
            // push an older item out.
            let limit = std::mem::replace(&mut self.settings.max_history, usize::MAX);
            let added = match files {
                Some(paths) => self.add_files(paths),
                None => self.add_text_rich(item.text.clone(), false, item.rich.clone()),
            };
            self.settings.max_history = limit;
            if added && !self.clips.is_empty() {
                let mut c = self.clips.remove(0);
                c.created = created;
                c.first_copied = item.first_copied.unwrap_or(created).min(created);
                c.copies = item.copies.max(1);
                c.source = None;
                if pinned {
                    c.set_pinned(true);
                    if item.pin_order > 0 {
                        c.pin_order = room.pin_base.saturating_add(item.pin_order.min(1_000_000));
                    }
                    c.name = item
                        .title
                        .as_deref()
                        .map(|t| t.trim().chars().take(200).collect::<String>())
                        .filter(|t| !t.is_empty());
                }
                let at = self
                    .clips
                    .iter()
                    .position(|x| x.created < created)
                    .unwrap_or(self.clips.len());
                self.clips.insert(at, c);
                self.touch();
            }
        }
        ImportVerdict::Add { hidden }
    }
}
