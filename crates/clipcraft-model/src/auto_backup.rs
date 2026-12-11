//! Settings → Backup & data → Automatic backups (#328): the choices kept in `settings.json`
//! under `auto_backup`.
//!
//! Off by default, on new installs and on upgrades alike. The key is left out of the file while
//! everything is at its default, so a settings file from before it is written back unchanged.
//! The reader is lenient part by part: a value this build can't read (a later version's period,
//! say) reads as that part's default, never as a lost file, and a backup that would hold nothing
//! reads as off.

use serde::{Deserialize, Serialize};

/// How often an automatic backup is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum BackupEvery {
    Daily,
    #[default]
    Weekly,
    Monthly,
}

impl BackupEvery {
    pub const ALL: [BackupEvery; 3] = [Self::Daily, Self::Weekly, Self::Monthly];

    /// The time between two backups, in seconds (a month is 30 days: a backup is a safety net,
    /// not a calendar entry).
    pub fn secs(self) -> u64 {
        match self {
            Self::Daily => 86_400,
            Self::Weekly => 7 * 86_400,
            Self::Monthly => 30 * 86_400,
        }
    }

    fn from_stored(s: &str) -> Option<Self> {
        Some(match s {
            "Daily" => Self::Daily,
            "Weekly" => Self::Weekly,
            "Monthly" => Self::Monthly,
            _ => return None,
        })
    }
}

impl<'de> Deserialize<'de> for BackupEvery {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Self::from_stored(&s).ok_or_else(|| serde::de::Error::unknown_variant(&s, &["Daily"]))
    }
}

/// The most automatic backups kept (a person who wants more can copy them elsewhere).
pub const MAX_KEEP: u32 = 50;
/// How many are kept until the person says otherwise.
pub const DEFAULT_KEEP: u32 = 5;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoBackup {
    /// The switch. Off until the person turns it on, and never on with nothing to put in.
    pub enabled: bool,
    pub every: BackupEvery,
    /// How many automatic backups are kept (1 to [`MAX_KEEP`]); older ones are removed.
    pub keep: u32,
    /// What goes in. Secrets' values never do.
    pub snippets: bool,
    pub settings: bool,
    pub history: bool,
    /// When the last automatic backup was saved (`now_secs`; 0: never).
    pub last: u64,
    /// This install's mark in its automatic backups' file names (8 lowercase hex digits; empty
    /// until the first one is made). Two computers that share a backup folder (a synced folder)
    /// each remove only their own old automatic backups, never the other's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Where and on which computer the mark was made (a short fingerprint of the data folder's
    /// path and the computer's name; empty for a mark made before 0.15.0, which is adopted).
    /// A data folder copied by hand to another place or computer carries the mark with it, and
    /// two installs would then remove each other's backups: when this no longer fits, the mark is
    /// made again (#368).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub home: String,
}

/// Is `s` an install mark as [`AutoBackup::id`] stores it?
pub fn valid_id(s: &str) -> bool {
    s.len() == 8
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

impl Default for AutoBackup {
    fn default() -> Self {
        Self {
            enabled: false,
            every: BackupEvery::default(),
            keep: DEFAULT_KEEP,
            snippets: true,
            settings: true,
            history: true,
            last: 0,
            id: String::new(),
            home: String::new(),
        }
    }
}

impl AutoBackup {
    /// Still what a settings file from before this feature gives (so it is left out when written).
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Is at least one part ticked? A backup with nothing in it can't be turned on.
    pub fn has_content(&self) -> bool {
        self.snippets || self.settings || self.history
    }

    /// The number to keep, in range.
    pub fn keep_clamped(&self) -> usize {
        self.keep.clamp(1, MAX_KEEP) as usize
    }

    /// Is a backup due at `now`? Once when it is turned on, then when a whole period has passed
    /// (so a computer that was off for weeks gets one backup, not one per missed period). A last
    /// time in the future (the clock was set back) counts as due, so it can't switch backups off
    /// for good.
    pub fn due(&self, now: u64) -> bool {
        if !self.enabled || !self.has_content() {
            return false;
        }
        self.last == 0 || self.last > now || now - self.last >= self.every.secs()
    }

    /// The part names ticked, for the person ("snippets", "settings", "history").
    pub fn parts(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.snippets {
            v.push("snippets");
        }
        if self.settings {
            v.push("settings");
        }
        if self.history {
            v.push("history");
        }
        v
    }
}

/// `settings.json`'s `auto_backup`, read part by part: anything that isn't an object is the
/// default (off), and each part this build can't read is that part's default.
pub fn lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AutoBackup, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let Some(o) = v.as_object() else {
        return Ok(AutoBackup::default());
    };
    let def = AutoBackup::default();
    let flag = |k: &str, d: bool| o.get(k).and_then(serde_json::Value::as_bool).unwrap_or(d);
    let mut a = AutoBackup {
        enabled: flag("enabled", def.enabled),
        every: o
            .get("every")
            .and_then(|v| v.as_str())
            .and_then(BackupEvery::from_stored)
            .unwrap_or(def.every),
        keep: o
            .get("keep")
            .and_then(serde_json::Value::as_u64)
            .map_or(def.keep, |n| n.clamp(1, u64::from(MAX_KEEP)) as u32),
        snippets: flag("snippets", def.snippets),
        settings: flag("settings", def.settings),
        history: flag("history", def.history),
        last: o
            .get("last")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
        // A mark this build can't read is a new install's: its old files are left alone.
        id: o
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| valid_id(s))
            .map(str::to_string)
            .unwrap_or_default(),
        // A place that can't be read is none: the mark is adopted where it is (as a 0.14.0 one).
        home: o
            .get("home")
            .and_then(|v| v.as_str())
            .filter(|s| s.len() <= 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_string)
            .unwrap_or_default(),
    };
    if !a.has_content() {
        a.enabled = false;
    }
    Ok(a)
}

#[cfg(test)]
mod tests;
