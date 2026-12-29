//! Which of the gallery's apps are on this computer (#370). The only question asked of the
//! system is whether a path exists: no folder is listed, no file is read, no program is
//! started. What to look for is each entry's `detect` list (`ai_apps.rs`); where to look is an
//! [`Env`], so the tests stand temporary folders in for `/Applications` and the `PATH`.
//!
//! A program is looked up in every folder of the `PATH` and then in the usual places an
//! installer puts one. A window app is started from Finder or the Start menu with a short
//! `PATH` (`/usr/bin:/bin:…`), so the `PATH` alone would miss `~/.local/bin/claude`.

#![cfg_attr(
    feature = "app-store",
    allow(
        dead_code,
        reason = "the store edition serves no control channel and shows no AI tools (#475)"
    )
)]

use crate::ai_apps::{App, Command, Os, What, link_scheme};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Where to look.
pub(crate) struct Env {
    pub os: Os,
    pub home: Option<PathBuf>,
    /// The folders of the `PATH`, in order.
    pub path: Vec<PathBuf>,
    /// The usual places for a program, after the `PATH`.
    pub usual: Vec<PathBuf>,
    /// Where `<name>.app` bundles are (macOS).
    pub apps: Vec<PathBuf>,
    /// Windows folders by name (`APPDATA`, `LOCALAPPDATA`, `ProgramFiles`, `USERPROFILE`).
    pub vars: Vec<(String, PathBuf)>,
}

/// The usual folders for a program, after the `PATH`, in order. Not listed or read: each is
/// only joined with a program's name and asked whether it exists.
fn usual_folders(os: Os, home: Option<&Path>, vars: &[(String, PathBuf)]) -> Vec<PathBuf> {
    let var = |name: &str| {
        vars.iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
    };
    let mut out = Vec::new();
    match os {
        Os::Windows => {
            if let Some(p) = var("USERPROFILE").or_else(|| home.map(Path::to_path_buf)) {
                out.push(p.join(".local").join("bin"));
            }
            if let Some(p) = var("APPDATA") {
                out.push(p.join("npm"));
            }
            if let Some(p) = var("LOCALAPPDATA") {
                out.push(p.join("Microsoft").join("WinGet").join("Links"));
            }
        }
        Os::Mac | Os::Linux => {
            if let Some(h) = home {
                out.push(h.join(".local/bin"));
            }
            if os == Os::Mac {
                out.push(PathBuf::from("/opt/homebrew/bin"));
            }
            out.push(PathBuf::from("/usr/local/bin"));
            if let Some(h) = home {
                for rel in ["bin", ".npm-global/bin", ".bun/bin", ".volta/bin"] {
                    out.push(h.join(rel));
                }
            }
            if os == Os::Linux {
                out.push(PathBuf::from("/snap/bin"));
            }
        }
    }
    out
}

impl Env {
    /// This computer.
    pub(crate) fn real() -> Env {
        let os = Os::current();
        let home = dirs::home_dir();
        let vars: Vec<(String, PathBuf)> = [
            ("USERPROFILE", std::env::var_os("USERPROFILE")),
            ("APPDATA", std::env::var_os("APPDATA")),
            ("LOCALAPPDATA", std::env::var_os("LOCALAPPDATA")),
            ("ProgramFiles", std::env::var_os("ProgramFiles")),
        ]
        .into_iter()
        .filter_map(|(n, v)| v.map(|v| (n.to_string(), PathBuf::from(v))))
        .collect();
        let path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        let mut apps = Vec::new();
        if os == Os::Mac {
            apps.push(PathBuf::from("/Applications"));
            if let Some(h) = &home {
                apps.push(h.join("Applications"));
            }
        }
        let usual = usual_folders(os, home.as_deref(), &vars);
        Env {
            os,
            home,
            path,
            usual,
            apps,
            vars,
        }
    }

    /// The `PATH` a program ClipCraft starts gets: ClipCraft's own, then the usual folders, so
    /// a program installed with npm finds `node` next to it.
    pub(crate) fn child_path(&self) -> Option<OsString> {
        std::env::join_paths(self.lookup_dirs()).ok()
    }

    /// Every folder a program is looked for in, once each and in order. A relative folder (an
    /// empty `PATH` entry means "here") is never looked in.
    fn lookup_dirs(&self) -> Vec<&Path> {
        let mut seen: Vec<&Path> = Vec::new();
        for d in self.path.iter().chain(&self.usual) {
            if d.is_absolute() && !seen.contains(&d.as_path()) {
                seen.push(d);
            }
        }
        seen
    }
}

/// A program that was found.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ProgramFound {
    pub path: PathBuf,
    /// ClipCraft can start it as a real program. False for a Windows `.cmd` or `.bat` script,
    /// which would need `cmd.exe`.
    pub runnable: bool,
}

/// An app that was found: where, and whether only by a sign it leaves behind.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Found {
    pub path: PathBuf,
    pub weak: bool,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Detection {
    pub found: Option<Found>,
    /// The program of the entry's add command, if it has one and it was found.
    pub program: Option<ProgramFound>,
}

fn is_script(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}

/// `name` as `.exe`, then `.cmd` on Windows; as it is elsewhere.
fn file_names(os: Os, name: &str) -> Vec<String> {
    if os.is_windows() {
        vec![format!("{name}.exe"), format!("{name}.cmd")]
    } else {
        vec![name.to_string()]
    }
}

/// The first folder with a file of that name: `PATH` first, then the usual places.
pub(crate) fn find_program(env: &Env, name: &str) -> Option<ProgramFound> {
    for dir in env.lookup_dirs() {
        for file in file_names(env.os, name) {
            let path = dir.join(file);
            if path.is_file() {
                let runnable = !(env.os.is_windows() && is_script(&path));
                return Some(ProgramFound { path, runnable });
            }
        }
    }
    None
}

/// `rest` split at either kind of separator, so a Windows path in the table joins on any system.
fn join_parts(mut base: PathBuf, rest: &str) -> PathBuf {
    for part in rest.split(['/', '\\']).filter(|p| !p.is_empty()) {
        base.push(part);
    }
    base
}

/// `~/…` and `%NAME%\…` as a path; None when the folder it starts from is unknown.
pub(crate) fn expand(env: &Env, template: &str) -> Option<PathBuf> {
    if let Some(rest) = template.strip_prefix("~/") {
        return env.home.clone().map(|h| join_parts(h, rest));
    }
    if let Some(rest) = template.strip_prefix('%') {
        let (name, rest) = rest.split_once('%')?;
        let base = env
            .vars
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())?;
        return Some(join_parts(base, rest));
    }
    Some(PathBuf::from(template))
}

/// What one probe finds, if anything.
fn look(env: &Env, what: &What) -> Option<PathBuf> {
    match what {
        What::Program(name) => find_program(env, name).map(|p| p.path),
        What::Bundle(name) => env
            .apps
            .iter()
            .map(|d| d.join(format!("{name}.app")))
            .find(|p| p.exists()),
        What::BundleFile(name, inside) => env
            .apps
            .iter()
            .map(|d| join_parts(d.join(format!("{name}.app")), inside))
            .find(|p| p.is_file()),
        What::Path(t) | What::Weak(t) => expand(env, t).filter(|p| p.exists()),
    }
}

/// The program of an entry's add command: the lookup first, then the entry's fixed places. A
/// script that cannot be run is reported only when nothing runnable exists.
fn command_program(env: &Env, cmd: &Command) -> Option<ProgramFound> {
    let by_name = find_program(env, cmd.program);
    if by_name.as_ref().is_some_and(|p| p.runnable) {
        return by_name;
    }
    cmd.extra
        .iter()
        .filter(|p| p.on.contains(&env.os))
        .find_map(|p| look(env, &p.what))
        .map(|path| ProgramFound {
            path,
            runnable: true,
        })
        .or(by_name)
}

pub(crate) fn detect(app: &App, env: &Env) -> Detection {
    let mut strong = None;
    let mut weak = None;
    for probe in app.detect.iter().filter(|p| p.on.contains(&env.os)) {
        let Some(path) = look(env, &probe.what) else {
            continue;
        };
        if matches!(probe.what, What::Weak(_)) {
            weak.get_or_insert(path);
        } else {
            strong = Some(path);
            break;
        }
    }
    let found = match (strong, weak) {
        (Some(path), _) => Some(Found { path, weak: false }),
        (None, Some(path)) => Some(Found { path, weak: true }),
        (None, None) => None,
    };
    Detection {
        found,
        program: app.command.as_ref().and_then(|c| command_program(env, c)),
    }
}

/// Every entry's detection, in the order of the catalogue.
pub(crate) fn detect_all(env: &Env) -> Vec<(&'static str, Detection)> {
    crate::ai_apps::CATALOGUE
        .iter()
        .map(|a| (a.id, detect(a, env)))
        .collect()
}

/// The one primary action of an app's dialog, chosen from what was found (never from the
/// page's state): its add command if the program can be run; else its own link; else none, with
/// the reason.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Primary {
    /// Run the program found, with the entry's arguments.
    Run(PathBuf),
    /// Open the app's own link.
    Open,
    /// No button: the command's program was not found (its name).
    Missing(&'static str),
    /// No button: the program found is a script file ClipCraft does not run (its name).
    Script(&'static str),
    /// No button: the app has no add command and no link.
    Nothing,
}

pub(crate) fn primary(app: &App, det: &Detection) -> Primary {
    let Some(cmd) = app.command.as_ref().filter(|c| c.automatic) else {
        return if app.link.is_some() {
            Primary::Open
        } else {
            Primary::Nothing
        };
    };
    match &det.program {
        Some(p) if p.runnable => Primary::Run(p.path.clone()),
        _ if app.link.is_some() => Primary::Open,
        Some(_) => Primary::Script(cmd.program),
        None => Primary::Missing(cmd.program),
    }
}

/// Only an app's own link may be opened: its text must start with one of the table's schemes.
pub(crate) fn is_app_link(url: &str, app: &App) -> bool {
    app.link
        .is_some_and(|k| url.starts_with(link_scheme(k)) && url.is_ascii())
        && !url.chars().any(|c| c.is_control() || c == ' ')
}

#[cfg(test)]
mod tests;
