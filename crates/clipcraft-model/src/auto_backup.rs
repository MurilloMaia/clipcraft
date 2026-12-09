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
mod tests {
    use super::*;

    fn read(json: &str) -> AutoBackup {
        #[derive(Deserialize)]
        struct W {
            #[serde(default, deserialize_with = "lenient")]
            a: AutoBackup,
        }
        serde_json::from_str::<W>(&format!(r#"{{"a":{json}}}"#))
            .unwrap()
            .a
    }

    #[test]
    fn off_by_default_and_left_out_of_the_file() {
        let d = AutoBackup::default();
        assert!(!d.enabled && d.is_default() && d.has_content());
        assert!(!d.due(10_000_000), "off is never due");
    }

    #[test]
    fn what_this_build_cannot_read_falls_back_part_by_part() {
        let a = read(r#"{"enabled":true,"every":"Hourly","keep":"many","snippets":3,"last":-1}"#);
        assert!(a.enabled, "the readable parts stay");
        assert_eq!(a.every, BackupEvery::Weekly);
        assert_eq!((a.keep, a.snippets, a.last), (DEFAULT_KEEP, true, 0));
        for bad in ["null", "7", r#""on""#, "[]"] {
            assert!(read(bad).is_default(), "{bad}");
        }
    }

    #[test]
    fn the_place_of_the_mark_is_read_back_and_a_file_from_before_has_none() {
        let a = read(r#"{"enabled":true,"id":"0a1b2c3d","home":"00ff00ff00ff00ff"}"#);
        assert_eq!(a.home, "00ff00ff00ff00ff");
        assert!(read(r#"{"enabled":true,"id":"0a1b2c3d"}"#).home.is_empty());
        assert!(read(r#"{"home":"not hex"}"#).home.is_empty());
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("home"));
        assert!(
            !serde_json::to_string(&AutoBackup::default())
                .unwrap()
                .contains("home")
        );
    }

    #[test]
    fn keep_is_clamped_and_nothing_ticked_reads_as_off() {
        assert_eq!(read(r#"{"keep":0}"#).keep, 1);
        assert_eq!(read(r#"{"keep":9999}"#).keep, MAX_KEEP);
        let a = read(r#"{"enabled":true,"snippets":false,"settings":false,"history":false}"#);
        assert!(!a.enabled && !a.has_content());
    }

    #[test]
    fn due_once_when_turned_on_then_once_a_period() {
        let mut a = AutoBackup {
            enabled: true,
            every: BackupEvery::Daily,
            ..Default::default()
        };
        assert!(a.due(1_000_000), "never made one: now");
        a.last = 1_000_000;
        assert!(!a.due(1_000_000 + 86_399));
        assert!(a.due(1_000_000 + 86_400));
        // Off for months: one is due, and after it is made the next waits a whole period.
        assert!(a.due(1_000_000 + 90 * 86_400));
        a.last = 1_000_000 + 90 * 86_400;
        assert!(!a.due(a.last + 1));
        // The clock was set back: do not wait for it to catch up.
        assert!(a.due(a.last - 5));
        // Nothing ticked can't be due even if the file says on.
        a.snippets = false;
        a.settings = false;
        a.history = false;
        assert!(!a.due(u64::MAX / 2));
    }

    #[test]
    fn only_a_well_formed_install_mark_is_kept() {
        assert_eq!(read(r#"{"id":"0a1b2c3d"}"#).id, "0a1b2c3d");
        for bad in [
            r#""0A1B2C3D""#,
            r#""0a1b2c3""#,
            r#""0a1b2c3d4""#,
            r#""../../x""#,
            "7",
        ] {
            assert!(read(&format!(r#"{{"id":{bad}}}"#)).id.is_empty(), "{bad}");
        }
        assert!(
            !serde_json::to_string(&AutoBackup::default())
                .unwrap()
                .contains("\"id\"")
        );
    }

    #[test]
    fn periods_are_ordered() {
        let s: Vec<u64> = BackupEvery::ALL.iter().map(|e| e.secs()).collect();
        assert!(s[0] < s[1] && s[1] < s[2]);
    }

    #[test]
    fn the_settings_file_keeps_old_files_unchanged_and_reads_newer_ones() {
        use crate::Settings;
        // A file from before the feature: off, and written back without the key.
        let old = Settings::from_file(br#"{"max_history":123}"#).unwrap();
        assert!(old.auto_backup.is_default());
        assert!(!serde_json::to_string(&old).unwrap().contains("auto_backup"));
        // On, and it survives a round trip.
        let mut s = Settings::default();
        s.auto_backup.enabled = true;
        s.auto_backup.every = BackupEvery::Monthly;
        s.auto_backup.keep = 9;
        s.auto_backup.history = false;
        s.auto_backup.id = "0a1b2c3d".into();
        let back = Settings::from_file(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(back.auto_backup, s.auto_backup);
        // A later version's period or a wrong type never sets the file aside.
        for bad in [
            r#"{"max_history":7,"auto_backup":{"enabled":true,"every":"Hourly"}}"#,
            r#"{"max_history":7,"auto_backup":"yes"}"#,
            r#"{"max_history":7,"auto_backup":{"enabled":true,"also":{"new":1}}}"#,
        ] {
            let loaded = Settings::from_file(bad.as_bytes()).expect(bad);
            assert_eq!(loaded.max_history, 7, "{bad}");
        }
    }
}
