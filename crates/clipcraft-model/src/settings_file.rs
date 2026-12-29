//! `settings.json`: every preference ClipCraft keeps, its defaults and how a file is read. The
//! file is read on every start, so a field's name, its default and the leniency of its reader
//! decide what older and newer builds can open: nothing here changes without a test that pins it
//! (the app's tests load the files under its `testdata/`, and the `settings_file` fuzz target,
//! next to this crate in `fuzz/`, runs every seed under `fuzz/corpus/settings_file/`).

use crate::{
    AppRef, ClearEvery, ConfidentialAction, Highlight, Lang, OpenMode, PopupPosition, SearchMode,
    SensitiveAction, SortBy, TemporaryNotice, ThemeChoice, TrayIconMark, TrayIconStyle,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub max_history: usize,
    pub group_size: usize,
    pub title_length: usize,
    pub reorder_after_use: bool,
    pub hide_after_use: bool,
    pub auto_paste: bool,
    pub save_text: bool,
    pub save_images: bool,
    /// Read the text in new pictures in the background, on this computer, and find pictures by
    /// it (#227). Off by default. Added after 0.11: older settings files get false.
    pub ocr_index: bool,
    /// Add screenshots saved as files in the system's screenshot folder to the history, as
    /// pictures (#427). Off by default; macOS only for now. Added in 0.21: older settings files
    /// get false.
    pub watch_screenshots: bool,
    /// Keep files copied in a file manager (as their paths, #221). Added in 0.12: older settings
    /// files read as on.
    pub save_files: bool,
    /// Remove unpinned items older than this many days (0: off).
    pub max_age_days: u32,
    /// The number shown beside "Remove items older than" while that is off, offered again when
    /// it is ticked. Added in 0.3: older settings files get the default.
    pub max_age_days_last: u32,
    pub detect_sensitive: bool,
    pub sensitive_action: SensitiveAction,
    pub sensitive_ttl_secs: u32,
    pub clear_clipboard_on_expire: bool,
    pub mask_sensitive: bool,
    pub theme: ThemeChoice,
    /// The colour theme (new in 0.6, Slate): Default follows `theme`; Midnight, Sepia, Forest and
    /// High contrast have their own base, which `theme` also holds (so an older ClipCraft, which
    /// ignores this field, shows the matching Light or Dark look). Missing → Default; an unknown
    /// name (a theme of a later version) reads as Default instead of failing the whole file.
    #[serde(deserialize_with = "crate::theme::lenient_color_theme")]
    pub color_theme: crate::theme::ColorTheme,
    pub hotkey_history: String,
    pub hotkey_snippets: String,
    pub show_numbers: bool,
    /// Bumped when defaults change so older settings files get upgraded.
    #[serde(default)] // missing in old files -> 0, so they get upgraded
    pub settings_rev: u32,
    pub show_tray: bool,
    pub close_to_tray: bool,
    pub start_in_tray: bool,
    pub hide_dock_in_tray: bool,
    /// Keep ClipCraft's window and pop-up out of screen sharing and recordings (#230). macOS and
    /// Windows only; a missing field reads as off.
    pub hide_from_capture: bool,
    /// Show the splash screen when ClipCraft is opened by hand and takes a moment to start
    /// (#294). On unless turned off, also for a settings file from before it.
    pub show_splash: bool,
    /// "ClipCraft is still running" was shown the first time the window was closed.
    pub close_hint_shown: bool,
    pub tray_inline: usize,
    pub tray_show_snippets: bool,
    // General
    pub launch_at_login: bool,
    pub sort_by: SortBy,
    pub clear_on_quit: bool,
    pub clear_every: ClearEvery,
    pub last_auto_clear: u64,
    /// The legacy tray setting remains readable by older releases. Unknown values fall back to
    /// Clipboard instead of making the whole settings file unreadable.
    #[serde(deserialize_with = "lenient_tray_icon_style")]
    pub tray_icon_style: TrayIconStyle,
    /// Additional original tray marks. Older builds ignore this optional key and still
    /// read the compatible value in `tray_icon_style`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "lenient_tray_icon_mark"
    )]
    pub tray_icon_mark: Option<TrayIconMark>,
    // Menu
    pub save_duplicates: bool,
    pub replace_duplicate: bool,
    pub tray_show_icons: bool,
    pub numbers_from_zero: bool,
    pub tray_number_shortcuts: bool,
    pub snippets_above_history: bool,
    pub tray_clear_item: bool,
    pub confirm_clear: bool,
    pub tray_show_images: bool,
    pub tray_image_w: u32,
    pub tray_image_h: u32,
    pub tray_color_preview: bool,
    // Types
    pub confidential: ConfidentialAction,
    pub ignore_remote: bool,
    // Exclude
    pub excluded_apps: Vec<AppRef>,
    // Shortcuts
    pub hotkey_secrets: String,
    pub hotkey_clear: String,
    pub hotkey_settings: String,
    /// "Paste next" while pasting one by one (#257). Registered only while a queue runs.
    pub hotkey_queue: String,
    // Advanced
    pub alt_deletes: bool,
    pub shift_paste_deletes: bool,
    /// Letting go of the keys of the open shortcut pastes the item the pop-up stopped on, when
    /// the shortcut was pressed again to step to it (#231). Off by default.
    pub paste_on_release: bool,
    /// j / k / h / l move in the lists while no text field has the keys (#231). Off by default.
    pub vim_keys: bool,
    /// Keep the interface still (no moving background, pulses or slides).
    pub reduce_motion: bool,
    /// What the history / snippets shortcut opens.
    pub open_mode: OpenMode,
    // Pop-up (ideas from Maccy)
    pub popup_position: PopupPosition,
    pub popup_last_pos: Option<(f32, f32)>,
    pub search_mode: SearchMode,
    pub highlight: Highlight,
    pub popup_preview: bool,
    pub popup_show_search: bool,
    pub popup_show_footer: bool,
    pub popup_app_icons: bool,
    pub popup_color_swatch: bool,
    pub popup_image_height: u32,
    // Ignore
    pub exclude_all_except: bool,
    /// "Don't save text like this" as ClipCraft 0.13 and before kept it. Since #367 the rules
    /// are `sensitive_rules` entries with the action `dont_save`; this key is read once (every
    /// pattern in it becomes such a rule, see [`Settings::migrate_ignore_patterns`]) and written
    /// back derived from those rules, so an older build still does not save what it did not
    /// before. Nothing else reads it.
    pub ignore_patterns: Vec<String>,
    /// Settings → Privacy & secrets → Sensitive text (#360, added in 0.14): the rules that make a
    /// copy sensitive or keep a text from AI tools. Left out of the file while nothing is stored
    /// (the built-in checks on, nothing else), so a settings file from before it is written back
    /// unchanged. An older build ignores the key and, saving, drops it (docs/specs/sensitive-text-rules.md §9).
    #[serde(
        default,
        skip_serializing_if = "crate::rules::SensitiveRules::is_default"
    )]
    pub sensitive_rules: crate::rules::SensitiveRules,
    pub clear_system_clipboard: bool,
    // Appearance
    pub accent: crate::theme::Accent,
    pub glow: f32,
    pub glass: f32,
    pub backdrop: crate::theme::Backdrop,
    pub density: crate::theme::Density,
    pub ui_scale: f32,
    pub emoji_icons: bool,
    pub tab_icons: bool,
    pub mono_previews: bool,
    pub language: clipcraft_i18n::Language,
    /// While ⌘ / Ctrl is held: show shortcut badges on buttons, and the shortcuts card.
    pub shortcut_badges: bool,
    pub shortcut_card: bool,
    // Code
    /// Mark copied text as code when it looks like code.
    pub code_auto_detect: bool,
    /// The language used by "Show as code" (None: guess it from the text).
    #[serde(deserialize_with = "crate::lenient_lang")]
    pub code_default_lang: Option<Lang>,
    /// Spaces per level for the standard formatter.
    pub code_indent: usize,
    /// Run the formatter when a text is turned into code.
    pub code_format_on_convert: bool,
    /// Quick pop-up: seconds the selection rests on a snippet before its description opens
    /// in a side panel (0: never on its own).
    pub popup_desc_secs: u32,
    /// What goes between snippets pasted together (#248). Added after 0.8.2: older settings files
    /// get a new line.
    pub join_separator: clipcraft_selection::JoinSeparator,
    /// After pasting a snippet that has `{cursor}`, press the left arrow to put the caret back
    /// there (#225). Added after 0.9: older settings files get true.
    pub snippet_cursor: bool,
    /// For `{selection}` (#375): when the app in front shows no selection to the accessibility
    /// reading (or PRIMARY on Linux), press the copy key in it, read the copy and put the
    /// clipboard back. Off unless the person turns it on; added after 0.14: older settings
    /// files get false.
    pub snippet_selection_copy: bool,
    /// The "Paste as" transform used last (#224); it is offered first. Added after 0.9: older
    /// settings files get none.
    pub last_transform: Option<clipcraft_text::transform::Transform>,
    /// The emoji and symbols picked last on the pop-up's Symbols tab (#428), most recent first,
    /// each as the text that is pasted; at most 24. Only the picked characters, never what was
    /// searched. Added in 0.21: older settings files get none, and an older ClipCraft ignores
    /// the field.
    pub recent_symbols: Vec<String>,
    /// History shows the pinned items as one line, "Pinned (7) ▸", that opens them, instead of
    /// listing them at the top (#228). Added after 0.9: older settings files get false.
    pub collapse_pins: bool,
    /// Draw ␣ ⇥ ↵ for the spaces, tabs and line breaks at the ends of a text, in rows and in the
    /// detail panel (#232). Display only. Added after 0.9: older settings files get false.
    pub show_marks: bool,
    /// Where "Back up now" saves (#217): empty means the `backups` folder in the data folder.
    /// Added after 0.9: older settings files get empty. Not carried over by a restore.
    pub backup_folder: String,
    /// The Mac App Store edition's permission to reach `backup_folder` again after a restart
    /// (a security-scoped bookmark, base64; #475). Empty elsewhere and not written then. Not
    /// carried over by a restore.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub backup_folder_bookmark: String,
    /// The screenshot folder the person picked in the Mac App Store edition, which cannot ask
    /// the system where screenshots go (#475). Empty: nothing is watched there. Not carried
    /// over by a restore.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub screenshot_folder: String,
    /// The security-scoped bookmark of `screenshot_folder`, as for the backup folder.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub screenshot_folder_bookmark: String,
    /// When the last backup was made (`now_secs`; 0: never). Added after 0.9. Not carried over
    /// by a restore.
    pub last_backup: u64,
    /// Blink the menu-bar or tray icon when a copy is saved (#232); a skipped copy dims it.
    pub blink_on_copy: bool,
    /// Play a short sound when a copy is saved (#232).
    pub sound_on_copy: bool,
    /// Also read `3999d8` (six or eight hex digits, no `#`) as a colour (#219). Off by default:
    /// a word like "facade" is one. Added after 0.9: older settings files get false.
    pub color_bare_hex: bool,
    /// Also read the CSS colour names (`red`, `tan`) as colours (#219). Off by default.
    pub color_names: bool,
    /// Smart details (#226): read a text that is one date and time, number, email address or
    /// file path, and show its parts in the details with a copy for each. On by default; each
    /// has its own switch under Settings → Content types → Dates, numbers and addresses. Added after 0.10: older settings
    /// files get true.
    pub smart_time: bool,
    pub smart_number: bool,
    pub smart_email: bool,
    pub smart_path: bool,
    /// Keep the formatting (HTML, and RTF where the system gives it) of what is copied, beside
    /// its plain text (#220). Temporary items and saved secrets never keep it. Added after 0.11:
    /// older settings files get true.
    pub keep_formatting: bool,
    /// Using an item (Enter, a click, the number keys) puts its formatting back on the clipboard
    /// along with the text (#220). Off: only the text, as before. "Paste as plain text" and
    /// "Paste with formatting" (More actions, ⇧⌘A) always do what they say. Added after 0.11:
    /// older settings files get true.
    pub paste_formatting: bool,
    /// A snippet that is pasted or copied is kept in the history, marked as a snippet (#373):
    /// using that item acts as the snippet as it is now. Settings → History. Added after 0.14:
    /// older settings files get true.
    pub keep_pasted_snippets: bool,
    // Updates (#74; added in 0.5, older settings files get the defaults)
    /// Ask GitHub once a day whether a newer version is out.
    pub check_updates: bool,
    /// When the last update check started (seconds since 1970; 0: never).
    pub update_last_check: u64,
    /// The newer release the last check found, kept so About and the quiet indicator still
    /// show it after a restart. Cleared when a check says the app is up to date.
    pub update_known: Option<crate::update::Release>,
    /// The version whose "Updated to …" notice the window showed last (#445, added in 0.22.0).
    /// None in a settings file from before it: that person updated from an older version, and
    /// is told once. Left out of the file while None.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whats_new_seen: Option<String>,
    /// In-app tours (added in 0.7, docs/specs/tours.md §8): progress, offers and the catalogue
    /// revisions. Read leniently, part by part: a part this build can't read keeps its default
    /// (or, for one tour's record, its raw value) and never fails the settings file.
    #[serde(deserialize_with = "crate::tours::lenient_state")]
    pub tours: crate::tours::ToursState,
    /// Settings → AI tools (MCP) (#314, added in 0.13): off by default, the clients paired and
    /// what each may do. Left out of the file while it is the default, so a settings file from
    /// before it is written back unchanged; a value this build can't read reads as the default
    /// (off, nobody paired), never as a grant.
    #[serde(
        deserialize_with = "crate::ai_tools::lenient",
        skip_serializing_if = "crate::ai_tools::AiTools::is_default"
    )]
    pub ai_tools: crate::ai_tools::AiTools,
    /// Settings → Backup & data → Automatic backups (#328, added in 0.14): off by default.
    /// Left out of the file while it is the default, so a settings file from before it is
    /// written back unchanged; an older build ignores the key. A part this build can't read reads
    /// as its default. Not carried over by a restore.
    #[serde(
        deserialize_with = "crate::auto_backup::lenient",
        skip_serializing_if = "crate::auto_backup::AutoBackup::is_default"
    )]
    pub auto_backup: crate::auto_backup::AutoBackup,
    /// Settings → Privacy & secrets → Temporary items → "When something becomes temporary, tell
    /// me" (#364, added in 0.14). A system notification by default, also for a settings file
    /// from before it. Left out of the file while it is the default; a choice this build can't
    /// read (a later version's) reads as the default.
    #[serde(
        deserialize_with = "lenient_temporary_notice",
        skip_serializing_if = "is_default_notice"
    )]
    pub temporary_notice: TemporaryNotice,
    /// Settings → Shortcuts (#366, added in 0.15): the person's changes to the in-app shortcuts,
    /// per system. Left out of the file until the first change, so a file from a person who
    /// never remaps is what 0.14 writes; an older build ignores the key and loads the rest.
    /// Read leniently: a value that is not an object reads as no changes.
    #[serde(
        deserialize_with = "crate::keymap_file::lenient",
        skip_serializing_if = "crate::keymap_file::KeymapFile::is_empty"
    )]
    pub keymap: crate::keymap_file::KeymapFile,
}

fn is_default_notice(n: &TemporaryNotice) -> bool {
    *n == TemporaryNotice::default()
}

fn lenient_temporary_notice<'de, D>(deserializer: D) -> Result<TemporaryNotice, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(value
        .as_str()
        .and_then(TemporaryNotice::from_stored)
        .unwrap_or_default())
}

fn lenient_tray_icon_style<'de, D>(deserializer: D) -> Result<TrayIconStyle, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(match value.as_str() {
        Some("Stack") => TrayIconStyle::Stack,
        Some("Bookmark") => TrayIconStyle::Bookmark,
        Some("Clipboard") => TrayIconStyle::Clipboard,
        _ => TrayIconStyle::Clipboard,
    })
}

fn lenient_tray_icon_mark<'de, D>(deserializer: D) -> Result<Option<TrayIconMark>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    // A mark this build does not know (a later version's) reads as no mark, so the legacy
    // `tray_icon_style` that later version wrote beside it (its nearest known style) decides.
    Ok(value.as_str().and_then(TrayIconMark::from_stored))
}

impl Settings {
    /// The effective mark. With no usable extension the legacy style decides, and `Clipboard`
    /// (the default, and what every file from before the colour icon says) is the system's
    /// `default` mark (passed in by the app: the monochrome ClipCraft mark on macOS, the colour
    /// icon elsewhere). If an older build changed the legacy setting while preserving an extension field,
    /// prefer that change over the newer mark.
    pub fn effective_tray_icon_mark(&self, default: TrayIconMark) -> TrayIconMark {
        match self.tray_icon_mark {
            Some(mark) if mark.legacy_style() == self.tray_icon_style => mark,
            Some(_) | None => match self.tray_icon_style {
                TrayIconStyle::Clipboard => default,
                TrayIconStyle::Stack => TrayIconMark::Stack,
                TrayIconStyle::Bookmark => TrayIconMark::Bookmark,
            },
        }
    }

    /// Select a mark and keep the legacy setting useful to previous builds.
    pub fn set_tray_icon_mark(&mut self, mark: TrayIconMark, default: TrayIconMark) {
        self.tray_icon_style = mark.legacy_style();
        self.tray_icon_mark = mark.needs_extension(default).then_some(mark);
    }

    /// Which smart details are read (#226).
    pub fn smart_enabled(&self) -> clipcraft_text::smart::Enabled {
        clipcraft_text::smart::Enabled {
            time: self.smart_time,
            number: self.smart_number,
            email: self.smart_email,
            path: self.smart_path,
        }
    }

    /// What counts as a colour (#219): the codes with `#` and the functions always, the two
    /// spellings that take ordinary words only when Settings → Content types says so.
    pub fn color_options(&self) -> clipcraft_color::Options {
        clipcraft_color::Options {
            bare_hex: self.color_bare_hex,
            names: self.color_names,
        }
    }

    /// A settings.json as `Store::load` reads it: None when it can't be read at all (then the
    /// defaults stay). Fields the file lacks get their defaults, unknown fields are ignored and an
    /// unknown `color_theme` reads as Default (spec §3.3).
    pub fn from_file(bytes: &[u8]) -> Option<Settings> {
        let mut v = serde_json::from_slice::<Settings>(bytes).ok()?;
        // A number too large for an f32 (`1e39`) reads as infinity, which JSON can't hold: it
        // would be saved as `null`, and the next start couldn't read the file at all.
        let d = Settings::default();
        let finite = |x: f32, default: f32| if x.is_finite() { x } else { default };
        v.glow = finite(v.glow, d.glow);
        v.glass = finite(v.glass, d.glass);
        v.ui_scale = finite(v.ui_scale, d.ui_scale);
        v.popup_last_pos = v
            .popup_last_pos
            .filter(|(x, y)| x.is_finite() && y.is_finite());
        if v.settings_rev < 2 {
            // Pasting after picking an item is now on by default, like the original.
            v.auto_paste = true;
            v.settings_rev = 2;
        }
        v.migrate_ignore_patterns();
        Some(v)
    }

    /// Every pattern of the old `ignore_patterns` joins the rules as a "Don't save" rule unless
    /// one has it already (#367), then the key is made what the rules say. Reading a file twice
    /// changes nothing the second time; a pattern an older build added to the key meanwhile
    /// comes back as a rule, so nothing the person asked not to save is ever saved.
    pub fn migrate_ignore_patterns(&mut self) {
        for p in std::mem::take(&mut self.ignore_patterns) {
            self.sensitive_rules.add_dont_save(&p);
        }
        self.sync_ignore_patterns();
    }

    /// Make `ignore_patterns` what the enabled "Don't save" rules say: call it before the
    /// settings are written.
    pub fn sync_ignore_patterns(&mut self) {
        self.ignore_patterns = self.sensitive_rules.dont_save_patterns();
    }

    /// Never save a copy that matches `pattern` (tests and the sample data): the rule, and the
    /// old key made to match.
    pub fn add_dont_save_pattern(&mut self, pattern: &str) {
        self.sensitive_rules.add_dont_save(pattern);
        self.sync_ignore_patterns();
    }

    /// The settings of a new install: the defaults, plus what the system already says about
    /// the person (Reduce motion, #42; the app asks the system and passes the answer, since this
    /// crate makes no system call).
    pub fn first_install(system_reduces_motion: bool) -> Self {
        Self {
            reduce_motion: system_reduces_motion,
            ..Self::default()
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            max_history: 50,
            group_size: 10,
            title_length: 60,
            reorder_after_use: true,
            hide_after_use: true,
            auto_paste: true,
            save_text: true,
            save_images: true,
            ocr_index: false,
            watch_screenshots: false,
            save_files: true,
            max_age_days: 0,
            max_age_days_last: 30,
            detect_sensitive: true,
            sensitive_action: SensitiveAction::Expire,
            sensitive_ttl_secs: 60,
            clear_clipboard_on_expire: true,
            mask_sensitive: true,
            theme: ThemeChoice::System,
            color_theme: crate::theme::ColorTheme::Default,
            hotkey_history: "CmdOrCtrl+Shift+V".into(),
            hotkey_snippets: "CmdOrCtrl+Shift+B".into(),
            show_numbers: true,
            settings_rev: 2,
            show_tray: true,
            close_to_tray: true,
            start_in_tray: false,
            hide_dock_in_tray: true,
            hide_from_capture: false,
            show_splash: true,
            close_hint_shown: false,
            tray_inline: 10,
            launch_at_login: false,
            sort_by: SortBy::LastUsed,
            clear_on_quit: false,
            clear_every: ClearEvery::Never,
            last_auto_clear: 0,
            tray_icon_style: TrayIconStyle::Clipboard,
            tray_icon_mark: None,
            save_duplicates: true,
            replace_duplicate: true,
            tray_show_icons: true,
            numbers_from_zero: false,
            tray_number_shortcuts: true,
            snippets_above_history: false,
            tray_clear_item: true,
            confirm_clear: true,
            tray_show_images: true,
            tray_image_w: 100,
            tray_image_h: 32,
            tray_color_preview: true,
            confidential: ConfidentialAction::Temporary,
            ignore_remote: false,
            excluded_apps: Vec::new(),
            hotkey_secrets: String::new(),
            hotkey_clear: String::new(),
            hotkey_settings: String::new(),
            hotkey_queue: "CmdOrCtrl+Shift+Space".into(),
            alt_deletes: false,
            shift_paste_deletes: false,
            paste_on_release: false,
            vim_keys: false,
            reduce_motion: false,
            open_mode: OpenMode::Popup,
            popup_position: PopupPosition::Cursor,
            popup_last_pos: None,
            search_mode: SearchMode::Mixed,
            highlight: Highlight::Color,
            popup_preview: true,
            popup_show_search: true,
            popup_show_footer: true,
            popup_app_icons: true,
            popup_color_swatch: true,
            popup_image_height: 40,
            exclude_all_except: false,
            ignore_patterns: Vec::new(),
            sensitive_rules: Default::default(),
            clear_system_clipboard: false,
            // Slate's calm defaults for new installs (spec §3.4, Q2 and Q3). Every settings file
            // written so far holds these fields, so existing users keep what they had.
            accent: crate::theme::Accent::Coral,
            glow: 0.0,
            glass: 0.0,
            backdrop: crate::theme::Backdrop::Plain,
            density: crate::theme::Density::Comfortable,
            ui_scale: 1.0,
            emoji_icons: false,
            tab_icons: true,
            mono_previews: false,
            language: clipcraft_i18n::Language::System,
            shortcut_badges: true,
            shortcut_card: true,
            tray_show_snippets: true,
            code_auto_detect: false,
            code_default_lang: None,
            collapse_pins: false,
            code_indent: 4,
            code_format_on_convert: false,
            popup_desc_secs: 2,
            join_separator: clipcraft_selection::JoinSeparator::NewLine,
            snippet_cursor: true,
            snippet_selection_copy: false,
            last_transform: None,
            recent_symbols: Vec::new(),
            show_marks: false,
            backup_folder: String::new(),
            backup_folder_bookmark: String::new(),
            screenshot_folder: String::new(),
            screenshot_folder_bookmark: String::new(),
            last_backup: 0,
            blink_on_copy: false,
            sound_on_copy: false,
            color_bare_hex: false,
            color_names: false,
            smart_time: true,
            smart_number: true,
            smart_email: true,
            smart_path: true,
            keep_formatting: true,
            paste_formatting: true,
            keep_pasted_snippets: true,
            check_updates: true,
            update_last_check: 0,
            update_known: None,
            whats_new_seen: None,
            tours: crate::tours::ToursState::default(),
            ai_tools: crate::ai_tools::AiTools::default(),
            auto_backup: crate::auto_backup::AutoBackup::default(),
            temporary_notice: TemporaryNotice::default(),
            keymap: crate::keymap_file::KeymapFile::default(),
        }
    }
}
