use super::*;

const MAC_CLI: &str = "/Applications/ClipCraft.app/Contents/MacOS/clipcraft-cli";
const WIN_CLI: &str = "C:\\Program Files\\ClipCraft\\clipcraft-cli.exe";

fn app(id: &str) -> &'static App {
    by_id(id).unwrap_or_else(|| panic!("no entry {id}"))
}

fn line(id: &str, cli: &str, os: Os) -> Option<String> {
    command_line(app(id).command.as_ref().unwrap(), cli, os)
}

/// Claude Code adds the server for the person, not for the current folder: `--scope user`
/// (the old line had none and so added it to one project).
#[test]
fn claude_code_uses_the_user_scope() {
    assert_eq!(
        line("claude-code", MAC_CLI, Os::Mac).unwrap(),
        format!("claude mcp add --scope user clipcraft -- {MAC_CLI} mcp")
    );
    let a = args(app("claude-code").command.as_ref().unwrap(), MAC_CLI);
    assert_eq!(
        a,
        [
            "mcp",
            "add",
            "--scope",
            "user",
            "clipcraft",
            "--",
            MAC_CLI,
            "mcp"
        ]
    );
}

/// The other CLIs' scopes: a user-wide setup, never the current folder's.
#[test]
fn each_command_names_the_user_scope_where_it_has_one() {
    let gemini = line("gemini-cli", "/x/clipcraft-cli", Os::Linux).unwrap();
    assert_eq!(
        gemini,
        "gemini mcp add -s user clipcraft /x/clipcraft-cli mcp"
    );
    let devin = line("devin-desktop", "/x/clipcraft-cli", Os::Mac).unwrap();
    assert_eq!(
        devin,
        "devin mcp add -s user clipcraft -- /x/clipcraft-cli mcp"
    );
    let opencode = line("opencode", "/x/clipcraft-cli", Os::Mac).unwrap();
    assert_eq!(
        opencode,
        "opencode mcp add clipcraft --global -- /x/clipcraft-cli mcp"
    );
    assert_eq!(
        line("codex", "/x/clipcraft-cli", Os::Mac).unwrap(),
        "codex mcp add clipcraft -- /x/clipcraft-cli mcp"
    );
    assert_eq!(
        line("copilot-cli", "/x/clipcraft-cli", Os::Mac).unwrap(),
        "copilot mcp add clipcraft -- /x/clipcraft-cli mcp"
    );
    assert_eq!(
        line("cline", "/x/clipcraft-cli", Os::Mac).unwrap(),
        "cline mcp add clipcraft --yes -- /x/clipcraft-cli mcp"
    );
    // Gemini takes no `--` before the program.
    assert!(!gemini.contains(" -- "));
}

/// A path with a space is one word on every system, and nothing in it is read by a shell.
#[test]
fn quoting_follows_each_system() {
    assert_eq!(
        line("claude-code", "/Users/a b/clipcraft-cli", Os::Mac).unwrap(),
        "claude mcp add --scope user clipcraft -- '/Users/a b/clipcraft-cli' mcp"
    );
    assert_eq!(
        line("claude-code", "/home/it's me/clipcraft-cli", Os::Linux).unwrap(),
        "claude mcp add --scope user clipcraft -- '/home/it'\\''s me/clipcraft-cli' mcp"
    );
    assert_eq!(
        line("claude-code", "/home/a$b/`x`/clipcraft-cli", Os::Linux).unwrap(),
        "claude mcp add --scope user clipcraft -- '/home/a$b/`x`/clipcraft-cli' mcp"
    );
    assert_eq!(
        line("claude-code", WIN_CLI, Os::Windows).unwrap(),
        format!("claude mcp add --scope user clipcraft -- \"{WIN_CLI}\" mcp")
    );
    assert_eq!(
        line(
            "claude-code",
            "C:\\Users\\me\\clipcraft-cli.exe",
            Os::Windows
        )
        .unwrap(),
        "claude mcp add --scope user clipcraft -- C:\\Users\\me\\clipcraft-cli.exe mcp"
    );
}

/// The arguments to run are the exact strings, never joined: a path with spaces or quotes
/// stays one argument.
#[test]
fn run_arguments_are_one_string_each() {
    let cli = "/Users/a b/it's/clipcraft-cli";
    let a = args(app("claude-code").command.as_ref().unwrap(), cli);
    assert_eq!(a.len(), 8);
    assert_eq!(a[6], cli);
    let a = args(app("gemini-cli").command.as_ref().unwrap(), cli);
    assert_eq!(a, ["mcp", "add", "-s", "user", "clipcraft", cli, "mcp"]);
}

/// VS Code takes the server as one JSON text: one argument, one quoted word in the line, and
/// no line at all on Windows (quoting JSON differs per shell there).
#[test]
fn vscode_json_is_one_argument() {
    let cmd = app("vscode").command.as_ref().unwrap();
    let a = args(cmd, "/Users/a b/clipcraft-cli");
    assert_eq!(a.len(), 2);
    assert_eq!(a[0], "--add-mcp");
    let v: serde_json::Value = serde_json::from_str(&a[1]).unwrap();
    assert_eq!(v["name"], "clipcraft");
    assert_eq!(v["type"], "stdio");
    assert_eq!(v["command"], "/Users/a b/clipcraft-cli");
    assert_eq!(v["args"], serde_json::json!(["mcp"]));
    let l = command_line(cmd, "/Users/a b/clipcraft-cli", Os::Mac).unwrap();
    assert!(l.starts_with("code --add-mcp '{"), "{l}");
    assert!(l.ends_with("}'"), "{l}");
    assert_eq!(command_line(cmd, WIN_CLI, Os::Windows), None);
    // A `'` in the path cannot end the quoted word.
    let l = command_line(cmd, "/it's/clipcraft-cli", Os::Linux).unwrap();
    assert!(l.contains("'\\''"), "{l}");
}

#[test]
fn blocks_are_valid_and_carry_the_program_and_its_one_argument() {
    for cli in [MAC_CLI, WIN_CLI, "/it's/clipcraft-cli"] {
        for kind in [
            BlockKind::McpServers,
            BlockKind::Copilot,
            BlockKind::VscodeFile,
            BlockKind::OpenCode,
            BlockKind::Zed,
            BlockKind::Cline,
        ] {
            let text = block_text(kind, cli);
            let v: serde_json::Value = serde_json::from_str(&text).unwrap();
            let server = &v[kind.key()]["clipcraft"];
            match kind {
                BlockKind::OpenCode => {
                    assert_eq!(server["command"], serde_json::json!([cli, "mcp"]));
                }
                _ => {
                    assert_eq!(server["command"], cli, "{kind:?}");
                    assert_eq!(server["args"], serde_json::json!(["mcp"]), "{kind:?}");
                }
            }
            assert!(!text.contains("root"));
        }
    }
    assert_eq!(
        block_text(BlockKind::Codex, WIN_CLI),
        format!("[mcp_servers.clipcraft]\ncommand = '{WIN_CLI}'\nargs = [\"mcp\"]\n")
    );
    // A `'` falls back to a basic string, escaped.
    assert!(block_text(BlockKind::Codex, "/it's/c").contains("command = \"/it's/c\""));
    let yaml = block_text(BlockKind::Goose, WIN_CLI);
    assert!(yaml.contains("cmd: \"C:\\\\Program Files\\\\ClipCraft\\\\clipcraft-cli.exe\""));
    assert!(yaml.starts_with("extensions:\n  clipcraft:\n"));
}

/// The links are built from the table and the path only, start with their app's own scheme,
/// and carry the path where the app reads it back.
#[test]
fn links_start_with_the_apps_own_scheme() {
    let cursor = link_url(LinkKind::Cursor, MAC_CLI);
    assert!(
        cursor.starts_with("cursor://anysphere.cursor-deeplink/mcp/install?name=clipcraft&config=")
    );
    let b64 = cursor.rsplit("config=").next().unwrap();
    let raw = percent_decode(b64);
    let json = base64::engine::general_purpose::STANDARD
        .decode(raw)
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&json).unwrap();
    assert_eq!(v["command"], MAC_CLI);
    assert_eq!(v["args"], serde_json::json!(["mcp"]));
    // Base64's `+`, `/` and `=` are escaped, so the value is one query parameter.
    assert!(!b64.contains(['+', '/', '=', ' ']));

    let lm = link_url(LinkKind::LmStudio, WIN_CLI);
    assert!(lm.starts_with("lmstudio://add_mcp?name=clipcraft&config="));

    let vs = link_url(LinkKind::Vscode, "/Users/a b/clipcraft-cli");
    assert!(vs.starts_with("vscode:mcp/install?"));
    let v: serde_json::Value = serde_json::from_str(&percent_decode(
        vs.trim_start_matches("vscode:mcp/install?"),
    ))
    .unwrap();
    assert_eq!(v["command"], "/Users/a b/clipcraft-cli");
    assert_eq!(v["name"], "clipcraft");
    for url in [&cursor, &lm, &vs] {
        assert!(url.is_ascii());
        assert!(link_schemes().iter().any(|s| url.starts_with(s)));
        // Never a vendor's web page.
        assert!(!url.starts_with("http"));
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// Every entry names an official page and a check date, has a way to set it up, and has a
/// file for every system or says where the app opens it.
#[test]
fn every_entry_is_complete() {
    let mut ids = std::collections::BTreeSet::new();
    for a in CATALOGUE {
        assert!(ids.insert(a.id), "{} twice", a.id);
        assert!(!a.docs.is_empty(), "{}", a.id);
        assert!(a.docs.iter().all(|d| d.starts_with("https://")), "{}", a.id);
        assert_eq!(a.checked.len(), 10, "{}", a.id);
        assert!(
            a.command.is_some() || a.link.is_some() || a.block.is_some(),
            "{} has no way to set it up",
            a.id
        );
        if let Some(b) = &a.block {
            if !a.is_other() && b.files.is_empty() {
                assert!(
                    b.opens_in.is_some(),
                    "{} has no file and no menu path",
                    a.id
                );
            }
            for (_, f) in b.files {
                assert!(f.starts_with("~/") || f.starts_with('%'), "{f}");
            }
        }
        if let Some(c) = &a.command {
            assert_eq!(
                c.args
                    .iter()
                    .filter(|x| matches!(x, Arg::Cli | Arg::VscodeJson))
                    .count(),
                1,
                "{}: the path appears once",
                a.id
            );
            // Only the program's own add command, never a shell.
            assert!(!["sh", "bash", "cmd", "powershell", "pwsh"].contains(&c.program));
        }
        assert!(a.logo.is_none(), "{}: no brand logos in v1", a.id);
    }
    assert!(CATALOGUE.iter().all(|a| a.id != "continue"));
}

/// The renamed apps show the new name first, and the old name still finds them.
#[test]
fn renamed_apps_keep_their_old_names() {
    let grok = app("cursor");
    assert_eq!((grok.name, grok.former), ("Grok Build", Some("Cursor")));
    assert_eq!(
        (app("devin-desktop").name, app("devin-desktop").former),
        ("Devin Desktop", Some("Windsurf"))
    );
    assert_eq!(app("zed").former, None);
    for (client, id) in [
        ("Cursor", "cursor"),
        ("grok build", "cursor"),
        ("Windsurf", "devin-desktop"),
        ("Devin Desktop", "devin-desktop"),
        ("gemini-cli-mcp-client", "gemini-cli"),
        ("Claude Code", "claude-code"),
    ] {
        assert_eq!(
            paired_as(app(id), std::iter::once(client)),
            Some(client),
            "{client}"
        );
    }
    assert_eq!(
        paired_as(app("zed"), ["Cursor", "Claude Code"].into_iter()),
        None
    );
    assert_eq!(paired_as(app(OTHER), ["Another app", ""].into_iter()), None);
}

#[test]
fn the_page_sorts_by_name_with_another_app_last() {
    let names: Vec<_> = sorted().iter().map(|a| a.name).collect();
    assert_eq!(names.last(), Some(&"Another app"));
    let mut rest = names[..names.len() - 1].to_vec();
    let before = rest.clone();
    rest.sort_by_key(|n| n.to_lowercase());
    assert_eq!(rest, before);
    assert_eq!(names.len(), CATALOGUE.len());
}
