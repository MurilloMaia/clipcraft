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
