//! CI only (#85): do secrets saved by ClipCraft 0.3 (keyring 3.6) still work with keyring 4?
//!
//! Run as four separate processes, in this order, like an old app, the new app and the old app
//! again:
//!
//! - `write3`: keyring 3.6 saves three secrets the way ClipCraft 0.3 did.
//! - `use4`: keyring 4 does what ClipCraft's `Vault::System` does today (apps/clipcraft/src/secrets.rs):
//!   reads all three, changes one, deletes one, saves a new one.
//! - `check3`: keyring 3.6 sees exactly what keyring 4 left (the downgrade case).
//! - `cleanup`: deletes every secret this program may have saved. Always run it.
//! - `count <account>` (Windows only): how many Credential Manager credentials name this
//!   account, in their target or user name, read with `CredEnumerateW` (each one is listed on
//!   stderr). Parsing `cmdkey /list` text would count its header line too.
//!
//! It is one program with both crate versions in it, so macOS sees a single application:
//! Keychain access lists belong to the program that created an item, and a second program
//! would get a password prompt that a CI runner can't answer. (In the real app, both sides are
//! "ClipCraft"; a prompt there comes from its code signature, not from keyring.)
//!
//! It only ever touches the ids below, and refuses to start without
//! `CLIPCRAFT_KEYRING_COMPAT_CI=1`. On macOS it also refuses unless the default keychain is the
//! throwaway one the workflow made: never run it against your own Keychain.

use std::process::ExitCode;

/// ClipCraft's names, as in apps/clipcraft/src/secrets.rs (`SERVICE` and `account`), which the test
/// `secrets::tests::secure_store_names_stay_the_same` pins. The workflow checks they match.
const SERVICE: &str = "ClipCraft";
fn account(id: u64) -> String {
    format!("secret-{id}")
}

/// Ids far above anything a person's ClipCraft hands out, in case this ever runs where real
/// secrets are.
const PLAIN: (u64, &str) = (990_001, "plain ASCII value, saved by keyring 3");
const NON_ASCII: (u64, &str) = (990_002, "não-ASCII: çãé ü ✓ 日本語 🔑 (keyring 3)");
const DOOMED: (u64, &str) = (990_003, "saved by keyring 3, deleted by keyring 4");
const UPDATED: &str = "changed by keyring 4 ✓";
const NEW: (u64, &str) = (990_004, "saved by keyring 4 ✓ ñ");
const ALL: [u64; 4] = [PLAIN.0, NON_ASCII.0, DOOMED.0, NEW.0];

type Res = Result<(), String>;

fn main() -> ExitCode {
    let step = std::env::args().nth(1).unwrap_or_default();
    let run = || -> Res {
        guard()?;
        match step.as_str() {
            "write3" => write3(),
            "use4" => use4(),
            "check3" => check3(),
            "cleanup" => cleanup(),
            "count" => count(&std::env::args().nth(2).unwrap_or_default()),
            _ => Err("usage: keyring-compat write3|use4|check3|cleanup|count <account>".into()),
        }
    };
    match run() {
        Ok(()) => {
            if step != "count" {
                println!("{step}: ok");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{step}: FAILED: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Never against a person's own secure store.
fn guard() -> Res {
    if std::env::var("CLIPCRAFT_KEYRING_COMPAT_CI").as_deref() != Ok("1") {
        return Err("CI only: set CLIPCRAFT_KEYRING_COMPAT_CI=1 (see the file's doc)".into());
    }
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("/usr/bin/security")
            .args(["default-keychain", "-d", "user"])
            .output()
            .map_err(|e| format!("security default-keychain: {e}"))?;
        let default = String::from_utf8_lossy(&out.stdout);
        if !default.contains("clipcraft-compat") {
            return Err(format!(
                "the default keychain is {}, not the workflow's throwaway one",
                default.trim()
            ));
        }
    }
    Ok(())
}

// ---- keyring 3.6, as ClipCraft 0.3 called it ------------------------------------------------

fn entry3(id: u64) -> Result<keyring3::Entry, String> {
    keyring3::Entry::new(SERVICE, &account(id)).map_err(|e| format!("keyring 3 entry {id}: {e}"))
}

fn get3(id: u64) -> Result<Option<String>, String> {
    match entry3(id)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring3::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("keyring 3 get {id}: {e}")),
    }
}

fn write3() -> Res {
    for (id, value) in [PLAIN, NON_ASCII, DOOMED] {
        entry3(id)?
            .set_password(value)
            .map_err(|e| format!("keyring 3 set {id}: {e}"))?;
        expect(
            id,
            get3(id)?,
            Some(value),
            "keyring 3 reads back what it saved",
        )?;
    }
    Ok(())
}

fn check3() -> Res {
    expect(
        PLAIN.0,
        get3(PLAIN.0)?,
        Some(UPDATED),
        "keyring 3 sees keyring 4's change",
    )?;
    expect(
        NON_ASCII.0,
        get3(NON_ASCII.0)?,
        Some(NON_ASCII.1),
        "untouched by keyring 4",
    )?;
    expect(DOOMED.0, get3(DOOMED.0)?, None, "deleted by keyring 4")?;
    expect(
        NEW.0,
        get3(NEW.0)?,
        Some(NEW.1),
        "keyring 3 reads what keyring 4 saved",
    )?;
    Ok(())
}

// ---- keyring 4, as ClipCraft's Vault::System calls it today ---------------------------------

fn entry4(id: u64) -> Result<keyring4::Entry, String> {
    keyring4::Entry::new(SERVICE, &account(id)).map_err(|e| format!("keyring 4 entry {id}: {e}"))
}

/// `Vault::get`, with "not found" told apart.
fn get4(id: u64) -> Result<Option<String>, String> {
    match entry4(id)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring4::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("keyring 4 get {id}: {e}")),
    }
}

/// `Vault::set`.
fn set4(id: u64, value: &str) -> Res {
    entry4(id)?
        .set_password(value)
        .map_err(|e| format!("keyring 4 set {id}: {e}"))
}

/// `Vault::delete`: deleting what isn't there is fine.
fn delete4(id: u64) -> Res {
    match entry4(id)?.delete_credential() {
        Ok(()) | Err(keyring4::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("keyring 4 delete {id}: {e}")),
    }
}

fn use4() -> Res {
    for (id, value) in [PLAIN, NON_ASCII, DOOMED] {
        expect(
            id,
            get4(id)?,
            Some(value),
            "keyring 4 reads what keyring 3 saved",
        )?;
    }
    // Changed in place: one item afterwards, not a second one beside it (the workflow counts).
    set4(PLAIN.0, UPDATED)?;
    expect(
        PLAIN.0,
        get4(PLAIN.0)?,
        Some(UPDATED),
        "keyring 4 changes it",
    )?;
    delete4(DOOMED.0)?;
    expect(DOOMED.0, get4(DOOMED.0)?, None, "keyring 4 deletes it")?;
    delete4(DOOMED.0)?; // again: still fine
    set4(NEW.0, NEW.1)?;
    expect(
        NEW.0,
        get4(NEW.0)?,
        Some(NEW.1),
        "keyring 4 reads back what it saved",
    )?;
    Ok(())
}

fn cleanup() -> Res {
    let mut failed = Vec::new();
    for id in ALL {
        if let Err(e) = delete4(id) {
            failed.push(e);
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(failed.join("; "))
    }
}

fn expect(id: u64, got: Option<String>, want: Option<&str>, what: &str) -> Res {
    if got.as_deref() == want {
        println!("  {}: {what}: ok", account(id));
        Ok(())
    } else {
        Err(format!(
            "{}: {what}: got {got:?}, expected {want:?}",
            account(id)
        ))
    }
}

// ---- what the Windows store itself holds ----------------------------------------------------

/// Prints on stdout how many credentials of the runner account name `acct` (case-insensitive,
/// in the target or the user name), and lists each one on stderr.
#[cfg(windows)]
fn count(acct: &str) -> Res {
    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
    use windows_sys::Win32::Security::Credentials::{CREDENTIALW, CredEnumerateW, CredFree};

    fn wide(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        // SAFETY: Credential Manager strings are NUL-terminated UTF-16.
        unsafe {
            let len = (0..).take_while(|&i| *p.add(i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
        }
    }

    if !acct.starts_with("secret-9900") {
        return Err(format!("count: not one of this program's accounts: {acct:?}"));
    }
    let want = acct.to_lowercase();
    let mut n: u32 = 0;
    let mut creds: *mut *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: a null filter enumerates all of the user's credentials; freed below.
    if unsafe { CredEnumerateW(std::ptr::null(), 0, &mut n, &mut creds) } == 0 {
        let err = unsafe { GetLastError() };
        if err == ERROR_NOT_FOUND {
            println!("0");
            return Ok(());
        }
        return Err(format!("CredEnumerateW failed: error {err}"));
    }
    let mut found = 0;
    for i in 0..n as usize {
        // SAFETY: `creds` holds `n` valid pointers until CredFree.
        let c = unsafe { &**creds.add(i) };
        let (target, user) = (wide(c.TargetName), wide(c.UserName));
        if target.to_lowercase().contains(&want) || user.to_lowercase().contains(&want) {
            found += 1;
            eprintln!(
                "    credential: target={target:?} user={user:?} type={} persist={}",
                c.Type, c.Persist
            );
        }
    }
    // SAFETY: the buffer CredEnumerateW returned, freed once.
    unsafe { CredFree(creds as *const _) };
    println!("{found}");
    Ok(())
}

#[cfg(not(windows))]
fn count(_acct: &str) -> Res {
    Err("count: Windows only (run.sh asks the store's own tool elsewhere)".into())
}
