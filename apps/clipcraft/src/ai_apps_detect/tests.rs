use super::*;
use crate::ai_apps::{self, OTHER};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A temporary tree standing in for the machine: a home folder, `PATH` folders, the usual
/// folders and `/Applications`.
struct Tree {
    root: PathBuf,
}

impl Tree {
    fn new(tag: &str) -> Tree {
        static N: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "clipcraft-ai-detect-{}-{tag}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        for d in [
            "home",
            "bin",
            "other",
            "usual",
            "Applications",
            "home/Applications",
        ] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        Tree { root }
    }

    fn env(&self, os: Os) -> Env {
        let vars = vec![
            ("USERPROFILE".to_string(), self.root.join("home")),
            ("APPDATA".to_string(), self.root.join("appdata")),
            ("LOCALAPPDATA".to_string(), self.root.join("local")),
            ("ProgramFiles".to_string(), self.root.join("pf")),
        ];
        Env {
            os,
            home: Some(self.root.join("home")),
            path: vec![self.root.join("bin"), self.root.join("other")],
            usual: vec![self.root.join("usual")],
            apps: if os == Os::Mac {
                vec![
                    self.root.join("Applications"),
                    self.root.join("home/Applications"),
                ]
            } else {
                vec![]
            },
            vars,
        }
    }

    fn file(&self, rel: &str) -> PathBuf {
        let p = self.root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b"").unwrap();
        p
    }

    fn dir(&self, rel: &str) -> PathBuf {
        let p = self.root.join(rel);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn app(id: &str) -> &'static App {
    ai_apps::by_id(id).unwrap()
}

#[test]
fn a_program_is_found_on_the_path_and_the_first_folder_wins() {
    let t = Tree::new("path");
    let env = t.env(Os::Linux);
    assert_eq!(detect(app("claude-code"), &env), Detection::default());
    let second = t.file("other/claude");
    let d = detect(app("claude-code"), &env);
    assert_eq!(
        d.found,
        Some(Found {
            path: second.clone(),
            weak: false
        })
    );
    assert_eq!(
        d.program,
        Some(ProgramFound {
            path: second,
            runnable: true
        })
    );
    let first = t.file("bin/claude");
    assert_eq!(detect(app("claude-code"), &env).found.unwrap().path, first);
}

/// A window app's `PATH` is short: the usual folders are looked in too, after the `PATH`.
#[test]
fn a_program_in_a_usual_folder_is_found_when_the_path_misses_it() {
    let t = Tree::new("usual");
    let env = t.env(Os::Mac);
    let p = t.file("usual/codex");
    assert_eq!(
        detect(app("codex"), &env).program,
        Some(ProgramFound {
            path: p.clone(),
            runnable: true
        })
    );
    let on_path = t.file("bin/codex");
    assert_eq!(detect(app("codex"), &env).program.unwrap().path, on_path);
    // The program a child is started with sees both.
    let child = env.child_path().unwrap();
    let dirs: Vec<_> = std::env::split_paths(&child).collect();
    assert!(dirs.contains(&t.root.join("bin")) && dirs.contains(&t.root.join("usual")));
}

#[test]
fn a_relative_or_empty_path_entry_is_never_looked_in() {
    let t = Tree::new("relative");
    let mut env = t.env(Os::Linux);
    env.path = vec![PathBuf::new(), PathBuf::from("bin")];
    env.usual = vec![];
    // Nothing relative is joined, whatever the working folder holds.
    assert!(find_program(&env, "definitely-not-a-program-clipcraft").is_none());
    assert!(env.lookup_dirs().is_empty());
}

#[test]
fn a_bundle_is_found_in_either_applications_folder() {
    let t = Tree::new("bundle");
    let env = t.env(Os::Mac);
    assert!(detect(app("zed"), &env).found.is_none());
    let zed = t.dir("home/Applications/Zed.app");
    assert_eq!(detect(app("zed"), &env).found.unwrap().path, zed);
    // The renamed app is found by either of its bundle names.
    assert!(detect(app("cursor"), &env).found.is_none());
    let old = t.dir("Applications/Cursor.app");
    assert_eq!(detect(app("cursor"), &env).found.unwrap().path, old);
    let new = t.dir("Applications/Grok Build.app");
    assert_eq!(detect(app("cursor"), &env).found.unwrap().path, new);
    t.dir("Applications/Windsurf.app");
    assert_eq!(
        detect(app("devin-desktop"), &env).found.unwrap().path,
        t.root.join("Applications/Windsurf.app")
    );
    // A bundle means nothing on another system.
    let linux = t.env(Os::Linux);
    assert!(detect(app("zed"), &linux).found.is_none());
}

/// VS Code's launcher inside its bundle is the program, though no `code` is on the `PATH`.
#[test]
fn vscodes_launcher_inside_its_bundle_is_the_program() {
    let t = Tree::new("vscode");
    let env = t.env(Os::Mac);
    assert_eq!(detect(app("vscode"), &env).program, None);
    let launcher = t.file("Applications/Visual Studio Code.app/Contents/Resources/app/bin/code");
    t.dir("Applications/Visual Studio Code.app");
    let d = detect(app("vscode"), &env);
    assert_eq!(
        d.program,
        Some(ProgramFound {
            path: launcher,
            runnable: true
        })
    );
    assert!(d.found.is_some());
    assert!(matches!(primary(app("vscode"), &d), Primary::Run(_)));
}

/// Fixed paths expand `~` and `%NAME%`, with either kind of separator; a weak sign counts
/// only when nothing better is there, and says so.
#[test]
fn fixed_paths_and_weak_signs() {
    let t = Tree::new("fixed");
    let win = t.env(Os::Windows);
    assert!(detect(app("cursor"), &win).found.is_none());
    let exe = t.file("local/Programs/cursor/Cursor.exe");
    assert_eq!(detect(app("cursor"), &win).found.unwrap().path, exe);
    assert_eq!(
        expand(&win, "%LOCALAPPDATA%\\Programs\\cursor\\Cursor.exe"),
        Some(exe)
    );
    assert_eq!(expand(&win, "%NOPE%\\x"), None);
    assert_eq!(
        expand(&t.env(Os::Mac), "~/.cursor/mcp.json"),
        Some(t.root.join("home/.cursor/mcp.json"))
    );
    // LM Studio on Linux: its folder is only a weak sign.
    let linux = t.env(Os::Linux);
    assert!(detect(app("lm-studio"), &linux).found.is_none());
    let folder = t.dir("home/.lmstudio");
    assert_eq!(
        detect(app("lm-studio"), &linux).found,
        Some(Found {
            path: folder,
            weak: true
        })
    );
    // A strong sign beats it.
    t.dir("home/.cline");
    assert!(detect(app("cline"), &linux).found.unwrap().weak);
    let prog = t.file("bin/cline");
    let d = detect(app("cline"), &linux);
    assert_eq!(
        d.found,
        Some(Found {
            path: prog,
            weak: false
        })
    );
}

/// A probe for another system is not asked.
#[test]
fn a_probe_for_another_system_is_not_asked() {
    let t = Tree::new("os");
    t.file("local/Programs/cursor/Cursor.exe");
    assert!(detect(app("cursor"), &t.env(Os::Linux)).found.is_none());
    assert!(detect(app("cursor"), &t.env(Os::Mac)).found.is_none());
}

/// On Windows `p.exe` wins over `p.cmd`, and a script is found but not run.
#[test]
fn a_windows_script_is_found_but_not_run() {
    let t = Tree::new("cmd");
    let env = t.env(Os::Windows);
    let cmd = t.file("bin/gemini.cmd");
    let d = detect(app("gemini-cli"), &env);
    assert_eq!(
        d.program,
        Some(ProgramFound {
            path: cmd.clone(),
            runnable: false
        })
    );
    assert!(d.found.is_some());
    assert_eq!(primary(app("gemini-cli"), &d), Primary::Script("gemini"));
    let exe = t.file("bin/gemini.exe");
    let d = detect(app("gemini-cli"), &env);
    assert_eq!(
        d.program,
        Some(ProgramFound {
            path: exe.clone(),
            runnable: true
        })
    );
    assert_eq!(primary(app("gemini-cli"), &d), Primary::Run(exe));
    // On another system a file with that name is just a file.
    let linux = t.env(Os::Linux);
    assert!(detect(app("gemini-cli"), &linux).program.is_none());
}

#[test]
fn the_primary_action_is_the_command_then_the_link_then_nothing() {
    let none = Detection::default();
    // A CLI that was not found: no button, and the program is named.
    assert_eq!(
        primary(app("claude-code"), &none),
        Primary::Missing("claude")
    );
    let found = Detection {
        found: None,
        program: Some(ProgramFound {
            path: PathBuf::from("/x/claude"),
            runnable: true,
        }),
    };
    assert_eq!(
        primary(app("claude-code"), &found),
        Primary::Run(PathBuf::from("/x/claude"))
    );
    // An app with a link opens it whether or not it was found.
    assert_eq!(primary(app("cursor"), &none), Primary::Open);
    assert_eq!(primary(app("lm-studio"), &none), Primary::Open);
    // VS Code: the command when its program is there, else the link.
    assert_eq!(primary(app("vscode"), &none), Primary::Open);
    // A config-block app has no button.
    assert_eq!(primary(app("zed"), &none), Primary::Nothing);
    assert_eq!(primary(app(OTHER), &none), Primary::Nothing);
    // OpenCode's command is only to copy, never run, found or not.
    assert_eq!(primary(app("opencode"), &found), Primary::Nothing);
}

#[test]
fn the_generic_entry_is_never_found() {
    let t = Tree::new("other");
    for os in [Os::Mac, Os::Windows, Os::Linux] {
        assert_eq!(detect(app(OTHER), &t.env(os)), Detection::default());
    }
}

/// Only an app's own link is opened, and only for the app that has one.
#[test]
fn only_the_apps_own_link_is_opened() {
    let cursor = app("cursor");
    let url = ai_apps::link_url(ai_apps::LinkKind::Cursor, "/x/clipcraft-cli");
    assert!(is_app_link(&url, cursor));
    assert!(!is_app_link(&url, app("zed")));
    assert!(!is_app_link(&url, app("lm-studio")));
    assert!(!is_app_link(
        "https://cursor.com/install-mcp?name=x",
        cursor
    ));
    assert!(!is_app_link(&format!("{url} --evil"), cursor));
    assert!(!is_app_link(&format!("{url}\n"), cursor));
    assert!(!is_app_link("file:///etc/passwd", cursor));
}

/// Detection asks only whether a path exists: a folder that cannot be listed (execute but no
/// read permission) is no obstacle, and nothing is created or changed.
#[cfg(unix)]
#[test]
fn detection_never_lists_a_folder() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tree::new("nolist");
    let env = t.env(Os::Linux);
    let p = t.file("bin/claude");
    let dir = t.root.join("bin");
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o111)).unwrap();
    let found = detect(app("claude-code"), &env).found;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(found.unwrap().path, p);
}

/// Every entry's detection runs on a machine with nothing on it.
#[test]
fn an_empty_machine_finds_nothing() {
    let t = Tree::new("empty");
    for os in [Os::Mac, Os::Windows, Os::Linux] {
        for (_, d) in detect_all(&t.env(os)) {
            assert_eq!(d, Detection::default());
        }
    }
}
