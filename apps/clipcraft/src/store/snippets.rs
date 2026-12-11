//! Snippets and their folders in the store: finding and changing them, saving one from a copy, and
//! the history items that link to a snippet.

use super::{Clip, ClipData, Folder, Snippet, SnippetRef, Store, hash_image, hash_text, now_secs};
use std::sync::Arc;

impl Store {
    /// The folder that holds the snippets that are in no folder, made if it isn't there yet.
    pub fn ensure_loose(&mut self) -> u64 {
        if let Some(f) = crate::folder_tree::loose(&self.folders) {
            return f.id;
        }
        let id = self.new_id();
        crate::folder_tree::ensure_loose(&mut self.folders, || id)
    }

    /// Where a new snippet goes when no folder was asked for: the first folder, else "No folder".
    pub fn default_folder_id(&self) -> Option<u64> {
        self.folders
            .iter()
            .find(|f| !f.loose)
            .or_else(|| self.folders.first())
            .map(|f| f.id)
    }

    /// How a folder is shown where there is room for a path: "Folder › Sub-folder", the name of
    /// a top-level folder, nothing for "No folder".
    pub fn folder_path(&self, id: u64) -> String {
        crate::folder_tree::path_label(&self.folders, id)
    }

    /// A snippet by id, with the folder it is in.
    pub fn snippet(&self, id: u64) -> Option<(&Folder, &Snippet)> {
        self.folders
            .iter()
            .find_map(|f| f.snippets.iter().find(|s| s.id == id).map(|s| (f, s)))
    }

    pub fn snippet_mut(&mut self, id: u64) -> Option<&mut Snippet> {
        self.folders
            .iter_mut()
            .find_map(|f| f.snippets.iter_mut().find(|s| s.id == id))
    }

    /// Show a text snippet as code in `lang` (None: plain text again).
    pub fn set_snippet_lang(&mut self, id: u64, lang: Option<crate::code::Lang>) {
        let auto = self.settings.code_format_on_convert;
        let Some(sn) = self.snippet_mut(id) else {
            return;
        };
        if sn.image.is_some() {
            return;
        }
        let was = sn.lang;
        sn.lang = lang;
        self.touch();
        if auto && was.is_none() && lang.is_some() {
            let _ = self.format_snippet(id);
        }
    }

    /// Run the standard formatter on a code snippet (see `format_clip`).
    pub fn format_snippet(&mut self, id: u64) -> Result<bool, crate::code::FormatError> {
        let indent = self.settings.code_indent;
        let Some(sn) = self.snippet_mut(id) else {
            return Ok(false);
        };
        let Some(lang) = sn.lang else {
            return Ok(false);
        };
        let new = crate::code::format(&sn.content, lang, indent)?;
        if new == sn.content || new.trim().is_empty() {
            return Ok(false);
        }
        sn.content = new;
        // The person formatted it: a snippet an AI tool made says it was changed since.
        sn.mark_edited();
        self.touch();
        Ok(true)
    }

    /// Make sure there is at least one folder, and return the index of `folder` (or the first).
    fn folder_index(&mut self, folder: Option<u64>) -> usize {
        if self.folders.is_empty() {
            let id = self.new_id();
            self.folders.push(Folder {
                id,
                name: crate::i18n::t("Saved").into(),
                enabled: true,
                ..Default::default()
            });
        }
        let default = self.default_folder_id();
        folder
            .or(default)
            .and_then(|f| self.folders.iter().position(|x| x.id == f))
            .unwrap_or(0)
    }

    /// Add a new text snippet to a folder. Returns its id.
    pub fn add_text_snippet(&mut self, folder: Option<u64>, title: &str, content: &str) -> u64 {
        let id = self.new_id();
        let idx = self.folder_index(folder);
        self.folders[idx].snippets.push(Snippet {
            id,
            title: title.to_string(),
            content: content.to_string(),
            created: now_secs(),
            ..Default::default()
        });
        self.touch();
        id
    }

    /// Copy a history item (text or picture) into a snippet folder. Temporary items and
    /// secrets can't become snippets. Returns the new snippet's id.
    pub fn add_snippet_from_clip(&mut self, clip_id: u64, folder: Option<u64>) -> Option<u64> {
        let clip = self.clips.iter().find(|c| c.id == clip_id)?.clone();
        if clip.sensitive.is_some() {
            return None;
        }
        match &clip.data {
            ClipData::Text(t) => {
                let title: String = t
                    .trim()
                    .lines()
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(40)
                    .collect();
                let id = self.add_text_snippet(folder, &title, t);
                if let Some(sn) = self.snippet_mut(id) {
                    sn.lang = clip.lang;
                }
                Some(id)
            }
            ClipData::Image { width, height } => {
                let img = self.image(clip_id)?;
                let id = self.new_id();
                self.put_image(id, img);
                let idx = self.folder_index(folder);
                self.folders[idx].snippets.push(Snippet {
                    id,
                    title: clip.display_name().unwrap_or_default(),
                    image: Some((*width, *height)),
                    created: now_secs(),
                    ..Default::default()
                });
                self.touch();
                Some(id)
            }
            // Files are where they are, not content to keep: a snippet of them would be a list
            // of paths that go stale.
            ClipData::Secret { .. } | ClipData::Files { .. } => None,
        }
    }

    /// Delete a snippet (and its picture file, if it had one).
    pub fn remove_snippet(&mut self, id: u64) {
        // Where it is now decides whether its history items stay kept from AI tools (#373),
        // also if that changed without a `touch` since.
        self.note_kept_links();
        self.keep_links_of_a_withheld_snippet(id);
        let mut had_image = false;
        for f in &mut self.folders {
            if let Some(pos) = f.snippets.iter().position(|s| s.id == id) {
                had_image = f.snippets[pos].image.is_some();
                f.snippets.remove(pos);
            }
        }
        if had_image {
            self.forget_image(id);
        }
        self.touch();
    }

    /// Keep a pasted snippet in the history (#373): one text item with the filled-in `text` and
    /// the link to snippet `id`. Only when "Keep pasted snippets in the history" is on, and held
    /// to what a copy of that text would be held to: nothing while saving is paused or "Text" is
    /// off, nothing for a text "Don't save" matches or a saved secret's value; a text that is
    /// sensitive is the hidden or temporary item a copy would make, with no link (it is never
    /// written). The same snippet pasted again with the same text moves its item to the top (or
    /// leaves it, or adds another) as the settings for copying the same thing say. The item is
    /// not from any app. True when the history changed.
    pub fn record_snippet_paste(&mut self, id: u64, text: String) -> bool {
        if !self.settings.keep_pasted_snippets
            || self.paused
            || text.trim().is_empty()
            || !self.settings.save_text
            || self.ignored_by_pattern(&text)
            || self.recognize_secret(&text).is_some()
        {
            return false;
        }
        let Some(kept) = self.snippet_kept(id) else {
            return false;
        };
        if self.sensitive_for(&text).is_some() {
            let before = self.copy_source.take();
            let changed = self.add_text(text);
            self.copy_source = before;
            if changed && let Some(c) = self.clips.first_mut() {
                c.source = None;
            }
            return changed;
        }
        let hash = hash_text(&text);
        let now = now_secs();
        let Some(link) = SnippetRef::new(id, kept) else {
            return false;
        };
        if let Some(pos) = self
            .clips
            .iter()
            .position(|c| c.hash == hash && c.snippet.is_some_and(|r| r.id() == id))
        {
            if !self.settings.save_duplicates {
                return false;
            }
            if self.settings.replace_duplicate {
                let mut c = self.clips.remove(pos);
                c.created = now;
                c.copies = c.copies.max(1) + 1;
                c.snippet = Some(link);
                self.clips.insert(0, c);
                self.touch();
                return true;
            }
        }
        let new = self.insert_text_clip(text, hash, None, false, None, now);
        if let Some(c) = self.clips.iter_mut().find(|c| c.id == new) {
            c.source = None;
            c.snippet = Some(link);
        }
        true
    }

    /// May the paste of a snippet with this `content` be kept in the history (#373), given the
    /// text its `{clipboard}` took in? A snippet without `{clipboard}`: always. With it, only
    /// when that text is nothing, or is itself an ordinary item of the history (not hidden, not
    /// temporary). Anything else is a text ClipCraft did not keep in plain sight: a copy an
    /// app marked confidential, one from an excluded app, one a "Don't save" rule stopped, a
    /// sensitive one, a saved secret's value, or one made while saving was paused or "Text"
    /// was off. Wrapped in the snippet's text it would be saved for good as an ordinary item,
    /// where neither the detector (which judges a text that is nothing else) nor the
    /// exclusions see it. A copy the watcher has not looked at yet is not kept either: not
    /// keeping is the safe side.
    pub(crate) fn paste_may_be_kept(&self, content: &str, clipboard: Option<&str>) -> bool {
        if !clipcraft_snippets::placeholders::uses_clipboard(content) {
            return true;
        }
        let Some(text) = clipboard.filter(|t| !t.trim().is_empty()) else {
            return true;
        };
        let hash = hash_text(text);
        self.clips.iter().any(|c| {
            c.hash == hash
                && c.sensitive.is_none()
                && c.expires_at.is_none()
                && c.text() == Some(text)
        })
    }

    /// Keep a pasted picture snippet in the history, as a copy of the picture would be kept
    /// (#373): only when pictures are saved, and a picture already there (the same pixels) is
    /// moved to the top and linked to the snippet. True when the history changed.
    pub fn record_snippet_image(&mut self, id: u64, img: &Arc<(usize, usize, Vec<u8>)>) -> bool {
        if !self.settings.keep_pasted_snippets || self.paused || !self.settings.save_images {
            return false;
        }
        let Some(kept) = self.snippet_kept(id) else {
            return false;
        };
        let hash = hash_image(img.0, img.1, &img.2);
        let added = self.add_image(img.0, img.1, img.2.clone(), hash);
        if added && let Some(c) = self.clips.iter_mut().find(|c| c.hash == hash) {
            c.snippet = SnippetRef::new(id, kept);
        }
        added
    }

    /// Is snippet `id` in a folder kept from AI tools? `None`: there is no such snippet.
    fn snippet_kept(&self, id: u64) -> Option<bool> {
        let (f, _) = self.snippet(id)?;
        Some(clipcraft_snippets::folder_tree::kept_from_ai(
            &self.folders,
            f.id,
        ))
    }

    /// The snippet a history item points to, if it still exists (#373). A text item whose
    /// snippet is gone is plain text.
    pub(crate) fn linked_snippet(&self, c: &Clip) -> Option<&Snippet> {
        self.snippet(c.snippet?.id()).map(|(_, sn)| sn)
    }

    /// The titles of the snippets history items point to, by snippet id, for the lists.
    pub(crate) fn linked_snippet_titles(&self) -> Vec<(u64, String)> {
        self.clips
            .iter()
            .filter_map(|c| {
                let (_, sn) = self.snippet(c.snippet?.id())?;
                Some((sn.id, sn.title.clone()))
            })
            .collect()
    }

    /// Must an AI tool not be given the text of this item because of the snippet it was pasted
    /// from: the snippet is in a folder kept from AI tools now, or was when it was deleted?
    pub(crate) fn link_kept_from_ai(&self, c: &Clip) -> bool {
        match c.snippet {
            None => false,
            Some(r) => self.snippet_kept(r.id()).unwrap_or(r.kept()),
        }
    }

    /// Snippet `id` is about to be deleted: if a rule keeps it back from AI tools now (hidden
    /// by its title or description, or its text withheld), its history items keep the `kept`
    /// mark, as those of a snippet in a kept folder do. While the snippet exists the rules are
    /// asked at read time (`ai_bridge::withheld::Gate::new`); afterwards only the mark is left.
    /// Undo puts the snippet back, and the next `touch` sets the mark by its folder again.
    fn keep_links_of_a_withheld_snippet(&mut self, id: u64) {
        let links = |c: &Clip| c.snippet.is_some_and(|r| r.id() == id && !r.kept());
        if !self.clips.iter().any(links) {
            return;
        }
        let kept_back = self.snippet(id).is_some_and(|(_, sn)| {
            crate::ai_bridge::withheld::kept_back_by_a_rule(&self.settings, sn)
        });
        if !kept_back {
            return;
        }
        for c in self.clips.iter_mut().filter(|c| links(c)) {
            c.snippet = SnippetRef::new(id, true);
        }
    }

    /// Bring every link's `kept` mark up to date with where its snippet is now, so that a
    /// snippet deleted later leaves an item that is still kept from AI tools (#373). Runs with
    /// every change (`touch`), and again right before a snippet is deleted (`remove_snippet`,
    /// `take_snippet`), so a change that skipped `touch` cannot leave a stale mark.
    pub(crate) fn note_kept_links(&mut self) {
        if !self.clips.iter().any(|c| c.snippet.is_some()) {
            return;
        }
        let now: Vec<(usize, bool)> = self
            .clips
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let r = c.snippet?;
                let k = self.snippet_kept(r.id())?;
                (k != r.kept()).then_some((i, k))
            })
            .collect();
        for (i, k) in now {
            if let Some(r) = self.clips[i].snippet {
                self.clips[i].snippet = SnippetRef::new(r.id(), k);
            }
        }
    }
}
