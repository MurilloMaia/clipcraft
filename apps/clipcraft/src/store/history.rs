//! What the history keeps and in what order: trimming to the limits, removing and clearing, expiry,
//! the order shown, and the history export.

use super::{Clip, SortBy, Store, local_time, now_secs};

/// Whether "Remove items older than `days` days" removes this item (0 days: never).
pub(super) fn too_old(c: &Clip, days: u32, now: u64) -> bool {
    days > 0 && !c.pinned && now.saturating_sub(c.created) > days as u64 * 86_400
}

impl Store {
    /// "Export history…": saved text items as `[copied, text, pinned]`, with `copied` as
    /// `local_time` writes it.
    pub fn history_export(&self) -> serde_json::Result<Vec<u8>> {
        // `[copied, text, pinned]`, as it always was; a pin with a title has it as a fourth
        // element (#228). The pinned items come in the order they are shown.
        let mut texts: Vec<serde_json::Value> = Vec::new();
        for c in self.clips_pins_in_order() {
            if c.sensitive.is_some() {
                continue;
            }
            let Some(t) = c.text() else { continue };
            let mut row = vec![
                serde_json::Value::String(local_time(c.created)),
                serde_json::Value::String(t.to_string()),
                serde_json::Value::Bool(c.pinned),
            ];
            if let Some(title) = c.pin_title() {
                row.push(serde_json::Value::String(title.to_string()));
            }
            texts.push(serde_json::Value::Array(row));
        }
        serde_json::to_vec_pretty(&texts)
    }

    /// How many items `trim` would remove if the history limit were `max`
    /// (pinned items don't count). Settings asks before lowering the limit below this.
    pub fn trim_count(&self, max: usize) -> usize {
        let unpinned = self.clips.iter().filter(|c| !c.pinned).count();
        unpinned.saturating_sub(max.max(1))
    }

    /// How many items `expire` would remove for being older than `days` (0: none).
    pub fn age_count(&self, days: u32, now: u64) -> usize {
        self.clips.iter().filter(|c| too_old(c, days, now)).count()
    }

    /// Keep the history within its size limit (pinned items don't count).
    pub fn trim(&mut self) {
        let max = self.settings.max_history.max(1);
        let mut unpinned = 0;
        let mut removed = Vec::new();
        self.clips.retain(|c| {
            if c.pinned {
                return true;
            }
            unpinned += 1;
            if unpinned > max {
                removed.push(c.id);
                false
            } else {
                true
            }
        });
        for id in removed {
            self.forget_image(id);
        }
    }

    /// Drop picture `id` from memory; the next save deletes its file.
    pub(super) fn forget_image(&mut self, id: u64) {
        self.images.remove(&id);
        if self.data_dir.is_some() {
            self.image_change += 1;
            self.image_ops
                .insert(id, (self.image_change, crate::save::ImageOp::Delete));
            self.dirty = true;
        }
    }

    pub fn remove(&mut self, id: u64) {
        if let Some(pos) = self.clips.iter().position(|c| c.id == id) {
            let c = self.clips.remove(pos);
            if c.is_image() {
                self.forget_image(id);
            }
            self.touch();
        }
    }

    pub fn clear(&mut self, keep_pinned: bool) {
        self.clears += 1;
        // What was cleared mustn't stay readable in history.db's free pages or its log.
        self.request_scrub(crate::db::Scrub::Vacuum);
        let ids: Vec<u64> = self
            .clips
            .iter()
            .filter(|c| !(keep_pinned && c.pinned))
            .map(|c| c.id)
            .collect();
        for id in ids {
            self.remove(id);
        }
    }

    /// What must not stay on the clipboard once ClipCraft quits, as text hashes: the secrets
    /// copied and waiting to be wiped, items that just expired, and (when "Also wipe them from
    /// the clipboard" is on) temporary items, which would have expired meanwhile. The pending
    /// lists are emptied.
    pub fn quit_wipes(&mut self) -> Vec<u64> {
        let mut hashes: Vec<u64> = std::mem::take(&mut self.expired_hashes);
        hashes.extend(self.clipboard_wipes.drain(..).map(|(h, _)| h));
        if self.settings.clear_clipboard_on_expire {
            hashes.extend(
                self.clips
                    .iter()
                    .filter(|c| c.sensitive.is_some() && c.expires_at.is_some())
                    .map(|c| c.hash),
            );
        }
        hashes
    }

    /// Remove sensitive items whose time is up, and old items if an age limit is set.
    pub fn expire(&mut self, now: u64) -> bool {
        let days = self.settings.max_age_days;
        let mut gone = Vec::new();
        for c in &self.clips {
            let timed_out = c.expires_at.is_some_and(|t| now >= t) && !c.pinned;
            if timed_out || too_old(c, days, now) {
                gone.push((c.id, c.hash, timed_out));
            }
        }
        if gone.is_empty() {
            return false;
        }
        for (id, hash, timed_out) in gone {
            if timed_out && self.settings.clear_clipboard_on_expire {
                self.expired_hashes.push(hash);
            }
            self.remove(id);
        }
        true
    }

    /// The history in the order chosen in Settings ("Sort history by").
    pub fn ordered(&self) -> Vec<&Clip> {
        let mut v: Vec<&Clip> = self.clips.iter().collect();
        match self.settings.sort_by {
            SortBy::LastUsed => {}
            SortBy::Copied => v.sort_by_key(|c| std::cmp::Reverse(c.created)),
            SortBy::MostUsed => v.sort_by_key(|c| std::cmp::Reverse(c.uses)),
        }
        Self::pins_in_order(v)
    }

    /// The items as stored, with the pinned ones in the order the person gave them (what the
    /// export and the backup write).
    pub fn clips_pins_in_order(&self) -> Vec<&Clip> {
        Self::pins_in_order(self.clips.iter().collect())
    }

    /// The pinned items keep the order the person gave them (#228): they are taken out of their
    /// places in the list, put in order (the ones with a place first, the others after them in
    /// the order they had), and put back in the same places.
    fn pins_in_order(mut v: Vec<&Clip>) -> Vec<&Clip> {
        if v.iter().any(|c| c.pinned && c.pin_order > 0) {
            let slots: Vec<usize> = (0..v.len()).filter(|i| v[*i].pinned).collect();
            let mut pins: Vec<&Clip> = slots.iter().map(|i| v[*i]).collect();
            pins.sort_by_key(|c| (c.pin_order == 0, c.pin_order));
            for (slot, c) in slots.into_iter().zip(pins) {
                v[slot] = c;
            }
        }
        v
    }

    /// "Clear history periodically": returns true when it cleared now.
    pub fn auto_clear_due(&mut self, now: u64) -> bool {
        let Some(every) = self.settings.clear_every.secs() else {
            return false;
        };
        if self.settings.last_auto_clear == 0 {
            self.settings.last_auto_clear = now;
            self.touch();
            return false;
        }
        if now.saturating_sub(self.settings.last_auto_clear) >= every {
            self.settings.last_auto_clear = now;
            self.clear(true);
            return true;
        }
        false
    }

    pub fn mark_used(&mut self, id: u64) {
        let reorder = self.settings.sort_by == SortBy::LastUsed;
        if let Some(pos) = self.clips.iter().position(|c| c.id == id) {
            let now = now_secs();
            self.clips[pos].uses += 1;
            self.clips[pos].last_used = now;
            self.last_seen = self.clips[pos].hash;
            if reorder && pos > 0 && !self.clips[pos].pinned {
                let c = self.clips.remove(pos);
                self.clips.insert(0, c);
            }
            self.touch();
        }
    }
}
