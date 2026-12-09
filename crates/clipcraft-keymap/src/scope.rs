//! Where a shortcut works, and which places can be in front of the person at the same time.

/// Where a binding works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scope {
    /// From any app: the system takes the key before any window sees it.
    Global,
    /// Everywhere in the full window.
    Window,
    /// The lists of History, Snippets, Secrets and the pop-up.
    Lists,
    History,
    Snippets,
    Secrets,
    Settings,
    /// The quick pop-up (it replaces the window while it is open).
    Popup,
    /// A dialog (modal).
    Dialog,
    /// A sheet over the window (modal).
    Sheet,
    /// The "Paste as" chooser (modal).
    Chooser,
    /// While a paste queue runs: its Esc is read before the screen's.
    Queue,
    /// A tour's card has the focus: its keys are read before the screen's.
    Tour,
    /// A text field with the focus.
    TextField,
}

impl Scope {
    pub const ALL: [Scope; 14] = [
        Scope::Global,
        Scope::Window,
        Scope::Lists,
        Scope::History,
        Scope::Snippets,
        Scope::Secrets,
        Scope::Settings,
        Scope::Popup,
        Scope::Dialog,
        Scope::Sheet,
        Scope::Chooser,
        Scope::Queue,
        Scope::Tour,
        Scope::TextField,
    ];

    /// The name of the group the Settings page shows (the English text; the app translates it).
    pub fn title(self) -> &'static str {
        match self {
            Scope::Global => "From any app",
            Scope::Window => "Everywhere in the window",
            Scope::Lists => "Lists",
            Scope::History => "History",
            Scope::Snippets => "Snippets",
            Scope::Secrets => "Secrets",
            Scope::Settings => "Settings",
            Scope::Popup => "Quick pop-up",
            Scope::Dialog => "Dialogs",
            Scope::Sheet => "Sheets",
            Scope::Chooser => "Paste as",
            Scope::Queue => "Pasting one by one",
            Scope::Tour => "Tours",
            Scope::TextField => "Text fields",
        }
    }

    /// Is this scope in front when the places in `active` are? (`Global` always is; `Lists`
    /// is when any screen with a list is.)
    pub fn is_active(self, active: &[Scope]) -> bool {
        match self {
            Scope::Global => true,
            Scope::Lists => active.iter().any(|s| {
                matches!(
                    s,
                    Scope::History | Scope::Snippets | Scope::Secrets | Scope::Popup | Scope::Lists
                )
            }),
            other => active.contains(&other),
        }
    }

    /// Can a person have both in front of them at once, so that one key pressed would reach
    /// both? A scope overlaps itself.
    pub fn overlaps(self, other: Scope) -> bool {
        use Scope::*;
        if self == other {
            return true;
        }
        let (a, b) = if self < other {
            (self, other)
        } else {
            (other, self)
        };
        match (a, b) {
            // The system takes the key first: a global shortcut meets every scope.
            (Global, _) => true,
            // The window's own keys work on every screen of the window.
            (Window, History | Snippets | Secrets | Settings | Lists | TextField) => true,
            (Lists, History | Snippets | Secrets | Popup | TextField) => true,
            // A field can have the focus wherever there is one; the modal scopes have their own.
            (
                History | Snippets | Secrets | Settings | Popup | Dialog | Sheet | Chooser | Queue
                | Tour,
                TextField,
            ) => true,
            _ => false,
        }
    }
}

/// Can any scope of `a` and any of `b` be in front at once?
pub fn sets_overlap(a: &[Scope], b: &[Scope]) -> bool {
    a.iter().any(|x| b.iter().any(|y| x.overlaps(*y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_symmetric_and_reflexive() {
        for a in Scope::ALL {
            assert!(a.overlaps(a));
            for b in Scope::ALL {
                assert_eq!(a.overlaps(b), b.overlaps(a), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn global_meets_everything() {
        for s in Scope::ALL {
            assert!(Scope::Global.overlaps(s), "{s:?}");
        }
    }

    #[test]
    fn screens_do_not_meet_each_other_and_the_popup_replaces_the_window() {
        for (a, b) in [
            (Scope::History, Scope::Snippets),
            (Scope::History, Scope::Secrets),
            (Scope::Snippets, Scope::Secrets),
            (Scope::Settings, Scope::History),
            (Scope::Popup, Scope::Window),
            (Scope::Popup, Scope::History),
        ] {
            assert!(!a.overlaps(b), "{a:?} {b:?}");
        }
        assert!(Scope::Window.overlaps(Scope::History));
        assert!(Scope::Lists.overlaps(Scope::Popup));
    }

    #[test]
    fn modal_scopes_meet_only_the_system_and_text_fields() {
        for modal in [
            Scope::Dialog,
            Scope::Sheet,
            Scope::Chooser,
            Scope::Queue,
            Scope::Tour,
        ] {
            for s in Scope::ALL {
                let expect = matches!(s, Scope::Global | Scope::TextField) || s == modal;
                assert_eq!(modal.overlaps(s), expect, "{modal:?} {s:?}");
            }
        }
    }
}
