/// #280: the release-notes link pattern compiles, and a pattern that does not is `None`
/// (links stay as written) rather than a panic.
#[cfg(not(feature = "app-store"))]
#[test]
fn the_link_pattern_never_panics() {
    assert_eq!(
        super::notes_as_text("- see [the notes](https://example.com/x) now"),
        "•  see the notes now"
    );
    assert!(super::compile_link_pattern(super::MARKDOWN_LINK).is_some());
    assert!(super::compile_link_pattern(r"\[(unclosed").is_none());
}

#[test]
fn platform_in_plain_words() {
    use super::platform_label;
    assert_eq!(platform_label("macos", "aarch64"), "macOS, Apple silicon");
    assert_eq!(platform_label("macos", "x86_64"), "macOS, Intel");
    assert_eq!(
        platform_label("windows", "x86_64"),
        "Windows, 64-bit Intel or AMD"
    );
    assert_eq!(platform_label("windows", "aarch64"), "Windows, 64-bit ARM");
    assert_eq!(
        platform_label("linux", "x86_64"),
        "Linux, 64-bit Intel or AMD"
    );
    assert_eq!(platform_label("freebsd", "riscv64"), "freebsd, riscv64");
}

#[cfg(not(feature = "app-store"))]
#[test]
fn release_notes_read_as_plain_text() {
    let md = "### Added\n- Check for a new version ([#74](https://github.com/x/y/issues/74)).\n* **Bold** and `code`\n\nPlain line";
    assert_eq!(
        super::notes_as_text(md),
        "Added\n•  Check for a new version (#74).\n•  Bold and code\n\nPlain line"
    );
}

/// #74: an automatic check that fails says nothing; one that was asked for says so; 404
/// (nothing published yet) is information, not an error.
#[cfg(not(feature = "app-store"))]
#[test]
fn update_line_is_quiet_about_automatic_failures() {
    use crate::update::{Failure, Outcome, State};
    let failed = |manual| State {
        last: Some(Outcome::Failed(Failure::Timeout)),
        manual,
        ..Default::default()
    };
    let quiet = super::update_line(&State::default(), true);
    assert_eq!(
        super::update_line(&failed(false), true),
        quiet,
        "automatic: as if nothing happened"
    );
    assert_eq!(
        super::update_line(&failed(true), true).0,
        "Couldn't check for updates. Try again later."
    );
    let no_info = State {
        last: Some(Outcome::NoInfo),
        ..Default::default()
    };
    assert_eq!(
        super::update_line(&no_info, true),
        ("No update information is published yet.".to_string(), None)
    );
    let ok = State {
        last: Some(Outcome::UpToDate),
        ..Default::default()
    };
    assert_eq!(super::update_line(&ok, true).1, Some(true));
    assert!(
        super::update_line(&ok, true)
            .0
            .contains(env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(
        super::update_line(&State::default(), false).0,
        "Automatic update checks are off."
    );
    let checking = State {
        checking: true,
        last: Some(Outcome::UpToDate),
        ..Default::default()
    };
    assert_eq!(
        super::update_line(&checking, true).0,
        "Checking for updates…"
    );
}

/// #75: every install phase has its line (none before it starts), a failure is a danger
/// line that says nothing was installed or the current version is unchanged, and the
/// buttons picked from two labels are translated.
#[cfg(not(feature = "app-store"))]
#[test]
fn every_install_phase_has_its_line() {
    use crate::update_install::{Error, Phase, demo_phase};
    use crate::widgets::StatusKind;
    assert_eq!(super::install_line(&Phase::Idle), None);
    let kind = |k: &str| super::install_line(&demo_phase(k).expect(k)).expect(k);
    let (text, k) = kind("downloading");
    assert_eq!(
        (text.as_str(), k),
        (
            "Downloading version 0.5.0… 14.3 MB of 38.0 MB",
            StatusKind::Info
        )
    );
    assert_eq!(kind("verifying").1, StatusKind::Info);
    assert_eq!(kind("ready").1, StatusKind::Success);
    assert!(kind("ready").0.contains("restarts to finish"));
    assert_eq!(kind("install-failed").1, StatusKind::Danger);
    assert!(kind("cancelled").0.contains("Nothing was installed"));
    assert!(kind("manual").0.contains("downloaded and checked"));
    for e in [
        Error::NoChecksum,
        Error::BadSums,
        Error::Unsigned,
        Error::BadSignature(crate::update_install::SigError::Invalid),
        Error::Mismatch,
        Error::Offline,
        Error::Timeout,
        Error::Refused(403),
        Error::BadHost,
        Error::WrongSize,
        Error::Disk("disk full".into()),
        Error::Prepare("mount failed".into()),
        Error::Start("no".into()),
    ] {
        let text = super::install_error_text(&e);
        assert!(
            text.contains("Nothing was installed")
                || text.contains("nothing was installed")
                || text.contains("nothing was downloaded or installed")
                || text.contains("current version is unchanged"),
            "{e:?}: {text}"
        );
    }
    for en in [
        "Download and install",
        "Try again",
        "Restart to update",
        "Open the package",
        "Open the disk image",
        super::MAC_RESIGN_NOTE,
        super::MAC_KEEP_NOTE,
    ] {
        assert!(crate::i18n::translated_in_every_language(en), "{en}");
    }
}

/// The privacy lines are picked from a list, so the source check can't see them.
#[test]
fn privacy_lines_about_going_online_are_translated() {
    for en in [
        "Everything stays on this computer: no account and no sync. ClipCraft goes online only to check for updates once a day, sending just its version and your system's name.",
        "Everything stays on this computer: no account, no sync, and ClipCraft connects to the internet only when you press “Check for updates”.",
        // The store edition's two (#475).
        "Everything stays on this computer: no account and no sync. ClipCraft never connects to the internet.",
        "ClipCraft never connects to the internet.",
    ] {
        assert!(crate::i18n::translated_in_every_language(en), "{en}");
    }
}

#[test]
fn sizes_read_well() {
    assert_eq!(super::human_size(512), "512 B");
    assert_eq!(super::human_size(80 * 1024), "80 KB");
    assert_eq!(super::human_size(3 * 1_048_576 + 524_288), "3.5 MB");
}

/// Every `CLIPCRAFT_UPDATE` state gets its status line (04-11): a check when up to date, a
/// warning when a check that was asked for failed, information for checking, nothing
/// published yet and checks switched off.
#[cfg(not(feature = "app-store"))]
#[test]
fn every_update_state_has_its_status_line() {
    use crate::widgets::StatusKind;
    let kind = |name: &str, auto: bool| {
        let st = crate::update::demo_state(name).expect(name);
        super::update_kind(super::update_line(&st, auto).1)
    };
    assert_eq!(kind("none", true), StatusKind::Success);
    assert_eq!(kind("failed", true), StatusKind::Danger);
    assert_eq!(kind("noinfo", true), StatusKind::Info);
    assert_eq!(kind("checking", true), StatusKind::Info);
    assert_eq!(
        super::update_kind(super::update_line(&crate::update::State::default(), false).1),
        StatusKind::Info
    );
    // The credits name the Slate design, in both languages.
    let en = "Inspired by the open-source clipboard managers Clipy and Maccy. Built with Rust and egui. The look is the “Slate” design.";
    assert!(
        crate::i18n::translation_in(crate::i18n::Language::Portuguese, en)
            .is_some_and(|p| p.contains("“Slate”"))
    );
}
