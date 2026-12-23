use super::*;
use std::net::TcpListener;
use std::sync::LazyLock;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;

/// `codesign -d -r-` output for an ad-hoc copy (0.8 releases) and a local-identity build.
const ADHOC_DR: &str = r#"cdhash H"9004932cfde84732f2d1d881701185615e6063b2" or cdhash H"8ce42cd7a910c634754982e0241952dbc2355467""#;
const LOCAL_DR: &str = r#"identifier "io.github.murillomaia.clipcraft" and certificate root = H"da3a780a88c9169ffed3720c5abcaab55bf8588a""#;

#[test]
fn reads_the_designated_requirement_from_codesign_output() {
    assert_eq!(
        designated_requirement(&format!("designated => {RELEASE_REQUIREMENT}\n")),
        Some(RELEASE_REQUIREMENT)
    );
    // Ad-hoc: an implicit requirement, printed as a comment.
    assert_eq!(
        designated_requirement(&format!("# designated => {ADHOC_DR}\n")),
        Some(ADHOC_DR)
    );
    assert_eq!(designated_requirement("Executable=/x\n"), None);
    assert_eq!(designated_requirement("designated => \n"), None);
    assert_eq!(designated_requirement(""), None);
}

#[test]
fn the_release_requirement_is_matched_exactly() {
    assert!(is_release_requirement(RELEASE_REQUIREMENT));
    assert!(is_release_requirement(&format!(
        "  {RELEASE_REQUIREMENT}\n"
    )));
    assert!(is_release_requirement(
        &RELEASE_REQUIREMENT.replace(" and ", "  and\t")
    ));
    assert!(!is_release_requirement(ADHOC_DR));
    assert!(!is_release_requirement(LOCAL_DR));
    // Another bundle id with the same certificate, or more alternatives: not ours.
    assert!(!is_release_requirement(&RELEASE_REQUIREMENT.replace(
        "io.github.murillomaia.clipcraft",
        "com.example.other"
    )));
    assert!(!is_release_requirement(&format!(
        "{RELEASE_REQUIREMENT} or {ADHOC_DR}"
    )));
    assert!(!is_release_requirement(""));
    // The pinned certificate is the published one (scripts/package-macos.sh pins its SHA-1).
    assert!(RELEASE_REQUIREMENT.contains(r#"H"41301fbbab6d139c1cedf91ce7f0417ae85ece30""#));
}

/// `codesign -d -r-` of a Developer ID copy: how codesign prints [`DEVELOPER_ID_REQUIREMENT`].
const DEVELOPER_ID_DR: &str = r#"identifier "io.github.murillomaia.clipcraft" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] /* exists */ and certificate leaf[field.1.2.840.113635.100.6.1.13] /* exists */ and certificate leaf[subject.OU] = "7G847XD5U2""#;

#[test]
fn the_developer_id_requirement_is_matched_however_codesign_spells_it() {
    assert!(is_developer_id_requirement(DEVELOPER_ID_REQUIREMENT));
    assert!(is_developer_id_requirement(DEVELOPER_ID_DR));
    // An unquoted team id, as codesign prints one that starts with a letter.
    assert!(is_developer_id_requirement(
        &DEVELOPER_ID_DR.replace(r#""7G847XD5U2""#, "7G847XD5U2")
    ));
    assert!(DEVELOPER_ID_REQUIREMENT.ends_with(r#"certificate leaf[subject.OU] = "7G847XD5U2""#));
    // Another team, another app, or no Apple anchor is not ClipCraft's Developer ID.
    for other in [
        DEVELOPER_ID_DR.replace("7G847XD5U2", "EQHXZ8M8AV"),
        DEVELOPER_ID_DR.replace("io.github.murillomaia.clipcraft", "com.example.other"),
        DEVELOPER_ID_DR.replace("anchor apple generic and ", ""),
        format!("{DEVELOPER_ID_DR} or {ADHOC_DR}"),
    ] {
        assert!(!is_developer_id_requirement(&other), "{other}");
        assert_eq!(Signer::of(&other), None, "{other}");
    }
    assert!(!is_developer_id_requirement(RELEASE_REQUIREMENT));
    assert!(!is_release_requirement(DEVELOPER_ID_DR));
}

#[test]
fn a_release_signed_copy_only_takes_a_release_signed_update() {
    let own = Some(RELEASE_REQUIREMENT);
    assert_eq!(required_signer(own), Some(Signer::Project));
    assert_eq!(check_signer(own, Some(RELEASE_REQUIREMENT)), Ok(()));
    for staged in [Some(ADHOC_DR), Some(LOCAL_DR), Some(""), None] {
        let err = check_signer(own, staged).unwrap_err();
        assert!(err.to_string().contains("publisher"), "{staged:?}: {err}");
    }
}

/// The move to Developer ID (#55): a project-signed copy takes a Developer ID update, and a
/// Developer ID copy takes only Developer ID, never the project certificate again.
#[test]
fn releases_can_move_to_developer_id_but_not_back() {
    let project = Some(RELEASE_REQUIREMENT);
    assert_eq!(check_signer(project, Some(DEVELOPER_ID_DR)), Ok(()));
    for own in [Some(DEVELOPER_ID_DR), Some(DEVELOPER_ID_REQUIREMENT)] {
        assert_eq!(required_signer(own), Some(Signer::DeveloperId));
        assert_eq!(check_signer(own, Some(DEVELOPER_ID_DR)), Ok(()));
        for staged in [
            Some(RELEASE_REQUIREMENT),
            Some(ADHOC_DR),
            Some(LOCAL_DR),
            None,
        ] {
            assert!(check_signer(own, staged).is_err(), "{own:?} -> {staged:?}");
        }
    }
    // What codesign checks the staged copy against says the same.
    assert_eq!(
        Signer::Project.requirement(),
        format!(
            "({RELEASE_REQUIREMENT}) or ({DEVELOPER_ID_REQUIREMENT}) or ({DEVELOPER_ID_REQUIREMENT_NEW})"
        )
    );
    assert_eq!(
        Signer::DeveloperId.requirement(),
        format!("({DEVELOPER_ID_REQUIREMENT}) or ({DEVELOPER_ID_REQUIREMENT_NEW})")
    );
}

// ------------------------------------------------------------------ the publisher's bundle id

/// `DEVELOPER_ID_DR` under the publisher's bundle identifier, as codesign prints it.
fn new_id_dr() -> String {
    DEVELOPER_ID_DR.replace("io.github.murillomaia.clipcraft", NEW_BUNDLE_ID)
}

/// The publisher's identifier (#475) is taken with the team's Developer ID only: from a copy
/// signed with the project certificate or with Developer ID.
#[test]
fn the_new_bundle_id_is_taken_with_the_teams_developer_id() {
    let new = new_id_dr();
    assert!(is_developer_id_requirement(&new));
    assert!(is_developer_id_requirement(DEVELOPER_ID_REQUIREMENT_NEW));
    assert_eq!(Signer::of(&new), Some(Signer::DeveloperId));
    for own in [
        Some(RELEASE_REQUIREMENT),
        Some(DEVELOPER_ID_REQUIREMENT),
        Some(new.as_str()),
    ] {
        assert_eq!(check_signer(own, Some(&new)), Ok(()), "{own:?}");
    }
    assert_eq!(check_identity(NEW_BUNDLE_ID, Some(&new)), Ok(()));
    // A copy that already has the new identifier still takes the old one from the same team.
    assert_eq!(check_signer(Some(&new), Some(DEVELOPER_ID_DR)), Ok(()));
}

/// The new identifier with another team, the project's self-signed certificate, an ad-hoc
/// signature, the local identity or none is refused, whoever this copy is; so is a third
/// identifier, and an Info.plist that says one identifier with the other's signature.
#[test]
fn the_new_bundle_id_is_refused_any_other_way() {
    let new = new_id_dr();
    let other_team = new.replace("7G847XD5U2", "EQHXZ8M8AV");
    let self_signed = RELEASE_REQUIREMENT.replace("io.github.murillomaia.clipcraft", NEW_BUNDLE_ID);
    let local = LOCAL_DR.replace("io.github.murillomaia.clipcraft", NEW_BUNDLE_ID);
    let third = DEVELOPER_ID_DR.replace("io.github.murillomaia.clipcraft", "com.example.other");
    for staged in [
        Some(other_team.as_str()),
        Some(self_signed.as_str()),
        Some(local.as_str()),
        Some(ADHOC_DR),
        Some(third.as_str()),
        None,
    ] {
        assert!(
            check_identity(NEW_BUNDLE_ID, staged).is_err(),
            "identity: {staged:?}"
        );
        for own in [Some(RELEASE_REQUIREMENT), Some(DEVELOPER_ID_REQUIREMENT)] {
            assert!(check_signer(own, staged).is_err(), "{own:?} -> {staged:?}");
        }
    }
    // An old-identifier Info.plist with the new signature, and the other way round.
    assert!(check_identity(BUNDLE_ID, Some(&new)).is_err());
    assert!(check_identity(NEW_BUNDLE_ID, Some(DEVELOPER_ID_DR)).is_err());
    // The old identifier keeps today's rules.
    assert_eq!(check_identity(BUNDLE_ID, Some(DEVELOPER_ID_DR)), Ok(()));
    assert_eq!(check_identity(BUNDLE_ID, Some(RELEASE_REQUIREMENT)), Ok(()));
    assert_eq!(check_identity(BUNDLE_ID, Some(ADHOC_DR)), Ok(()));
}

/// codesign checks a staged copy with the new identifier against its Developer ID requirement
/// alone, even from a copy that would otherwise get only `--verify --strict` (a local build).
#[test]
fn codesign_checks_the_new_bundle_id_against_its_developer_id_alone() {
    for signer in [None, Some(Signer::Project), Some(Signer::DeveloperId)] {
        assert_eq!(
            staged_requirement(NEW_BUNDLE_ID, signer).as_deref(),
            Some(DEVELOPER_ID_REQUIREMENT_NEW),
            "{signer:?}"
        );
    }
    assert_eq!(staged_requirement(BUNDLE_ID, None), None);
    assert_eq!(
        staged_requirement(BUNDLE_ID, Some(Signer::Project)),
        Some(Signer::Project.requirement())
    );
    // The two Developer ID requirements differ in the identifier only.
    assert_eq!(
        DEVELOPER_ID_REQUIREMENT_NEW,
        DEVELOPER_ID_REQUIREMENT.replace("io.github.murillomaia.clipcraft", NEW_BUNDLE_ID)
    );
}

/// The texts of the macOS preparation errors are the strings they replaced (#281): they end
/// up in "couldn't install" through `Error::Prepare`.
#[test]
fn prepare_errors_read_as_the_strings_they_replaced() {
    assert_eq!(
        PrepareError::InfoPlist("bad".into()).to_string(),
        "Info.plist: bad"
    );
    assert_eq!(
        PrepareError::InfoPlistNotDictionary.to_string(),
        "Info.plist is not a dictionary"
    );
    assert_eq!(
        PrepareError::NotClipCraft("com.example.other".into()).to_string(),
        "not ClipCraft (com.example.other)"
    );
    assert_eq!(
        PrepareError::WrongVersion {
            found: "0.9.0".into(),
            expected: "0.8.0".into()
        }
        .to_string(),
        "version 0.9.0 instead of 0.8.0"
    );
    assert_eq!(
        PrepareError::NoExecutable.to_string(),
        "no Contents/MacOS/clipcraft"
    );
    assert_eq!(
        PrepareError::WrongSigner("no signature".into()).to_string(),
        "it isn't signed by ClipCraft's publisher, like this copy is (no signature)"
    );
    assert_eq!(
        PrepareError::Tool {
            program: "/usr/bin/ditto".into(),
            detail: "No such file".into()
        }
        .to_string(),
        "/usr/bin/ditto: No such file"
    );
}

/// `check_signer` names what it found, and `check_bundle` says which of its checks failed.
#[test]
fn the_checks_return_the_error_for_what_they_found() {
    let own = Some(RELEASE_REQUIREMENT);
    assert_eq!(
        check_signer(own, None),
        Err(PrepareError::WrongSigner("no signature".into()))
    );
    assert_eq!(
        check_signer(own, Some(ADHOC_DR)),
        Err(PrepareError::WrongSigner(ADHOC_DR.into()))
    );
    let tmp = tmp_dir("bundle-errors");
    let app = tmp.join("ClipCraft.app");
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    assert!(matches!(
        check_bundle(&app, "0.8.0"),
        Err(PrepareError::InfoPlist(_))
    ));
    let write = |id: &str, v: &str| {
        let mut d = plist::Dictionary::new();
        d.insert("CFBundleIdentifier".into(), id.into());
        d.insert("CFBundleShortVersionString".into(), v.into());
        plist::Value::Dictionary(d)
            .to_file_xml(app.join("Contents/Info.plist"))
            .unwrap();
    };
    write("com.example.other", "0.8.0");
    assert_eq!(
        check_bundle(&app, "0.8.0"),
        Err(PrepareError::NotClipCraft("com.example.other".into()))
    );
    write(BUNDLE_ID, "0.9.0");
    assert_eq!(
        check_bundle(&app, "0.8.0"),
        Err(PrepareError::WrongVersion {
            found: "0.9.0".into(),
            expected: "0.8.0".into()
        })
    );
    write(BUNDLE_ID, "0.8.0");
    assert_eq!(check_bundle(&app, "0.8.0"), Err(PrepareError::NoExecutable));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn other_copies_keep_todays_check() {
    // Ad-hoc (0.8 and CI builds), the local identity, unsigned or unreadable: no requirement,
    // so they can move to a release-signed version, or to anything that passes --verify.
    for own in [Some(ADHOC_DR), Some(LOCAL_DR), None] {
        assert_eq!(required_signer(own), None, "{own:?}");
        for staged in [
            Some(RELEASE_REQUIREMENT),
            Some(DEVELOPER_ID_DR),
            Some(ADHOC_DR),
            Some(LOCAL_DR),
            None,
        ] {
            assert_eq!(check_signer(own, staged), Ok(()), "{own:?} -> {staged:?}");
        }
    }
}

/// The same requirement is pinned in the packaging script and the workflow.
#[test]
fn the_release_requirement_is_pinned_in_the_packaging_too() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = std::fs::read_to_string(root.join("scripts/package-macos.sh")).unwrap();
    assert!(
        script.contains(&format!("RELEASE_REQUIREMENT='{RELEASE_REQUIREMENT}'")),
        "scripts/package-macos.sh"
    );
    assert!(script.contains("RELEASE_CERT_SHA1=\"41301FBBAB6D139C1CEDF91CE7F0417AE85ECE30\""));
    let workflow = std::fs::read_to_string(root.join(".github/workflows/package.yml")).unwrap();
    // Line by line: a Windows checkout may have CRLF line endings.
    let line = format!("RELEASE_REQUIREMENT: {RELEASE_REQUIREMENT}");
    assert!(
        workflow.lines().any(|l| l.trim() == line),
        ".github/workflows/package.yml"
    );
}

#[test]
fn how_this_copy_was_installed() {
    let tmp = tmp_dir("kind");
    let image = tmp.join("ClipCraft.AppImage");
    std::fs::write(&image, b"x").unwrap();
    let bin = Path::new("/usr/bin/clipcraft");
    let other = Path::new("/home/me/clipcraft/target/release/clipcraft");
    assert_eq!(kind_for("macos", None, other, false), Some(Kind::Dmg));
    assert_eq!(
        kind_for("windows", None, other, false),
        Some(Kind::NsisSetup)
    );
    assert_eq!(
        kind_for("linux", Some(&image), other, true),
        Some(Kind::AppImage)
    );
    assert_eq!(
        kind_for("linux", Some(&tmp.join("gone")), bin, true),
        Some(Kind::Deb)
    );
    assert_eq!(
        kind_for("linux", None, bin, false),
        None,
        "a /usr/bin copy dpkg doesn't know"
    );
    assert_eq!(
        kind_for("linux", None, other, true),
        None,
        "built from source"
    );
    assert_eq!(kind_for("freebsd", None, other, false), None);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn appimage_is_ours_only_from_inside_its_mount() {
    let tmp = tmp_dir("own-appimage");
    let mount = tmp.join(".mount_ClipCrXYZ");
    std::fs::create_dir_all(mount.join("usr/bin")).unwrap();
    let inside = mount.join("usr/bin/clipcraft");
    std::fs::write(&inside, b"x").unwrap();
    let image = tmp.join("ClipCraft.AppImage");
    let ours = |exe: &Path, appdir: Option<&Path>| {
        own_appimage_from(Some(image.clone()), appdir.map(Path::to_path_buf), exe)
    };
    assert_eq!(ours(&inside, Some(&mount)), Some(image.clone()));
    // Started from another application's AppImage: its variables are inherited.
    let other_mount = tmp.join(".mount_TerminXYZ");
    std::fs::create_dir_all(&other_mount).unwrap();
    let deb = Path::new("/usr/bin/clipcraft");
    assert_eq!(ours(deb, Some(&other_mount)), None, ".deb copy");
    assert_eq!(ours(&inside, Some(&other_mount)), None, "another mount");
    assert_eq!(ours(&inside, None), None, "$APPDIR missing");
    assert_eq!(ours(&inside, Some(Path::new("relative"))), None);
    assert_eq!(ours(&mount, Some(&mount)), None, "the mount itself");
    // A sibling folder whose name only starts the same is not inside.
    let sibling = tmp.join(".mount_ClipCrXYZ2/clipcraft");
    assert_eq!(ours(&sibling, Some(&mount)), None);
    assert_eq!(own_appimage_from(None, Some(mount.clone()), &inside), None);
    assert_eq!(
        own_appimage_from(Some(PathBuf::new()), Some(mount.clone()), &inside),
        None
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

const SUM_A: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

#[test]
fn phases_move_one_way_at_a_time() {
    let shared: Shared = Default::default();
    assert!(!shared.lock_or_recover().phase.busy());
    let flag = begin(&shared, "0.8.0").expect("starts");
    assert!(begin(&shared, "0.8.0").is_none(), "one download at a time");
    cancel(&shared);
    assert!(
        flag.load(Ordering::Relaxed),
        "Cancel reaches the running download"
    );
    // A finished (or failed, or cancelled) download can start again, with a fresh flag.
    for end in [
        Phase::Cancelled {
            version: "0.8.0".into(),
        },
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::Offline,
        },
        Phase::Ready {
            version: "0.8.0".into(),
            prepared: Prepared::RunInstaller { file: "x".into() },
        },
    ] {
        set(&shared, end);
        let again = begin(&shared, "0.8.0").expect("again");
        assert!(!again.load(Ordering::Relaxed));
    }
    // Cancel outside a download changes nothing.
    set(
        &shared,
        Phase::Verifying {
            version: "0.8.0".into(),
        },
    );
    let flag = shared.lock_or_recover().cancel.clone();
    cancel(&shared);
    assert!(!flag.load(Ordering::Relaxed));
    // Restart only from Ready, and only for an update that restarts.
    let fake = Fake::default();
    assert!(hand_off(&shared, &fake).is_err());
    set(
        &shared,
        Phase::Ready {
            version: "0.8.0".into(),
            prepared: Prepared::OpenFile {
                file: "x.deb".into(),
                why: Manual::Deb,
            },
        },
    );
    assert!(
        hand_off(&shared, &fake).is_err(),
        "a .deb is opened, not restarted into"
    );
    assert_eq!(fake.handed.load(Ordering::Relaxed), 0);
    let ready = Prepared::SwapAppImage {
        current: "a".into(),
        staged: ".a.update".into(),
    };
    set(
        &shared,
        Phase::Ready {
            version: "0.8.0".into(),
            prepared: ready.clone(),
        },
    );
    assert!(hand_off(&shared, &fake).is_ok());
    assert_eq!(
        shared.lock_or_recover().phase,
        Phase::Restarting {
            version: "0.8.0".into()
        }
    );
    assert!(shared.lock_or_recover().phase.busy());
    // A helper that won't start: the staged copy goes, and the phase says why.
    let broken = Fake {
        fail_hand_off: true,
        ..Fake::default()
    };
    set(
        &shared,
        Phase::Ready {
            version: "0.8.0".into(),
            prepared: ready.clone(),
        },
    );
    assert_eq!(hand_off(&shared, &broken), Err(Error::Start("no".into())));
    assert_eq!(broken.discarded.load(Ordering::Relaxed), 1);
    assert!(matches!(
        shared.lock_or_recover().phase,
        Phase::Failed { .. }
    ));
    // Quitting without restarting removes the staged copy; while restarting it stays.
    let fake = Fake::default();
    set(
        &shared,
        Phase::Ready {
            version: "0.8.0".into(),
            prepared: ready,
        },
    );
    forget_unused(&shared, &fake);
    assert_eq!(fake.discarded.load(Ordering::Relaxed), 1);
    set(
        &shared,
        Phase::Restarting {
            version: "0.8.0".into(),
        },
    );
    forget_unused(&shared, &fake);
    assert_eq!(fake.discarded.load(Ordering::Relaxed), 1);
}

#[test]
fn mac_bundle_and_helper_pieces() {
    assert_eq!(
        app_bundle_of(Path::new(
            "/Applications/ClipCraft.app/Contents/MacOS/clipcraft"
        )),
        Some(PathBuf::from("/Applications/ClipCraft.app"))
    );
    assert_eq!(
        app_bundle_of(Path::new("/Users/me/clipcraft/target/release/clipcraft")),
        None
    );
    assert_eq!(
        app_bundle_of(Path::new("/x/Contents/MacOS/clipcraft")),
        None
    );
    assert_eq!(
        staged_path(Path::new("/Applications/ClipCraft.app")),
        PathBuf::from("/Applications/.ClipCraft.app.update")
    );
    assert_eq!(
        backup_path(Path::new("/home/me/Apps/ClipCraft.AppImage")),
        PathBuf::from("/home/me/Apps/.ClipCraft.AppImage.previous")
    );
    // The helper takes the paths as arguments and puts the old copy back when the swap fails.
    let s = helper_script(launch_line(true));
    assert!(!s.contains("$0"), "never a script file to remove (sh -c)");
    assert!(s.contains(r#"pid="$1"; current="$2"; staged="$3"; backup="$4""#));
    assert!(s.contains(r#"mv "$backup" "$current""#));
    assert!(s.contains(r#"open "$current""#));
    assert!(!s.contains("/Applications"));
    assert!(helper_script(launch_line(false)).contains(r#"nohup "$current""#));
    // Info.plist checks: identifier and version.
    let tmp = tmp_dir("bundle");
    let app = tmp.join("ClipCraft.app");
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::write(app.join("Contents/MacOS/clipcraft"), b"bin").unwrap();
    let info = |id: &str, v: &str| {
        let mut d = plist::Dictionary::new();
        d.insert("CFBundleIdentifier".into(), id.into());
        d.insert("CFBundleShortVersionString".into(), v.into());
        plist::Value::Dictionary(d)
            .to_file_xml(app.join("Contents/Info.plist"))
            .unwrap();
    };
    info(BUNDLE_ID, "0.8.0");
    assert_eq!(check_bundle(&app, "0.8.0"), Ok(BUNDLE_ID));
    assert!(check_bundle(&app, "0.9.0").is_err(), "another version");
    info(NEW_BUNDLE_ID, "0.8.0");
    assert_eq!(
        check_bundle(&app, "0.8.0"),
        Ok(NEW_BUNDLE_ID),
        "the publisher's identifier"
    );
    info("com.example.other", "0.8.0");
    assert!(check_bundle(&app, "0.8.0").is_err(), "another app");
    assert!(writable(&tmp));
    assert!(!writable(&tmp.join("missing")));
    let _ = std::fs::remove_dir_all(&tmp);
}

/// The real helper swaps two folders after the "app" quits, and starts the new one; when
/// the staged copy can't be moved in, the old one is put back. Runs `/bin/sh` on temporary
/// folders only.
#[cfg(unix)]
#[test]
fn the_helper_swaps_and_puts_back() {
    let tmp = tmp_dir("helper");
    let current = tmp.join("ClipCraft.app");
    let staged = staged_path(&current);
    let backup = backup_path(&current);
    std::fs::create_dir_all(&current).unwrap();
    std::fs::write(current.join("v"), "old").unwrap();
    std::fs::create_dir_all(&staged).unwrap();
    std::fs::write(staged.join("v"), "new").unwrap();
    let launched = tmp.join("launched");
    // As `start_helper` runs it: `/bin/sh -c <script> clipcraft-update <args>`.
    let helper = |script: &str, staged: &Path, quiet: bool| {
        std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(script)
            .arg("clipcraft-update")
            .arg(pid_of_ended().to_string())
            .arg(&current)
            .arg(staged)
            .arg(&backup)
            .stderr(if quiet {
                std::process::Stdio::null()
            } else {
                std::process::Stdio::inherit()
            })
            .status()
            .unwrap()
    };
    let st = helper(
        &helper_script(&format!("echo \"$current\" > '{}'", launched.display())),
        &staged,
        false,
    );
    assert!(st.success());
    assert_eq!(std::fs::read_to_string(current.join("v")).unwrap(), "new");
    assert!(!staged.exists() && !backup.exists());
    assert_eq!(
        std::fs::read_to_string(&launched).unwrap().trim(),
        current.display().to_string()
    );
    // No staged copy (it was discarded): nothing moves, the current copy starts.
    let st = helper(&helper_script("true"), &staged, false);
    assert!(st.success());
    assert_eq!(std::fs::read_to_string(current.join("v")).unwrap(), "new");
    // The staged copy can't be moved in (it sits in a folder that can't be written, so
    // `mv` can't take it out): the old copy is put back. Root can move it anyway, so this
    // part is skipped as root (the Linux check in Docker).
    let root = std::process::Command::new("id")
        .arg("-u")
        .output()
        .map(|o| o.stdout.starts_with(b"0\n"))
        .unwrap_or(true);
    if !root {
        use std::os::unix::fs::PermissionsExt;
        let locked = tmp.join("locked");
        let stuck = locked.join("ClipCraft.app");
        std::fs::create_dir_all(&stuck).unwrap();
        std::fs::write(stuck.join("v"), "newer").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        let st = helper(&helper_script("true"), &stuck, true);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(st.success());
        assert_eq!(
            std::fs::read_to_string(current.join("v")).unwrap(),
            "new",
            "put back"
        );
        assert!(!backup.exists());
        assert!(stuck.exists(), "the stuck copy stays where it was");
        // A leftover backup that can't be removed (its folder is locked): no swap at all,
        // the current copy stays where it is (mv would otherwise move it inside).
        let keep = backup.join("inner");
        std::fs::create_dir_all(keep.join("x")).unwrap();
        std::fs::set_permissions(&keep, std::fs::Permissions::from_mode(0o555)).unwrap();
        let st = helper(&helper_script("true"), &staged_again(&staged), true);
        std::fs::set_permissions(&keep, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(st.success());
        assert_eq!(
            std::fs::read_to_string(current.join("v")).unwrap(),
            "new",
            "untouched"
        );
        assert_eq!(
            std::fs::read_to_string(staged.join("v")).unwrap(),
            "newest",
            "the staged copy waits"
        );
        let _ = std::fs::remove_dir_all(&backup);
    }
    let _ = std::fs::remove_dir_all(&tmp);
}

/// A process id that has just ended (it stands in for ClipCraft having quit).
#[cfg(unix)]
fn pid_of_ended() -> u32 {
    let mut p = std::process::Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .spawn()
        .unwrap();
    let pid = p.id();
    p.wait().unwrap();
    pid
}

/// Stage a fresh "newest" copy at `staged` again.
#[cfg(unix)]
fn staged_again(staged: &Path) -> PathBuf {
    std::fs::create_dir_all(staged).unwrap();
    std::fs::write(staged.join("v"), "newest").unwrap();
    staged.to_path_buf()
}

/// The download folder is made fresh, private (0700 on Unix), and never one that is already
/// there (someone else's, on a shared temp folder).
#[test]
fn the_download_folder_is_private_and_new() {
    let tmp = tmp_dir("private");
    let d = tmp.join("dl");
    private_dir(&d).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&d).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }
    assert!(private_dir(&d).is_err(), "already there: refused");
    #[cfg(unix)]
    {
        let link = tmp.join("link");
        std::os::unix::fs::symlink(&d, &link).unwrap();
        assert!(private_dir(&link).is_err(), "a link: refused");
    }
    // Two jobs never share a folder name, and the name isn't just the version.
    let r = Release {
        version: "0.8.0".into(),
        url: String::new(),
        notes: String::new(),
        assets: Vec::new(),
    };
    let t = Target {
        kind: Kind::NsisSetup,
        arch: Arch::X86_64,
    };
    let a = Job::new(r.clone(), t).dir;
    let b = Job::new(r, t).dir;
    assert_ne!(a, b);
    assert_ne!(a, std::env::temp_dir().join("clipcraft-update-0.8.0"));
    let _ = std::fs::remove_dir_all(&tmp);
}

// ---------------------------------------------------------------- signatures

/// Test keys, made for this test run (never the real ones, which are not in the repo).
/// Ed25519, like the built-in release keys: minisign 0.11 makes post-quantum SLH-DSA keys by
/// default.
static TEST_KEY: LazyLock<minisign::KeyPair> = LazyLock::new(|| {
    minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap()
});
static OTHER_KEY: LazyLock<minisign::KeyPair> = LazyLock::new(|| {
    minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap()
});

const SIG_PATH: &str = "/dl/SHA256SUMS.txt.minisig";

fn public_key(key: &minisign::KeyPair) -> String {
    key.pk.to_base64()
}

/// `data` signed with `key` as `minisign -S -t <trusted>` would.
fn test_sign(key: &minisign::KeyPair, data: &[u8], trusted: &str) -> String {
    minisign::sign(
        Some(&key.pk),
        &key.sk,
        std::io::Cursor::new(data),
        Some(trusted),
        Some("signature from a test key"),
    )
    .unwrap()
    .into_string()
}

/// The trusted comment the release workflow writes.
fn comment(file: &str, version: &str) -> String {
    format!("timestamp:1764633600 file:{file} version:{version}")
}

// ---------------------------------------------------------------- the pipeline

fn local() -> Net {
    Net {
        local_http: true,
        connect: Duration::from_secs(5),
        per_read: Duration::from_secs(2),
        total: Duration::from_secs(20),
    }
}

fn tmp_dir(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!(
        "clipcraft-install-test-{}-{tag}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A fake installer: records what it was asked, never touches the system.
#[derive(Default)]
struct Fake {
    prepared: AtomicUsize,
    handed: AtomicUsize,
    discarded: AtomicUsize,
    fail_prepare: bool,
    fail_hand_off: bool,
    manual: bool,
}

impl Installer for Fake {
    fn prepare(&self, kind: Kind, file: &Path, _version: &str) -> Result<Prepared, Error> {
        self.prepared.fetch_add(1, Ordering::Relaxed);
        assert!(
            file.is_file(),
            "only a verified, finished file is handed on"
        );
        if self.fail_prepare {
            return Err(Error::Prepare("mount failed".into()));
        }
        Ok(if self.manual || kind == Kind::Deb {
            Prepared::OpenFile {
                file: file.to_path_buf(),
                why: Manual::Deb,
            }
        } else {
            Prepared::RunInstaller {
                file: file.to_path_buf(),
            }
        })
    }
    fn hand_off(&self, _p: &Prepared) -> Result<(), Error> {
        self.handed.fetch_add(1, Ordering::Relaxed);
        if self.fail_hand_off {
            Err(Error::Start("no".into()))
        } else {
            Ok(())
        }
    }
    fn open_file(&self, _file: &Path) -> bool {
        true
    }
    fn discard(&self, _p: &Prepared) {
        self.discarded.fetch_add(1, Ordering::Relaxed);
    }
}

/// A fake GitHub on 127.0.0.1: answers each path from `routes` (status line, headers, body),
/// as many requests as come. `{base}` in a header is replaced by the server's address.
///
/// A route for `/dl/SHA256SUMS.txt` without one for its `.minisig` gets a valid signature
/// from the test key ([`test_sign`], version 0.8.0), as every release has.
fn fake_server(mut routes: Vec<(&'static str, String, Vec<u8>)>) -> String {
    let sums = routes
        .iter()
        .find(|(p, _, _)| *p == "/dl/SHA256SUMS.txt")
        .map(|(_, _, body)| body.clone());
    if let Some(sums) = sums
        && !routes.iter().any(|(p, _, _)| *p == SIG_PATH)
    {
        let sig = test_sign(&TEST_KEY, &sums, &comment("SHA256SUMS.txt", "0.8.0"));
        routes.push((SIG_PATH, "200 OK".into(), sig.into_bytes()));
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let b2 = base.clone();
    std::thread::spawn(move || {
        for sock in listener.incoming() {
            let Ok(mut sock) = sock else { return };
            let routes = routes.clone();
            let base = b2.clone();
            std::thread::spawn(move || {
                let mut head = Vec::new();
                let mut buf = [0u8; 1024];
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    match sock.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => head.extend_from_slice(&buf[..n]),
                    }
                }
                let head = String::from_utf8_lossy(&head).into_owned();
                let path = head.split_whitespace().nth(1).unwrap_or("").to_string();
                let Some((_, status_headers, body)) = routes.iter().find(|(p, _, _)| *p == path)
                else {
                    let _ = sock.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    return;
                };
                let sh = status_headers.replace("{base}", &base);
                if sh == "SLOW" {
                    // Half the body, then silence.
                    let _ = sock.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    );
                    let _ = sock.write_all(&body[..body.len() / 2]);
                    std::thread::sleep(Duration::from_secs(4));
                    return;
                }
                let mut resp = format!(
                    "HTTP/1.1 {sh}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .into_bytes();
                resp.extend_from_slice(body);
                // Big bodies in chunks, so Cancel can land in between.
                for chunk in resp.chunks(16 * 1024) {
                    if sock.write_all(chunk).is_err() {
                        return;
                    }
                }
            });
        }
    });
    base
}

fn to_hex(sum: &[u8; 32]) -> String {
    sum.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    let mut s = [0u8; 32];
    s.copy_from_slice(&h.finalize());
    to_hex(&s)
}

/// A release on `base` with the installer `name` (`size` as published) and SHA256SUMS.txt.
fn job(base: &str, dir: &Path, name: &str, size: u64, kind: Kind) -> Job {
    Job {
        release: Release {
            version: "0.8.0".into(),
            url: String::new(),
            notes: String::new(),
            assets: vec![
                Asset {
                    name: name.into(),
                    url: format!("{base}/dl/{name}"),
                    size,
                },
                Asset {
                    name: "SHA256SUMS.txt".into(),
                    url: format!("{base}/dl/SHA256SUMS.txt"),
                    size: 0,
                },
                Asset {
                    name: "SHA256SUMS.txt.minisig".into(),
                    url: format!("{base}{SIG_PATH}"),
                    size: 0,
                },
            ],
        },
        target: Target {
            kind,
            arch: Arch::X86_64,
        },
        dir: dir.to_path_buf(),
        net: local(),
        keys: vec![public_key(&TEST_KEY)],
    }
}

fn run_job(job: &Job, fake: &Fake) -> Phase {
    let shared: Shared = Default::default();
    let cancel = begin(&shared, "0.8.0").unwrap();
    run(job, fake, &shared, &cancel, &|| {});
    shared.lock_or_recover().phase.clone()
}

const SETUP: &str = "ClipCraft_0.8.0_x64-setup.exe";

#[test]
fn downloads_verifies_and_prepares() {
    let payload: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let sums = format!("{}  {SETUP}\n{SUM_A}  other.dmg\n", sha(&payload));
    let base = fake_server(vec![
        // GitHub's redirect from the release link to its asset host.
        (
            "/dl/ClipCraft_0.8.0_x64-setup.exe",
            "302 Found\r\nLocation: {base}/asset/1".into(),
            vec![],
        ),
        ("/asset/1", "200 OK".into(), payload.clone()),
        ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
    ]);
    let dir = tmp_dir("ok");
    let fake = Fake::default();
    let phase = run_job(
        &job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup),
        &fake,
    );
    let Phase::Ready {
        version,
        prepared: Prepared::RunInstaller { file },
    } = phase
    else {
        panic!("{phase:?}")
    };
    assert_eq!(version, "0.8.0");
    assert_eq!(file, dir.join(SETUP));
    assert_eq!(
        std::fs::read(&file).unwrap(),
        payload,
        "the verified file is kept for the installer"
    );
    assert!(!dir.join(format!("{SETUP}.part")).exists());
    assert_eq!(fake.prepared.load(Ordering::Relaxed), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_mismatch_is_deleted_and_never_installed() {
    let payload = b"pretend installer".to_vec();
    let sums = format!("{SUM_A}  {SETUP}\n");
    let base = fake_server(vec![
        (
            "/dl/ClipCraft_0.8.0_x64-setup.exe",
            "200 OK".into(),
            payload.clone(),
        ),
        ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
    ]);
    let dir = tmp_dir("mismatch");
    let fake = Fake::default();
    let phase = run_job(
        &job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup),
        &fake,
    );
    assert_eq!(
        phase,
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::Mismatch
        }
    );
    assert_eq!(fake.prepared.load(Ordering::Relaxed), 0, "never handed on");
    assert!(!dir.exists(), "the download is gone");
}

#[test]
fn no_checksum_no_download() {
    // The sums file lists other files only: the installer is never even requested (the
    // fake server doesn't know its path, so asking would end in 404, not NoChecksum).
    let base = fake_server(vec![(
        "/dl/SHA256SUMS.txt",
        "200 OK".into(),
        format!("{SUM_A}  other.dmg\n").into_bytes(),
    )]);
    let dir = tmp_dir("nosum");
    let fake = Fake::default();
    let phase = run_job(&job(&base, &dir, SETUP, 10, Kind::NsisSetup), &fake);
    assert_eq!(
        phase,
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::NoChecksum
        }
    );
    assert!(!dir.exists());
    // No SHA256SUMS.txt in the release at all.
    let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    j.release.assets.truncate(1);
    assert_eq!(
        run_job(&j, &fake),
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::NoChecksum
        }
    );
    // The sums file is missing on the server (404).
    let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    j.release.assets[1].url = format!("{base}/dl/gone.txt");
    assert_eq!(
        run_job(&j, &fake),
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::Refused(404)
        }
    );
    // No installer for this system.
    let j = job(&base, &dir, SETUP, 10, Kind::AppImage);
    assert_eq!(
        run_job(&j, &fake),
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::NoAsset
        }
    );
    // Conflicting sums.
    let base = fake_server(vec![(
        "/dl/SHA256SUMS.txt",
        "200 OK".into(),
        format!("{SUM_A}  {SETUP}\n{}  {SETUP}\n", SUM_A.replace('9', "8")).into_bytes(),
    )]);
    let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    assert_eq!(
        run_job(&j, &fake),
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::BadSums
        }
    );
    // The checksums of another release (another tag folder): refused before any download.
    let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    j.release.assets[1].url = format!("{base}/other/SHA256SUMS.txt");
    assert_eq!(
        run_job(&j, &fake),
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::BadHost
        }
    );
    // A link that isn't a release download (say, an edited settings.json): refused.
    let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    j.release.assets[0].url = format!("https://github.com/someone/else/raw/main/{SETUP}");
    assert_eq!(
        run_job(&j, &fake),
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::BadHost
        }
    );
    assert_eq!(fake.prepared.load(Ordering::Relaxed), 0);
}

/// Checksums without a valid signature by a built-in key are never read, and the installer
/// is never requested (the fake server doesn't know its path: asking would end in 404).
#[test]
fn unsigned_checksums_no_download() {
    let sums = format!("{SUM_A}  {SETUP}\n").into_bytes();
    let failed = |error| Phase::Failed {
        version: "0.8.0".into(),
        error,
    };
    let fake = Fake::default();
    let dir = tmp_dir("unsigned");
    let serve = |sig: Option<String>| {
        let mut routes = vec![("/dl/SHA256SUMS.txt", "200 OK".into(), sums.clone())];
        routes.push(match sig {
            Some(sig) => (SIG_PATH, "200 OK".into(), sig.into_bytes()),
            // Listed in the release, but gone from the server.
            None => (SIG_PATH, "404 Not Found".into(), vec![]),
        });
        fake_server(routes)
    };
    // The release lists no signature.
    let base = serve(None);
    let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    j.release.assets.truncate(2);
    assert_eq!(run_job(&j, &fake), failed(Error::Unsigned));
    // It lists one, but it isn't there.
    let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    assert_eq!(run_job(&j, &fake), failed(Error::Unsigned));
    // Signed by a key the app doesn't know.
    let other = test_sign(&OTHER_KEY, &sums, &comment("SHA256SUMS.txt", "0.8.0"));
    let base = serve(Some(other));
    let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    assert_eq!(
        run_job(&j, &fake),
        failed(Error::BadSignature(SigError::UnknownKey))
    );
    // Signed for another version (an older release's file and signature, reused).
    let old = test_sign(&TEST_KEY, &sums, &comment("SHA256SUMS.txt", "0.7.0"));
    let base = serve(Some(old));
    let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    assert_eq!(
        run_job(&j, &fake),
        failed(Error::BadSignature(SigError::WrongVersion))
    );
    // A good signature of other checksums.
    let elsewhere = test_sign(
        &TEST_KEY,
        format!("{SUM_A}  other.dmg\n").as_bytes(),
        &comment("SHA256SUMS.txt", "0.8.0"),
    );
    let base = serve(Some(elsewhere));
    let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    assert_eq!(
        run_job(&j, &fake),
        failed(Error::BadSignature(SigError::Invalid))
    );
    // Garbage.
    let base = serve(Some("not a signature".into()));
    let j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    assert_eq!(
        run_job(&j, &fake),
        failed(Error::BadSignature(SigError::Unreadable))
    );
    // The signature from another release's folder: refused before any download.
    let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    j.release.assets[2].url = format!("{base}/other{SIG_PATH}");
    assert_eq!(run_job(&j, &fake), failed(Error::BadHost));
    // The real keys don't know the test key.
    let base = serve(Some(test_sign(
        &TEST_KEY,
        &sums,
        &comment("SHA256SUMS.txt", "0.8.0"),
    )));
    let mut j = job(&base, &dir, SETUP, 10, Kind::NsisSetup);
    j.keys = SIGNING_KEYS.iter().map(ToString::to_string).collect();
    assert_eq!(
        run_job(&j, &fake),
        failed(Error::BadSignature(SigError::UnknownKey))
    );
    assert_eq!(fake.prepared.load(Ordering::Relaxed), 0);
    assert!(!dir.exists());
}

#[test]
fn wrong_sizes_and_hosts_are_refused() {
    let payload = vec![7u8; 5000];
    let sums = format!("{}  {SETUP}\n", sha(&payload));
    let base = fake_server(vec![
        (
            "/dl/ClipCraft_0.8.0_x64-setup.exe",
            "200 OK".into(),
            payload.clone(),
        ),
        (
            "/dl/SHA256SUMS.txt",
            "200 OK".into(),
            sums.clone().into_bytes(),
        ),
    ]);
    let fake = Fake::default();
    let dir = tmp_dir("size");
    // The release says another size.
    let phase = run_job(&job(&base, &dir, SETUP, 4000, Kind::NsisSetup), &fake);
    assert_eq!(
        phase,
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::WrongSize
        }
    );
    assert!(!dir.exists());
    // Bigger than the limit.
    let phase = run_job(
        &job(&base, &dir, SETUP, MAX_INSTALLER + 1, Kind::NsisSetup),
        &fake,
    );
    assert_eq!(
        phase,
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::WrongSize
        }
    );
    // A redirect away from the allowed hosts.
    let base = fake_server(vec![
        (
            "/dl/ClipCraft_0.8.0_x64-setup.exe",
            "302 Found\r\nLocation: http://localhost:1/evil".into(),
            vec![],
        ),
        (
            "/dl/SHA256SUMS.txt",
            "200 OK".into(),
            sums.clone().into_bytes(),
        ),
    ]);
    let phase = run_job(&job(&base, &dir, SETUP, 5000, Kind::NsisSetup), &fake);
    assert_eq!(
        phase,
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::BadHost
        }
    );
    // A redirect loop.
    let base = fake_server(vec![
        (
            "/dl/ClipCraft_0.8.0_x64-setup.exe",
            "302 Found\r\nLocation: {base}/dl/ClipCraft_0.8.0_x64-setup.exe".into(),
            vec![],
        ),
        ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
    ]);
    let phase = run_job(&job(&base, &dir, SETUP, 5000, Kind::NsisSetup), &fake);
    assert_eq!(
        phase,
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::BadHost
        }
    );
    // The real network rules refuse the fake server's plain http outright.
    let mut j = job(&base, &dir, SETUP, 5000, Kind::NsisSetup);
    j.net = Net::REAL;
    assert_eq!(
        run_job(&j, &fake),
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::BadHost
        }
    );
    assert_eq!(fake.prepared.load(Ordering::Relaxed), 0);
    assert!(!dir.exists());
}

#[test]
fn a_stalled_download_times_out_and_cleans_up() {
    let payload = vec![1u8; 100_000];
    let sums = format!("{}  {SETUP}\n", sha(&payload));
    let base = fake_server(vec![
        (
            "/dl/ClipCraft_0.8.0_x64-setup.exe",
            "SLOW".into(),
            payload.clone(),
        ),
        ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
    ]);
    let dir = tmp_dir("slow");
    let mut j = job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup);
    j.net.per_read = Duration::from_millis(300);
    let fake = Fake::default();
    let started = std::time::Instant::now();
    let phase = run_job(&j, &fake);
    assert!(
        matches!(
            &phase,
            Phase::Failed {
                error: Error::Timeout | Error::Offline,
                ..
            }
        ),
        "{phase:?}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(3),
        "{:?}",
        started.elapsed()
    );
    assert!(!dir.exists(), "the partial file is gone");
}

#[test]
fn cancel_stops_and_deletes_the_partial_file() {
    let payload = vec![3u8; 4 * 1024 * 1024];
    let sums = format!("{}  {SETUP}\n", sha(&payload));
    let base = fake_server(vec![
        (
            "/dl/ClipCraft_0.8.0_x64-setup.exe",
            "200 OK".into(),
            payload.clone(),
        ),
        ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
    ]);
    let dir = tmp_dir("cancel");
    let j = job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup);
    let shared: Shared = Default::default();
    let flag = begin(&shared, "0.8.0").unwrap();
    // Press Cancel once the first progress arrives.
    let s2 = shared.clone();
    let seen = Arc::new(AtomicBool::new(false));
    let seen2 = seen.clone();
    let part = dir.join(format!("{SETUP}.part"));
    let notify = move || {
        let phase = s2.lock_or_recover().phase.clone();
        if let Phase::Downloading { received, .. } = phase
            && received > 0
        {
            seen2.store(true, Ordering::Relaxed);
            cancel(&s2);
        }
    };
    let fake = Fake::default();
    run(&j, &fake, &shared, &flag, &notify);
    assert!(seen.load(Ordering::Relaxed), "it was downloading");
    assert_eq!(
        shared.lock_or_recover().phase,
        Phase::Cancelled {
            version: "0.8.0".into()
        }
    );
    assert!(!part.exists() && !dir.exists(), "nothing left behind");
    assert_eq!(fake.prepared.load(Ordering::Relaxed), 0);
}

#[test]
fn a_failed_preparation_leaves_nothing() {
    let payload = b"setup".to_vec();
    let sums = format!("{}  {SETUP}\n", sha(&payload));
    let base = fake_server(vec![
        (
            "/dl/ClipCraft_0.8.0_x64-setup.exe",
            "200 OK".into(),
            payload.clone(),
        ),
        ("/dl/SHA256SUMS.txt", "200 OK".into(), sums.into_bytes()),
    ]);
    let dir = tmp_dir("prep");
    let fake = Fake {
        fail_prepare: true,
        ..Fake::default()
    };
    let phase = run_job(
        &job(&base, &dir, SETUP, payload.len() as u64, Kind::NsisSetup),
        &fake,
    );
    assert_eq!(
        phase,
        Phase::Failed {
            version: "0.8.0".into(),
            error: Error::Prepare("mount failed".into())
        }
    );
    assert!(!dir.exists());
    // A .deb ends ready to open, not to restart.
    let deb = "clipcraft_0.8.0_amd64.deb";
    let base = fake_server(vec![
        (
            "/dl/clipcraft_0.8.0_amd64.deb",
            "200 OK".into(),
            payload.clone(),
        ),
        (
            "/dl/SHA256SUMS.txt",
            "200 OK".into(),
            format!("{}  {deb}\n", sha(&payload)).into_bytes(),
        ),
    ]);
    let phase = run_job(
        &job(&base, &dir, deb, payload.len() as u64, Kind::Deb),
        &Fake::default(),
    );
    let Phase::Ready { prepared, .. } = phase else {
        panic!("{phase:?}")
    };
    assert!(!prepared.restarts());
    assert_eq!(
        prepared,
        Prepared::OpenFile {
            file: dir.join(deb),
            why: Manual::Deb
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_picture_phases() {
    for k in [
        "downloading",
        "verifying",
        "ready",
        "manual",
        "install-failed",
        "cancelled",
    ] {
        assert!(demo_phase(k).is_some(), "{k}");
    }
    assert!(demo_phase("available").is_none());
    let r = Release {
        version: "0.5.0".into(),
        url: String::new(),
        notes: String::new(),
        assets: demo_assets("0.5.0"),
    };
    for kind in [Kind::Dmg, Kind::NsisSetup, Kind::AppImage, Kind::Deb] {
        assert!(
            installable(
                &r,
                Some(Target {
                    kind,
                    arch: Arch::X86_64
                })
            ),
            "{kind:?}"
        );
    }
}
