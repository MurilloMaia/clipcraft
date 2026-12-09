//! The one registry: every shortcut ClipCraft has, what it does, where it works, its default on
//! each system, and whether it can be changed.
//!
//! Defaults are written once, in text. `Mod` is the command key: ⌘ on a Mac, Ctrl elsewhere.
//! `Ctrl` is the Control key itself, `Cmd` ⌘ (Win, Super). A default that differs by system
//! says so with [`OsSet`].
//!
//! Ids are part of the file format once shipped (`settings.json` → `keymap`): never renamed,
//! never reused. `RETIRED` lists the ones taken out.

use crate::scope::Scope;

/// Which systems a default is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsSet {
    All,
    Mac,
    /// Windows and Linux.
    NotMac,
    Windows,
    Linux,
}

impl OsSet {
    pub fn has(self, os: crate::chord::Os) -> bool {
        use crate::chord::Os;
        match self {
            OsSet::All => true,
            OsSet::Mac => os == Os::Mac,
            OsSet::NotMac => os != Os::Mac,
            OsSet::Windows => os == Os::Windows,
            OsSet::Linux => os == Os::Linux,
        }
    }
}

/// A setting that turns a binding on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    /// Settings → Shortcuts → "Vim keys in lists".
    VimKeys,
    /// "Hold ⌥ to delete it from the history".
    AltDeletes,
    /// "Hold ⇧ to paste it and then delete it".
    ShiftPasteDeletes,
}

/// When a binding is live, beyond its scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    /// Only while a text field is being edited.
    Typing,
    /// Not while a text field is being edited.
    NotTyping,
    Setting(Flag),
    NotSetting(Flag),
}

impl When {
    /// Can both be true at the same time?
    pub fn can_both(self, other: When) -> bool {
        use When::*;
        !matches!((self, other), (Typing, NotTyping) | (NotTyping, Typing))
            && match (self, other) {
                (Setting(a), NotSetting(b)) | (NotSetting(a), Setting(b)) => a != b,
                _ => true,
            }
    }
}

/// Why a shortcut cannot be changed (shown on the page, §5.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixed {
    /// Esc: the one key that always gets you out.
    Esc,
    /// Tab and Shift+Tab move between controls.
    Tab,
    /// Enter, Space and the arrows on a focused control.
    Keys,
    /// The system's text keys.
    TextKeys,
    /// The system's own key (⌘Q on a Mac).
    System,
    /// Each letter is the one shown in the "Paste as" list.
    Chooser,
    /// A question from an AI tool: no key typed for another app may allow a change. (Its Esc
    /// is `dialog.cancel`'s; there is no row of its own.)
    AiQuestion,
    /// It follows another shortcut.
    Follows,
    /// Can be changed one day, not yet: the screen still reads its keys from its own code.
    NotYet,
}

/// Whether the person may change an action's keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remap {
    Free,
    Fixed(Fixed),
}

/// One default: a chord on some systems.
#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub os: OsSet,
    pub chord: &'static str,
    pub when: When,
    /// The binding works only in this one of the action's scopes.
    pub only_in: Option<Scope>,
}

impl Def {
    pub const fn when(mut self, when: When) -> Def {
        self.when = when;
        self
    }

    pub const fn only(mut self, scope: Scope) -> Def {
        self.only_in = Some(scope);
        self
    }
}

const fn d(chord: &'static str) -> Def {
    Def {
        os: OsSet::All,
        chord,
        when: When::Always,
        only_in: None,
    }
}

const fn on(os: OsSet, chord: &'static str) -> Def {
    Def {
        os,
        chord,
        when: When::Always,
        only_in: None,
    }
}

/// One thing a key can do.
#[derive(Clone, Copy, Debug)]
pub struct Action {
    /// A stable name that is part of the file format: `window.pause`.
    pub id: &'static str,
    /// The English name; also the translation key.
    pub name: &'static str,
    pub scopes: &'static [Scope],
    pub defaults: &'static [Def],
    pub remap: Remap,
    /// On a Mac the action is fixed for this reason (⌘Q), whatever `remap` says.
    pub mac_fixed: Option<Fixed>,
}

impl Action {
    pub fn remap_on(&self, os: crate::chord::Os) -> Remap {
        match (os, self.mac_fixed) {
            (crate::chord::Os::Mac, Some(why)) => Remap::Fixed(why),
            _ => self.remap,
        }
    }
}

const NY: Remap = Remap::Fixed(Fixed::NotYet);

const fn a(
    id: &'static str,
    name: &'static str,
    scopes: &'static [Scope],
    defaults: &'static [Def],
    remap: Remap,
) -> Action {
    Action {
        id,
        name,
        scopes,
        defaults,
        remap,
        mac_fixed: None,
    }
}

use Flag::{AltDeletes, ShiftPasteDeletes, VimKeys};
use Scope::{
    Chooser, Dialog, Global, History, Lists, Popup, Queue, Secrets, Settings, Sheet, Snippets,
    TextField, Tour, Window,
};

/// Ids that were taken out of the registry: never reused.
pub const RETIRED: &[&str] = &[];

/// Every action. The order is the order of the page and of "the earlier action keeps it".
pub static ACTIONS: &[Action] = &[
    // ---- From any app. Stored in the old `hotkey_*` fields, not in `keymap`.
    a(
        "global.history",
        "Open history",
        &[Global],
        &[d("Mod+Shift+V")],
        Remap::Free,
    ),
    a(
        "global.snippets",
        "Snippets",
        &[Global],
        &[d("Mod+Shift+B")],
        Remap::Free,
    ),
    a("global.secrets", "Secrets", &[Global], &[], Remap::Free),
    a("global.clear", "Clear history", &[Global], &[], Remap::Free),
    a(
        "global.settings",
        "Open settings",
        &[Global],
        &[],
        Remap::Free,
    ),
    a(
        "global.queue_next",
        "Paste next, one by one",
        &[Global],
        &[d("Mod+Shift+Space")],
        Remap::Free,
    ),
    // ---- Everywhere in the window.
    a(
        "window.tab_prev",
        "Previous tab",
        &[Window],
        &[d("Alt+Mod+ArrowLeft"), d("Ctrl+Shift+Tab")],
        Remap::Free,
    ),
    a(
        "window.tab_next",
        "Next tab",
        &[Window],
        &[d("Alt+Mod+ArrowRight"), d("Ctrl+Tab")],
        Remap::Free,
    ),
    a(
        "window.tab_1",
        "Go to tab 1",
        &[Window],
        &[d("Alt+Mod+1")],
        Remap::Free,
    ),
    a(
        "window.tab_2",
        "Go to tab 2",
        &[Window],
        &[d("Alt+Mod+2")],
        Remap::Free,
    ),
    a(
        "window.tab_3",
        "Go to tab 3",
        &[Window],
        &[d("Alt+Mod+3")],
        Remap::Free,
    ),
    a(
        "window.tab_4",
        "Go to tab 4",
        &[Window],
        &[d("Alt+Mod+4")],
        Remap::Free,
    ),
    a(
        "window.settings",
        "Settings",
        &[Window, Popup],
        &[d("Mod+Comma")],
        Remap::Free,
    ),
    a(
        "window.help",
        "Help and tours",
        &[Window, Popup],
        &[on(OsSet::Mac, "Mod+Question"), d("F1")],
        Remap::Free,
    ),
    a(
        "window.pause",
        "Pause or resume saving",
        &[Window],
        &[d("Alt+Mod+P")],
        Remap::Free,
    ),
    a(
        "window.clear",
        "Clear history…",
        &[Window, Popup],
        &[
            on(OsSet::Mac, "Alt+Mod+Backspace"),
            on(OsSet::NotMac, "Ctrl+Shift+Delete"),
        ],
        Remap::Free,
    ),
    Action {
        mac_fixed: Some(Fixed::System),
        ..a(
            "window.quit",
            "Quit ClipCraft",
            &[Window],
            &[d("Mod+Q")],
            Remap::Free,
        )
    },
    a(
        "window.undo_delete",
        "Undo delete",
        &[Window],
        &[d("Mod+Z").when(When::NotTyping)],
        NY,
    ),
    // ---- Settings.
    a(
        "settings.section_prev",
        "Previous section",
        &[Settings],
        &[d("Alt+Mod+ArrowUp"), on(OsSet::NotMac, "Ctrl+PageUp")],
        Remap::Free,
    ),
    a(
        "settings.section_next",
        "Next section",
        &[Settings],
        &[d("Alt+Mod+ArrowDown"), on(OsSet::NotMac, "Ctrl+PageDown")],
        Remap::Free,
    ),
    // ---- The lists (History, Snippets, Secrets, the pop-up).
    a("list.search", "Search", &[Lists], &[d("Mod+F")], NY),
    a(
        "list.up",
        "Move up",
        &[Lists],
        &[
            d("ArrowUp"),
            on(OsSet::Mac, "Ctrl+P"),
            d("K").when(When::Setting(VimKeys)),
        ],
        NY,
    ),
    a(
        "list.down",
        "Move down",
        &[Lists],
        &[
            d("ArrowDown"),
            on(OsSet::Mac, "Ctrl+N"),
            d("J").when(When::Setting(VimKeys)),
        ],
        NY,
    ),
    a("list.use", "Use the item", &[Lists], &[d("Enter")], NY),
    a(
        "list.copy_only",
        "Copy only",
        &[Lists],
        &[d("Mod+Enter")],
        NY,
    ),
    a(
        "list.quick",
        "Use item 1–9",
        &[Lists],
        &[
            d("Mod+1"),
            d("Mod+2"),
            d("Mod+3"),
            d("Mod+4"),
            d("Mod+5"),
            d("Mod+6"),
            d("Mod+7"),
            d("Mod+8"),
            d("Mod+9"),
        ],
        NY,
    ),
    a(
        "list.range_up",
        "Extend the selection up",
        &[History, Snippets, Popup],
        &[d("Shift+ArrowUp")],
        NY,
    ),
    a(
        "list.range_down",
        "Extend the selection down",
        &[History, Snippets, Popup],
        &[d("Shift+ArrowDown")],
        NY,
    ),
    a(
        "list.step_up",
        "Move up, keeping the selection",
        &[History, Snippets, Popup],
        &[d("Mod+ArrowUp")],
        NY,
    ),
    a(
        "list.step_down",
        "Move down, keeping the selection",
        &[History, Snippets, Popup],
        &[d("Mod+ArrowDown")],
        NY,
    ),
    a(
        "list.toggle",
        "Add or remove from the selection",
        &[History, Snippets, Popup],
        &[d("Shift+Space")],
        NY,
    ),
    a(
        "list.reorder_up",
        "Move the item up",
        &[History, Snippets],
        &[d("Alt+ArrowUp")],
        NY,
    ),
    a(
        "list.reorder_down",
        "Move the item down",
        &[History, Snippets],
        &[d("Alt+ArrowDown")],
        NY,
    ),
    a(
        "list.delete",
        "Delete",
        &[Lists],
        &[
            d("Mod+Backspace"),
            d("Delete").when(When::NotTyping),
            d("Alt+Backspace").only(Popup),
        ],
        NY,
    ),
    a(
        "list.escape",
        "Clear the selection or the search, or hide",
        &[Lists],
        &[d("Escape")],
        Remap::Fixed(Fixed::Esc),
    ),
    a(
        "list.prev_folder",
        "Previous folder",
        &[Snippets],
        &[d("ArrowLeft"), d("H").when(When::Setting(VimKeys))],
        NY,
    ),
    a(
        "list.next_folder",
        "Next folder",
        &[Snippets],
        &[d("ArrowRight"), d("L").when(When::Setting(VimKeys))],
        NY,
    ),
    // ---- History, and the pop-up where it says so.
    a(
        "history.paste_plain",
        "Paste as plain text",
        &[History, Popup],
        &[d("Shift+Enter").when(When::NotSetting(ShiftPasteDeletes))],
        NY,
    ),
    a(
        "history.paste_delete",
        "Paste and delete",
        &[History],
        &[d("Shift+Enter").when(When::Setting(ShiftPasteDeletes))],
        NY,
    ),
    a(
        "history.delete_choosing",
        "Delete while choosing",
        &[History],
        &[d("Alt+Enter").when(When::Setting(AltDeletes))],
        NY,
    ),
    a(
        "history.pin",
        "Pin / unpin",
        &[History, Popup],
        &[d("Mod+P"), d("Alt+P").only(Popup)],
        NY,
    ),
    a(
        "history.title",
        "Title of a pin",
        &[History],
        &[d("F2")],
        NY,
    ),
    a(
        "history.edit",
        "Edit text…",
        &[History],
        &[d("Mod+Shift+E")],
        NY,
    ),
    a(
        "history.show",
        "Show / hide hidden text",
        &[History, Popup],
        &[d("Mod+I")],
        NY,
    ),
    a(
        "history.to_secrets",
        "Save to Secrets…",
        &[History, Popup],
        &[d("Mod+S")],
        NY,
    ),
    a(
        "history.to_snippets",
        "Add to snippets",
        &[History],
        &[d("Mod+Shift+S")],
        NY,
    ),
    a(
        "history.temporary",
        "Make temporary / keep",
        &[History],
        &[d("Mod+T")],
        NY,
    ),
    a(
        "history.code",
        "Code / plain text",
        &[History, Snippets],
        &[d("Mod+E")],
        NY,
    ),
    a(
        "history.format",
        "Format code",
        &[History, Snippets],
        &[d("Mod+Shift+F")],
        NY,
    ),
    a(
        "history.open_secrets",
        "Open in Secrets",
        &[History],
        &[d("Mod+O")],
        NY,
    ),
    a(
        "link.open",
        "Open link in browser",
        &[History, Popup],
        &[d("Mod+L")],
        NY,
    ),
    a(
        "link.clean",
        "Copy link without tracking",
        &[History, Popup],
        &[d("Mod+Shift+L")],
        NY,
    ),
    a(
        "link.markdown",
        "Copy link as Markdown",
        &[History, Popup],
        &[d("Mod+Shift+M")],
        NY,
    ),
    a(
        "color.hex",
        "Copy color as HEX",
        &[History, Popup],
        &[d("Mod+Shift+H")],
        NY,
    ),
    a(
        "color.rgb",
        "Copy color as RGB",
        &[History, Popup],
        &[d("Mod+Shift+R")],
        NY,
    ),
    a(
        "color.hsl",
        "Copy color as HSL",
        &[History, Popup],
        &[d("Mod+Shift+G")],
        NY,
    ),
    a(
        "files.reveal",
        "Show copied files in the file manager",
        &[History],
        &[d("Mod+R")],
        NY,
    ),
    a(
        "files.copy_path",
        "Copy the path of copied files, or the text in a picture",
        &[History],
        &[d("Mod+Shift+C")],
        NY,
    ),
    a(
        "paste.as",
        "Paste as…",
        &[History, Snippets, Popup],
        &[d("Mod+Shift+A")],
        NY,
    ),
    a(
        "queue.start",
        "Paste the picked items one by one",
        &[History, Popup],
        &[d("Mod+Shift+O")],
        NY,
    ),
    // ---- Snippets and Secrets.
    a(
        "snippets.new",
        "New snippet",
        &[Snippets],
        &[d("Mod+N")],
        NY,
    ),
    a(
        "snippets.new_folder",
        "New folder",
        &[Snippets],
        &[d("Mod+Shift+N")],
        NY,
    ),
    a("secrets.new", "New secret", &[Secrets], &[d("Mod+N")], NY),
    a("secrets.show", "Show / hide", &[Secrets], &[d("Mod+I")], NY),
    a(
        "secrets.pin",
        "Pin in history",
        &[Secrets],
        &[d("Mod+P")],
        NY,
    ),
    // ---- The pop-up only.
    a(
        "popup.switch",
        "History / Snippets",
        &[Popup],
        &[d("Tab")],
        Remap::Free,
    ),
    a(
        "popup.preview",
        "Preview panel",
        &[Popup],
        &[d("Mod+Shift+Y")],
        Remap::Free,
    ),
    // ---- Dialogs, sheets, the chooser, the queue, tours.
    a(
        "dialog.cancel",
        "Cancel, close or deny",
        &[Dialog, Sheet, Chooser],
        &[d("Escape")],
        Remap::Fixed(Fixed::Esc),
    ),
    a(
        "dialog.press",
        "Press the focused button",
        &[Dialog],
        &[d("Enter"), d("Space")],
        Remap::Fixed(Fixed::Keys),
    ),
    a(
        "sheet.save",
        "Fill in or save",
        &[Sheet, Dialog],
        &[d("Mod+Enter")],
        NY,
    ),
    a(
        "sheet.next_field",
        "Next field",
        &[Sheet],
        &[d("Enter")],
        Remap::Fixed(Fixed::Keys),
    ),
    a(
        "chooser.pick",
        "Pick a way to paste",
        &[Chooser],
        &[
            d("T"),
            d("O"),
            d("L"),
            d("U"),
            d("C"),
            d("E"),
            d("Q"),
            d("P"),
            d("F"),
        ],
        Remap::Fixed(Fixed::Chooser),
    ),
    a(
        "chooser.last",
        "Use the one used last",
        &[Chooser],
        &[d("Enter")],
        Remap::Fixed(Fixed::Chooser),
    ),
    a(
        "queue.stop",
        "Stop pasting one by one",
        &[Queue],
        &[d("Escape")],
        Remap::Fixed(Fixed::Esc),
    ),
    a(
        "tour.leave",
        "Leave the tour",
        &[Tour],
        &[d("Escape")],
        Remap::Fixed(Fixed::Esc),
    ),
    a(
        "tour.card",
        "Go to the tour card and back",
        &[Window, Popup, Tour],
        &[d("F6"), on(OsSet::Mac, "Alt+Mod+T")],
        NY,
    ),
    a(
        "tour.stay",
        "Stay inside the card",
        &[Tour],
        &[d("Tab"), d("Shift+Tab")],
        Remap::Fixed(Fixed::Tab),
    ),
    // ---- Text fields: the system's own.
    a(
        "text.select_all",
        "Select all",
        &[TextField],
        &[d("Mod+A")],
        Remap::Fixed(Fixed::TextKeys),
    ),
    a(
        "text.copy",
        "Copy",
        &[TextField],
        &[d("Mod+C")],
        Remap::Fixed(Fixed::TextKeys),
    ),
    a(
        "text.cut",
        "Cut",
        &[TextField],
        &[d("Mod+X")],
        Remap::Fixed(Fixed::TextKeys),
    ),
    a(
        "text.paste",
        "Paste",
        &[TextField],
        &[d("Mod+V")],
        Remap::Fixed(Fixed::TextKeys),
    ),
    a(
        "text.undo",
        "Undo",
        &[TextField],
        &[d("Mod+Z").when(When::Typing)],
        Remap::Fixed(Fixed::TextKeys),
    ),
    a(
        "text.redo",
        "Redo",
        &[TextField],
        &[d("Mod+Shift+Z"), on(OsSet::NotMac, "Ctrl+Y")],
        Remap::Fixed(Fixed::TextKeys),
    ),
];

/// The action with this id.
pub fn find(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// The ids of the six that are stored in the old `hotkey_*` fields.
pub fn is_global(id: &str) -> bool {
    id.starts_with("global.")
}
