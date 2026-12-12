//! Adding to the history and changing an item: text (also temporary), files and pictures, their
//! rich-text copies, code language and names.

use super::{
    Clip, ClipData, ConfidentialAction, Rich, Sensitive, SensitiveAction, Store, hash_files,
    hash_text, now_secs,
};
use std::path::PathBuf;
use std::sync::Arc;

impl Store {
    /// Keep picture `id` in memory; the next save writes it to `images/<id>.png` (and, if that
    /// fails, the one after, reporting the failure).
    pub(crate) fn put_image(&mut self, id: u64, img: Arc<(usize, usize, Vec<u8>)>) {
        self.images.insert(id, img.clone());
        if self.data_dir.is_some() {
            self.image_change += 1;
            self.image_ops
                .insert(id, (self.image_change, crate::save::ImageOp::Write(img)));
            self.dirty = true;
        }
    }

    /// The language a text would be shown in when turned into code: the default from the
    /// settings, or a guess from the text itself.
    pub fn code_lang_for(&self, text: &str) -> Option<crate::code::Lang> {
        self.settings
            .code_default_lang
            .or_else(|| crate::code::detect(text))
    }

    /// Show a text item as code in `lang` (None: back to plain text). With "format when
    /// turning into code" on, the text is tidied too (silently skipped if it can't be).
    pub fn set_clip_lang(&mut self, id: u64, lang: Option<crate::code::Lang>) {
        let auto = self.settings.code_format_on_convert;
        let Some(c) = self.clips.iter_mut().find(|c| c.id == id) else {
            return;
        };
        if !matches!(c.data, ClipData::Text(_)) || c.sensitive.is_some() {
            return;
        }
        let was = c.lang;
        c.lang = lang;
        self.touch();
        if auto && was.is_none() && lang.is_some() {
            let _ = self.format_clip(id);
        }
    }

    /// Run the standard formatter on a text item marked as code. Ok(true): the text changed;
    /// Ok(false): it was already tidy; Err: why it couldn't be formatted (the text is kept).
    pub fn format_clip(&mut self, id: u64) -> Result<bool, crate::code::FormatError> {
        let indent = self.settings.code_indent;
        let Some(c) = self.clips.iter_mut().find(|c| c.id == id) else {
            return Ok(false);
        };
        let (Some(lang), ClipData::Text(text)) = (c.lang, &c.data) else {
            return Ok(false);
        };
        let new = crate::code::format(text, lang, indent)?;
        if new == *text || new.trim().is_empty() {
            return Ok(false);
        }
        c.hash = hash_text(&new);
        c.data = ClipData::Text(new);
        self.touch();
        Ok(true)
    }

    pub fn rename_clip(&mut self, id: u64, name: &str) {
        if let Some(c) = self.clips.iter_mut().find(|c| c.id == id) {
            let n = name.trim();
            c.name = if n.is_empty() {
                None
            } else {
                Some(n.to_string())
            };
        }
        self.touch();
    }

    pub(crate) fn image_path(&self, id: u64) -> Option<PathBuf> {
        self.data_dir
            .as_ref()
            .map(|d| d.join("images").join(format!("{id}.png")))
    }

    pub fn image(&mut self, id: u64) -> Option<Arc<(usize, usize, Vec<u8>)>> {
        if let Some(i) = self.images.get(&id) {
            return Some(i.clone());
        }
        // Not written yet, or deleted and its file not yet removed.
        match self.image_ops.get(&id) {
            Some((_, crate::save::ImageOp::Write(img))) => return Some(img.clone()),
            Some((_, crate::save::ImageOp::Delete)) => return None,
            None => {}
        }
        let path = self.image_path(id)?;
        let img = image::open(path).ok()?.to_rgba8();
        let entry = Arc::new((img.width() as usize, img.height() as usize, img.into_raw()));
        self.images.insert(id, entry.clone());
        Some(entry)
    }

    /// Add copied text. Returns true if the history changed.
    pub fn add_text(&mut self, text: String) -> bool {
        self.add_text_marked(text, false)
    }

    /// Add copied text; `confidential` is set when the app it came from marked it so
    /// (password managers do).
    pub fn add_text_marked(&mut self, text: String, confidential: bool) -> bool {
        self.add_text_rich(text, confidential, None)
    }

    /// `add_text_marked` for a copy that came with formatting (#220). The formatting is kept
    /// only when "Keep formatting" is on and the item is an ordinary one: not marked
    /// confidential, not looking like a password or a card (a temporary item is never written
    /// and never keeps it), and within the size caps (`Rich::new`; anything over falls back to the
    /// text alone). The text decides everything else, as it always did: the hash (so the same
    /// text copied plain and copied formatted is one item), the detection and the search.
    pub fn add_text_rich(&mut self, text: String, confidential: bool, rich: Option<Rich>) -> bool {
        self.add_text_among(text, confidential, rich, &|_| true)
    }

    /// [`Store::add_text_rich`], where a copy of a text already in the history lands only on an
    /// item `lands_on` allows (an AI tool's copy lands only on an item the tool made, #360); with
    /// none allowed, it is a new item.
    pub(crate) fn add_text_among(
        &mut self,
        text: String,
        confidential: bool,
        rich: Option<Rich>,
        lands_on: &dyn Fn(&Clip) -> bool,
    ) -> bool {
        if text.trim().is_empty() || !self.settings.save_text {
            return false;
        }
        if confidential && self.settings.confidential == ConfidentialAction::Ignore {
            return false;
        }
        if self.ignored_by_pattern(&text) {
            return false;
        }
        // A copy of a saved secret shows up by its name with a padlock, never as plain text.
        if let Some(sid) = self.recognize_secret(&text) {
            self.add_secret_ref(sid);
            return true;
        }
        let hash = hash_text(&text);
        let sensitive = self.sensitive_for(&text);
        if sensitive.is_some() && self.settings.sensitive_action == SensitiveAction::Ignore {
            return false;
        }
        let sensitive =
            if confidential && self.settings.confidential == ConfidentialAction::Temporary {
                Some(sensitive.unwrap_or(Sensitive::Manual))
            } else {
                sensitive
            };
        // The formatting of an ordinary item only (see above); the size caps are checked again
        // here, whoever built it.
        let rich = rich
            .filter(|_| self.settings.keep_formatting && sensitive.is_none() && !confidential)
            .and_then(Rich::checked);
        let now = now_secs();
        if let Some(pos) = self
            .clips
            .iter()
            .position(|c| c.hash == hash && lands_on(c))
        {
            if !self.settings.save_duplicates {
                // Already in the history; leave it where it is. A copy with formatting gives an
                // item that has none its formatting, and changes nothing else.
                let c = &mut self.clips[pos];
                if rich.is_some() && c.rich.is_none() && c.sensitive.is_none() && c.text().is_some()
                {
                    c.rich = rich;
                    self.touch();
                    self.enforce_rich_budget();
                }
                return false;
            }
            if self.settings.replace_duplicate {
                // Same content copied again: move it to the top.
                let mut c = self.clips.remove(pos);
                c.created = now;
                c.copies = c.copies.max(1) + 1;
                if self.copy_source.is_some() {
                    c.source = self.copy_source.clone();
                }
                // The latest copy's formatting wins (a plain copy of the same words leaves the
                // item without any), unless keeping it is off or the item is hidden.
                if self.settings.keep_formatting && c.sensitive.is_none() && c.text().is_some() {
                    c.rich = rich;
                }
                self.clips.insert(0, c);
                self.touch();
                self.enforce_rich_budget();
                return true;
            }
        }
        self.insert_text_clip(text, hash, sensitive, confidential, rich, now);
        true
    }

    /// The new item of [`Store::add_text_rich`]: put first, temporary if it is sensitive and the
    /// settings say so. Its id.
    pub(super) fn insert_text_clip(
        &mut self,
        text: String,
        hash: u64,
        sensitive: Option<Sensitive>,
        confidential: bool,
        rich: Option<Rich>,
        now: u64,
    ) -> u64 {
        let ttl = self.settings.sensitive_ttl_secs as u64;
        let expires_at = match (sensitive, self.settings.sensitive_action) {
            _ if confidential && self.settings.confidential == ConfidentialAction::Temporary => {
                Some(now + ttl)
            }
            (Some(_), SensitiveAction::Expire) => Some(now + ttl),
            _ => None,
        };
        let id = self.new_id();
        // Only ordinary text is looked at; temporary items stay as they are.
        let lang = if self.settings.code_auto_detect && sensitive.is_none() {
            crate::code::detect(&text)
        } else {
            None
        };
        self.clips.insert(
            0,
            Clip {
                id,
                data: ClipData::Text(text),
                hash,
                created: now,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive,
                expires_at,
                name: None,
                first_copied: now,
                copies: 1,
                source: self.copy_source.clone(),
                lang,
                pin_order: 0,
                rich,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        // Said to the person (#364) unless the system marked the copy confidential: a password
        // manager's copy is on purpose.
        if let (Some(kind), Some(at), false) = (sensitive, expires_at, confidential) {
            self.note_temporary(id, kind, at);
        }
        self.trim();
        self.enforce_rich_budget();
        self.touch();
        id
    }

    /// Note that item `id` became temporary by itself (#364), for the window to say. Capped, so
    /// a script copying secrets all day cannot grow it.
    fn note_temporary(&mut self, id: u64, kind: Sensitive, expires_at: u64) {
        if self.temp_events.len() < crate::temp_notice::MAX_PENDING {
            // A copy a rule of Settings made temporary is said by the rule's name (#368).
            let rule = match kind {
                Sensitive::Rule(i) => self.rules().shown_name(i),
                _ => None,
            };
            self.temp_events.push(crate::temp_notice::TempEvent {
                id,
                kind,
                expires_at,
                rule,
            });
        }
    }

    /// Keep `text` as a temporary item (hidden, gone after the temporary time) whatever
    /// "Confidential copies" says: the copy of a secret from a script (`clipcraft-cli copy
    /// --temporary`, #233). Left out, like any other copy, while saving is paused, when "Text"
    /// is off, or when "Don't save text like this" matches. A text that is already a temporary
    /// item gets its time and its place at the top again; one that is already an ordinary item
    /// is left as it is (it is not made hidden behind the person's back). True when the text is
    /// now a temporary item.
    pub fn add_temporary_text(&mut self, text: String) -> bool {
        self.add_temporary_among(text, &|_| true)
    }

    /// [`Store::add_temporary_text`], landing only on an item `lands_on` allows (see
    /// [`Store::add_text_among`]).
    pub(crate) fn add_temporary_among(
        &mut self,
        text: String,
        lands_on: &dyn Fn(&Clip) -> bool,
    ) -> bool {
        if self.paused
            || text.trim().is_empty()
            || !self.settings.save_text
            || self.ignored_by_pattern(&text)
        {
            return false;
        }
        // A saved secret shows up by its name with a padlock, as it does when it is copied.
        if let Some(sid) = self.recognize_secret(&text) {
            self.add_secret_ref(sid);
            return true;
        }
        let hash = hash_text(&text);
        let now = now_secs();
        let expires_at = Some(now + self.settings.sensitive_ttl_secs as u64);
        if let Some(pos) = self
            .clips
            .iter()
            .position(|c| c.hash == hash && lands_on(c))
        {
            if self.clips[pos].sensitive.is_none() || self.clips[pos].expires_at.is_none() {
                return false;
            }
            let mut c = self.clips.remove(pos);
            c.created = now;
            c.expires_at = expires_at;
            self.clips.insert(0, c);
            self.touch();
            return true;
        }
        let id = self.new_id();
        self.clips.insert(
            0,
            Clip {
                id,
                data: ClipData::Text(text),
                hash,
                created: now,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive: Some(Sensitive::Manual),
                expires_at,
                name: None,
                first_copied: now,
                copies: 1,
                source: None,
                lang: None,
                pin_order: 0,
                rich: None,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        self.trim();
        self.touch();
        true
    }

    /// Add files copied in a file manager (#221), as their paths: nothing is read from the
    /// files, and nothing is checked about them. Left out when "Files" is off in Settings, when
    /// the copy is not a clean list of paths (`files::clean`: too many, or one that isn't a
    /// path), or when "Don't save text like this" matches one of the paths. A list already in
    /// the history follows the same rules as a text copied twice. Returns true if the history
    /// changed.
    pub fn add_files(&mut self, paths: Vec<String>) -> bool {
        if !self.settings.save_files {
            return false;
        }
        let Some(paths) = clipcraft_model::files::clean(paths) else {
            return false;
        };
        if paths.iter().any(|p| self.ignored_by_pattern(p)) {
            return false;
        }
        let hash = hash_files(&paths);
        let now = now_secs();
        if let Some(pos) = self.clips.iter().position(|c| c.hash == hash) {
            if !self.settings.save_duplicates {
                return false; // already in the history; leave it where it is
            }
            if self.settings.replace_duplicate {
                let mut c = self.clips.remove(pos);
                c.created = now;
                c.copies = c.copies.max(1) + 1;
                if self.copy_source.is_some() {
                    c.source = self.copy_source.clone();
                }
                self.clips.insert(0, c);
                self.touch();
                return true;
            }
        }
        let id = self.new_id();
        self.clips.insert(
            0,
            Clip {
                id,
                data: ClipData::Files { paths },
                hash,
                created: now,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive: None,
                expires_at: None,
                name: None,
                first_copied: now,
                copies: 1,
                source: self.copy_source.clone(),
                lang: None,
                pin_order: 0,
                rich: None,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        self.trim();
        self.touch();
        true
    }

    /// Keep the formatting of the whole history within [`Rich`]'s total (`MAX_TOTAL_BYTES`): while
    /// over it, the oldest item that has any loses it (its text stays). Pinned items are the
    /// last to lose theirs.
    fn enforce_rich_budget(&mut self) {
        self.enforce_rich_limit(clipcraft_model::rich::MAX_TOTAL_BYTES);
    }

    pub(super) fn enforce_rich_limit(&mut self, limit: usize) {
        let mut total: usize = self
            .clips
            .iter()
            .filter_map(|c| c.rich.as_ref())
            .map(Rich::bytes)
            .sum();
        if total <= limit {
            return;
        }
        for pinned in [false, true] {
            for c in self.clips.iter_mut().rev().filter(|c| c.pinned == pinned) {
                if total <= limit {
                    return;
                }
                if let Some(r) = c.rich.take() {
                    total -= r.bytes();
                }
            }
        }
    }

    /// Forget an item's formatting, keeping its text ("Remove formatting"). False when it had
    /// none.
    pub fn strip_rich(&mut self, id: u64) -> bool {
        let Some(c) = self.clips.iter_mut().find(|c| c.id == id) else {
            return false;
        };
        if c.rich.take().is_none() {
            return false;
        }
        // The old row stays in the log until it is folded in: the formatting mustn't.
        self.request_scrub(crate::db::Scrub::Checkpoint);
        self.touch();
        true
    }

    pub fn add_image(&mut self, width: usize, height: usize, rgba: Vec<u8>, hash: u64) -> bool {
        if !self.settings.save_images {
            return false;
        }
        let now = now_secs();
        if let Some(pos) = self.clips.iter().position(|c| c.hash == hash) {
            let mut c = self.clips.remove(pos);
            c.created = now;
            c.copies = c.copies.max(1) + 1;
            self.clips.insert(0, c);
            self.touch();
            return true;
        }
        let id = self.new_id();
        self.put_image(id, Arc::new((width, height, rgba)));
        self.clips.insert(
            0,
            Clip {
                id,
                data: ClipData::Image { width, height },
                hash,
                created: now,
                last_used: 0,
                uses: 0,
                pinned: false,
                sensitive: None,
                expires_at: None,
                name: None,
                first_copied: now,
                copies: 1,
                source: self.copy_source.clone(),
                lang: None,
                pin_order: 0,
                rich: None,
                ocr_text: None,
                ocr_failed: None,
                snippet: None,
            },
        );
        self.trim();
        self.touch();
        true
    }
}
