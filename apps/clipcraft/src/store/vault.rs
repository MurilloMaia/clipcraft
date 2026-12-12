//! Secrets in the store: their saved names, the fingerprints that recognise a copied value, and the
//! vault calls made with the store unlocked.

use super::{Clip, ClipData, SortBy, Store, now_secs, secret_hash};
use crate::sync::LockExt;

/// Why a secret couldn't be added, read, changed or deleted.
#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    /// Without the saved names, a new id could be one already used in the vault.
    #[error("secrets.json couldn't be read, so no secret can be added now")]
    NamesUnreadable,
    #[error("this secret no longer exists")]
    Unknown,
    #[error("the new value is empty")]
    EmptyValue,
    /// The system's secure store refused (its own words).
    #[error(transparent)]
    Vault(#[from] crate::secrets::VaultError),
}

// The vault calls the app makes (#126). The system's store can be slow or wait on a password
// prompt, so each of these takes what it needs under the store lock, lets go, asks the vault
// through a copy of it, then locks again to record the result.

/// [`Store::read_secret`], with the store unlocked while the vault is read.
pub fn read_secret_in(store: &std::sync::Mutex<Store>, id: u64) -> Result<String, SecretError> {
    let vault = store.lock_or_recover().vault.clone();
    let v = vault.get(id)?;
    store.lock_or_recover().secret_was_read(id, &v);
    Ok(v)
}

/// Read a secret's value and count it as used, with the store unlocked while the vault is read.
pub fn use_secret_in(store: &std::sync::Mutex<Store>, id: u64) -> Result<String, SecretError> {
    let vault = store.lock_or_recover().vault.clone();
    let v = vault.get(id)?;
    let mut s = store.lock_or_recover();
    // Deleted while the vault was asked (the store was unlocked): not used, then.
    if !s.secrets.iter().any(|x| x.id == id) {
        return Err(SecretError::Unknown);
    }
    s.secret_was_read(id, &v);
    s.secret_used(id);
    Ok(v)
}

/// [`Store::add_secret`], with the store unlocked while the vault is written.
pub fn add_secret_in(
    store: &std::sync::Mutex<Store>,
    name: &str,
    value: &str,
) -> Result<u64, SecretError> {
    let (id, vault) = {
        let mut s = store.lock_or_recover();
        (s.new_secret_id()?, s.vault.clone())
    };
    vault.set(id, value)?;
    Ok(store.lock_or_recover().secret_added(id, name, value))
}

/// [`Store::change_secret_value`], with the store unlocked while the vault is written.
pub fn change_secret_value_in(
    store: &std::sync::Mutex<Store>,
    id: u64,
    value: &str,
) -> Result<(), SecretError> {
    let vault = {
        let s = store.lock_or_recover();
        s.may_change_secret(id, value)?;
        s.vault.clone()
    };
    vault.set(id, value)?;
    let mut s = store.lock_or_recover();
    // Deleted while the vault was written (the store was unlocked): leave no value behind.
    if !s.secrets.iter().any(|x| x.id == id) {
        drop(s);
        let _ = vault.delete(id);
        return Err(SecretError::Unknown);
    }
    s.secret_value_changed(id, value);
    Ok(())
}

/// [`Store::delete_secret`], with the store unlocked while the vault deletes it.
pub fn delete_secret_in(store: &std::sync::Mutex<Store>, id: u64) -> Result<(), SecretError> {
    let vault = store.lock_or_recover().vault.clone();
    vault.delete(id)?;
    store.lock_or_recover().secret_deleted(id);
    Ok(())
}

/// Does the history show this item as an item of its own: not hidden (sensitive) and not
/// temporary? The rule behind [`Store::shows_text`] (and the first test of `ai_bridge::history`).
fn clip_is_shown(c: &Clip) -> bool {
    c.sensitive.is_none() && c.expires_at.is_none()
}

impl Store {
    /// Save a named secret into the secure store. Plain copies of it in the history are
    /// replaced by one entry that shows only the name (with a padlock).
    /// (The app calls [`add_secret_in`], which asks the vault with the store unlocked.)
    pub fn add_secret(&mut self, name: &str, value: &str) -> Result<u64, SecretError> {
        let id = self.new_secret_id()?;
        self.vault.set(id, value)?;
        Ok(self.secret_added(id, name, value))
    }

    /// The id for a new secret, if one may be added.
    fn new_secret_id(&mut self) -> Result<u64, SecretError> {
        if !self.may_write("secrets.json") {
            // Without the saved names, a new id could be one already used in the vault, and
            // saving it would write over that secret's value.
            return Err(SecretError::NamesUnreadable);
        }
        Ok(self.new_id())
    }

    /// The vault holds secret `id` now: list it under `name`.
    fn secret_added(&mut self, id: u64, name: &str, value: &str) -> u64 {
        if self.fp_key.is_none() {
            self.init_fingerprint_key();
        }
        let fp_mac = self
            .lasting_fp_key()
            .map(|k| crate::secrets::fingerprint(&k, value));
        let name = if name.trim().is_empty() {
            "Untitled secret"
        } else {
            name.trim()
        };
        self.secrets.push(crate::secrets::SecretMeta {
            id,
            name: name.to_string(),
            created: now_secs(),
            last_used: 0,
            uses: 0,
            fp: None,
            fp_mac,
        });
        if !self.absorb_plain_copies() {
            self.add_secret_ref(id);
        }
        self.touch();
        id
    }

    /// Which saved secret this text is, if any (its index), and through which scheme.
    pub(crate) fn find_secret(&self, text: &str) -> Option<(usize, crate::secrets::FpMatch)> {
        let key = self.fp_key?;
        if self.secrets.is_empty() {
            return None;
        }
        let mac = crate::secrets::fingerprint(&key, text);
        self.secrets
            .iter()
            .enumerate()
            .find_map(|(i, x)| x.matches(&key, &mac, text).map(|m| (i, m)))
    }

    /// Does the history show this text as an item of its own: a text item that is neither hidden
    /// (sensitive) nor temporary? An MCP render (#315) hands the clipboard over only then, so a
    /// copy the history never kept (from an app in Exclusions, marked confidential or
    /// short-lived by its app, made while saving was paused) is never handed over either.
    pub(crate) fn shows_text(&self, text: &str) -> bool {
        self.clips
            .iter()
            .any(|c| clip_is_shown(c) && c.text() == Some(text))
    }

    /// Which saved secret this text is, if any (without upgrading a 0.6.0 fingerprint).
    #[cfg(test)]
    pub fn secret_for_text(&self, text: &str) -> Option<u64> {
        self.find_secret(text).map(|(i, _)| self.secrets[i].id)
    }

    /// Like [`Self::secret_for_text`]; and a secret recognized by its 0.6.0 fingerprint gets
    /// the current one, now that its value is at hand (#127).
    pub(crate) fn recognize_secret(&mut self, text: &str) -> Option<u64> {
        let (i, how) = self.find_secret(text)?;
        if how == crate::secrets::FpMatch::Legacy
            && let Some(key) = self.lasting_fp_key()
        {
            self.secrets[i].set_fingerprint(crate::secrets::fingerprint(&key, text));
            self.touch();
        }
        Some(self.secrets[i].id)
    }

    /// Turn plain-text history items that equal a saved secret into its name-only entry
    /// (the newest copy keeps its place; extra copies are dropped). Returns true if any changed.
    pub fn absorb_plain_copies(&mut self) -> bool {
        if self.fp_key.is_none() || self.secrets.is_empty() {
            return false;
        }
        let mut changed = false;
        let mut i = 0;
        while i < self.clips.len() {
            let text = self.clips[i].text().map(str::to_owned);
            let sid = text.and_then(|t| self.recognize_secret(&t));
            if let Some(sid) = sid {
                changed = true;
                if self.clips.iter().any(|c| c.secret_id() == Some(sid)) {
                    self.clips.remove(i);
                    continue;
                }
                let c = &mut self.clips[i];
                c.data = ClipData::Secret { secret_id: sid };
                c.hash = secret_hash(sid);
                c.sensitive = None;
                c.expires_at = None;
            }
            i += 1;
        }
        if changed {
            // The plain copies may still be in history.db's log.
            self.request_scrub(crate::db::Scrub::Checkpoint);
            self.touch();
        }
        changed
    }

    /// At start-up: load the fingerprint key from ClipCraft's folder and tidy the history.
    /// This never opens the Keychain (so macOS never asks for a password when the app starts):
    /// a secret without a fingerprint, or with only a 0.6.0 one, gets the current one the
    /// first time it is used or shown (or, for a 0.6.0 one, when a plain copy matches it).
    pub fn init_fingerprints(&mut self) {
        let new = self.init_fingerprint_key();
        if new
            && self
                .secrets
                .iter()
                .any(crate::secrets::SecretMeta::has_fingerprint)
        {
            // Made with an older key: they are refreshed as each secret is used.
            for x in &mut self.secrets {
                x.clear_fingerprint();
            }
            self.touch();
        }
        self.absorb_plain_copies();
    }

    /// Load (or make) the fingerprint key into `fp_key`. True if it was made now, so the
    /// fingerprints saved before can't be checked. A `fingerprint.key` that is there but can't
    /// be read is left as it is, and listed in `unreadable` (said in the start-up toast): this
    /// session uses a key of its own and saves no fingerprint made with it, so the saved ones
    /// keep working once the file reads again.
    fn init_fingerprint_key(&mut self) -> bool {
        use crate::secrets::KeyOrigin;
        let (key, origin) = crate::secrets::local_fingerprint_key(self.data_dir.as_deref());
        self.fp_key = Some(key);
        self.fp_key_session_only =
            matches!(origin, KeyOrigin::SessionOnly(_) | KeyOrigin::Unsaved(_));
        self.unsaved_key = matches!(origin, KeyOrigin::Unsaved(_));
        self.unreadable.retain(|(f, _)| *f != "fingerprint.key");
        match &origin {
            KeyOrigin::SessionOnly(why) if self.data_dir.is_some() => {
                self.unreadable.push(("fingerprint.key", why.clone()));
            }
            // Said like any failed save; the next save writes it.
            KeyOrigin::Unsaved(why) => {
                self.save_error = Some(format!("fingerprint.key: {why}"));
                self.dirty = true;
            }
            _ => {}
        }
        matches!(origin, KeyOrigin::New | KeyOrigin::Unsaved(_))
    }

    /// The fingerprint key, if fingerprints made with it may be saved (see `fp_key_session_only`).
    pub(super) fn lasting_fp_key(&self) -> Option<crate::secrets::FpKey> {
        self.fp_key.filter(|_| !self.fp_key_session_only)
    }

    /// Read a secret's value from the vault (only when the person uses or shows it), filling
    /// in its fingerprint if it had none, or only the 0.6.0 one.
    /// (The app calls [`read_secret_in`], which asks the vault with the store unlocked.)
    #[cfg(test)]
    pub fn read_secret(&mut self, id: u64) -> Result<String, SecretError> {
        let v = self.vault.get(id)?;
        self.secret_was_read(id, &v);
        Ok(v)
    }

    /// Secret `id` was read from the vault: fill in its fingerprint if it had none.
    fn secret_was_read(&mut self, id: u64, v: &str) {
        if let (Some(key), Some(m)) = (
            self.lasting_fp_key(),
            self.secrets.iter_mut().find(|x| x.id == id),
        ) && m.fp_mac.is_none()
        {
            m.set_fingerprint(crate::secrets::fingerprint(&key, v));
            self.absorb_plain_copies();
            self.touch();
        }
    }

    /// Write a new value for an existing secret ("Change value…", #61). The name, dates, use
    /// count and its history entry (with its pin) stay as they are: only the value in the vault
    /// and its fingerprint change. Nothing changes if the vault refuses the new value.
    /// (The app calls [`change_secret_value_in`], which asks the vault with the store unlocked.)
    #[cfg(test)]
    pub fn change_secret_value(&mut self, id: u64, value: &str) -> Result<(), SecretError> {
        self.may_change_secret(id, value)?;
        self.vault.set(id, value)?;
        self.secret_value_changed(id, value);
        Ok(())
    }

    fn may_change_secret(&self, id: u64, value: &str) -> Result<(), SecretError> {
        if !self.secrets.iter().any(|x| x.id == id) {
            return Err(SecretError::Unknown);
        }
        if value.is_empty() {
            return Err(SecretError::EmptyValue);
        }
        Ok(())
    }

    /// The vault holds a new value for secret `id` now.
    fn secret_value_changed(&mut self, id: u64, value: &str) {
        if self.fp_key.is_none() {
            self.init_fingerprint_key();
        }
        // (None with a session-only key: the new value gets its fingerprint when next used.)
        let fp_mac = self
            .lasting_fp_key()
            .map(|k| crate::secrets::fingerprint(&k, value));
        if let Some(m) = self.secrets.iter_mut().find(|x| x.id == id) {
            m.fp = None;
            m.fp_mac = fp_mac;
        }
        // Plain copies of the new value in the history now show as this secret.
        self.absorb_plain_copies();
        self.touch();
    }

    /// (The app calls [`delete_secret_in`], which asks the vault with the store unlocked.)
    #[cfg(test)]
    pub fn delete_secret(&mut self, id: u64) -> Result<(), SecretError> {
        self.vault.delete(id)?;
        self.secret_deleted(id);
        Ok(())
    }

    /// The vault no longer holds secret `id`.
    fn secret_deleted(&mut self, id: u64) {
        self.secrets.retain(|x| x.id != id);
        self.clips.retain(|c| c.secret_id() != Some(id));
        self.touch();
    }

    /// Read a secret's value and count it as used.
    #[cfg(test)]
    pub fn use_secret(&mut self, id: u64) -> Result<String, SecretError> {
        let v = self.read_secret(id)?;
        self.secret_used(id);
        Ok(v)
    }

    /// Count secret `id` as used (nothing, if it is no longer saved).
    fn secret_used(&mut self, id: u64) {
        let Some(m) = self.secrets.iter_mut().find(|x| x.id == id) else {
            return;
        };
        m.uses += 1;
        m.last_used = now_secs();
        if self.settings.sort_by == SortBy::LastUsed {
            self.add_secret_ref(id);
        }
        self.touch();
    }

    pub fn secret_name(&self, id: u64) -> Option<&str> {
        self.secrets
            .iter()
            .find(|x| x.id == id)
            .map(|x| x.name.as_str())
    }

    /// Put a secret at the top of the history (by name only), or move it there.
    pub fn add_secret_ref(&mut self, secret_id: u64) {
        let now = now_secs();
        if let Some(pos) = self
            .clips
            .iter()
            .position(|c| c.secret_id() == Some(secret_id))
        {
            let mut c = self.clips.remove(pos);
            c.created = now;
            self.clips.insert(0, c);
        } else {
            let id = self.new_id();
            self.clips.insert(
                0,
                Clip {
                    id,
                    data: ClipData::Secret { secret_id },
                    hash: secret_hash(secret_id),
                    created: now,
                    last_used: 0,
                    uses: 0,
                    pinned: false,
                    sensitive: None,
                    expires_at: None,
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
        }
        self.touch();
    }

    /// Pin or unpin a secret's entry in the history (adding the entry if needed).
    pub fn set_secret_pinned(&mut self, secret_id: u64, pinned: bool) {
        if !self.clips.iter().any(|c| c.secret_id() == Some(secret_id)) {
            self.add_secret_ref(secret_id);
        }
        if let Some(c) = self
            .clips
            .iter_mut()
            .find(|c| c.secret_id() == Some(secret_id))
        {
            c.set_pinned(pinned);
        }
        self.touch();
    }

    pub fn secret_pinned(&self, secret_id: u64) -> bool {
        self.clips
            .iter()
            .any(|c| c.secret_id() == Some(secret_id) && c.pinned)
    }

    /// Turn a history item into a secret entry in place (its text is dropped from the history).
    pub fn convert_to_secret_ref(&mut self, clip_id: u64, secret_id: u64) {
        if let Some(c) = self.clips.iter_mut().find(|c| c.id == clip_id) {
            c.data = ClipData::Secret { secret_id };
            c.hash = secret_hash(secret_id);
            c.sensitive = None;
            c.expires_at = None;
        } else {
            self.add_secret_ref(secret_id);
        }
        // The plain text may still be in history.db's log.
        self.request_scrub(crate::db::Scrub::Checkpoint);
        self.touch();
    }
}
