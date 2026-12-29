//! The catalogue of AI apps (#370): one entry per app that can start ClipCraft's MCP server, and
//! the builders that turn an entry and this computer's `clipcraft-cli` path into what the person
//! copies, what a program is run with, or the link an app opens. No window code and no system
//! call: detection is `ai_apps_detect.rs`, running a program `ai_apps_run.rs`, the page
//! `ai_apps_ui.rs`.
//!
//! ClipCraft never edits another program's settings file. An entry offers, at most, a block to
//! copy, the program's own add command (copied, or run after a confirmation) and the app's own
//! link. How to add an app: docs/dev/mcp.md, "Adding an app to the gallery".
//!
//! Every entry names the official page its facts come from (`docs`) and the day they were
//! checked (`checked`). Facts that could not be read on an official page are marked "U" in a
//! comment beside them; a real install has to confirm those before they are relied on.

#![cfg_attr(
    feature = "app-store",
    allow(
        dead_code,
        reason = "the store edition serves no control channel and shows no AI tools (#475)"
    )
)]

use crate::ai_tools_ui::{quoted, servers_json};
use crate::icons::Icon;
use base64::Engine as _;

/// The three systems ClipCraft runs on. A parameter everywhere (not `cfg!`), so each system's
/// quoting and paths are tested on any machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    pub(crate) const fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }

    pub(crate) const fn is_windows(self) -> bool {
        matches!(self, Os::Windows)
    }
}

const ALL: &[Os] = &[Os::Mac, Os::Windows, Os::Linux];
const MAC: &[Os] = &[Os::Mac];
const WIN: &[Os] = &[Os::Windows];
const LINUX: &[Os] = &[Os::Linux];

/// What sort of app it is (the second line of its card).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Terminal,
    Desktop,
    Editor,
    Extension,
    Any,
}

/// A brand logo, light and dark files. Every entry has `None` in v1: the brands' terms do not
/// clearly allow a logo in a list, so each card shows ClipCraft's own neutral glyph. A logo is
/// added with its row in ATTRIBUTION.md, once a brand's terms allow it.
#[allow(
    dead_code,
    reason = "the slot for a brand logo (#370); no entry has one in v1"
)]
pub(crate) struct Logo {
    pub light: &'static [u8],
    pub dark: &'static [u8],
}

/// How to tell the app is on this computer, on the systems in `on`. Only whether a path exists
/// is ever asked: nothing is listed, read or started.
pub(crate) struct Probe {
    pub on: &'static [Os],
    pub what: What,
}

pub(crate) enum What {
    /// A program of this name in the `PATH` or in the usual folders (`ai_apps_detect.rs`).
    Program(&'static str),
    /// `<name>.app` in `/Applications` or `~/Applications`.
    Bundle(&'static str),
    /// A file inside such a bundle: (bundle name, path inside it).
    BundleFile(&'static str, &'static str),
    /// A fixed path: `~/…`, or `%NAME%\…` on Windows.
    Path(&'static str),
    /// A folder the app leaves behind: a weak sign, used only when nothing better is found.
    Weak(&'static str),
}

const fn probe(on: &'static [Os], what: What) -> Probe {
    Probe { on, what }
}

/// One argument of a program's command line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Arg {
    Lit(&'static str),
    /// This computer's path to `clipcraft-cli`.
    Cli,
    /// VS Code's `--add-mcp` takes the whole server as one JSON text.
    VscodeJson,
}

/// A program's own command for adding an MCP server.
pub(crate) struct Command {
    /// The name people type in a terminal.
    pub program: &'static str,
    pub args: &'static [Arg],
    /// ClipCraft may run it after a confirmation. False when the command is only to copy (it
    /// differs between versions of the program, or may ask questions).
    pub automatic: bool,
    /// Places to find the program besides the `PATH` (fixed paths, as in `What::Path`).
    pub extra: &'static [Probe],
    /// The systems where no line is offered to copy (quoting a JSON text differs per shell).
    pub no_line_on: &'static [Os],
}

/// The app's own address for "add this server". Only its scheme is ever opened, never a
/// vendor's `https://` page, which would send this computer's path to a website.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LinkKind {
    Cursor,
    LmStudio,
    Vscode,
}

/// The text to put in a settings file, and the file format it is in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum BlockKind {
    /// `{"mcpServers": {"clipcraft": {"command", "args"}}}`.
    McpServers,
    Copilot,
    VscodeFile,
    Codex,
    OpenCode,
    Zed,
    Goose,
    Cline,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Format {
    Json,
    Toml,
    Yaml,
}

impl BlockKind {
    pub(crate) const fn format(self) -> Format {
        match self {
            BlockKind::Codex => Format::Toml,
            BlockKind::Goose => Format::Yaml,
            _ => Format::Json,
        }
    }

    /// The key a block is merged into when the file already has one.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            BlockKind::McpServers
            | BlockKind::Copilot
            | BlockKind::VscodeFile
            | BlockKind::Cline => "mcpServers",
            BlockKind::Codex => "mcp_servers",
            BlockKind::OpenCode => "mcp",
            BlockKind::Zed => "context_servers",
            BlockKind::Goose => "extensions",
        }
    }
}

/// What to do after the file is changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Restart {
    /// "Then restart {} if it is open."
    Restart,
    /// "Then quit {} completely and open it again."
    Quit,
}

/// A settings block to copy, and where the app keeps the file.
pub(crate) struct Block {
    pub kind: BlockKind,
    /// The file per system, as shown (`~/…`, `%APPDATA%\…`); no entry for a system whose
    /// path is not known.
    pub files: &'static [(Os, &'static str)],
    /// How the app itself opens the file, as its own menu path: plain data in English, the
    /// names of the other app's controls.
    pub opens_in: Option<&'static str>,
    pub restart: Restart,
}

/// A line that belongs to one entry only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Note {
    /// The ChatGPT app and the Codex extension read the same settings.
    CodexShared,
    /// VS Code and Copilot CLI share this file.
    CopilotShared,
    /// An older Windsurf reads another file.
    DevinOlder,
    /// The command sets up the terminal app, not the extension (before the block).
    ClineCli,
    /// OpenCode 2 has an add command (after the block, before the command).
    OpenCodeTwo,
    LmStudioVersion,
}

pub(crate) struct App {
    pub id: &'static str,
    pub name: &'static str,
    /// The name it had before, shown after the new one and matched by labels and by the paired
    /// tool's own name.
    pub former: Option<&'static str>,
    pub kind: Kind,
    pub icon: Icon,
    #[allow(
        dead_code,
        reason = "the slot for a brand logo (#370); every entry is None in v1"
    )]
    pub logo: Option<Logo>,
    /// The official pages the facts of this entry come from, and the day they were checked.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "read by the tests; the record of sources")
    )]
    pub docs: &'static [&'static str],
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "read by the tests; the record of sources")
    )]
    pub checked: &'static str,
    pub detect: &'static [Probe],
    pub command: Option<Command>,
    pub link: Option<LinkKind>,
    pub block: Option<Block>,
    pub notes: &'static [Note],
    /// The names the app's MCP client gives when it connects, besides its own name. A hint for
    /// the "Paired" mark only (the name is self-declared); U unless said otherwise.
    pub client_names: &'static [&'static str],
}

const CHECKED: &str = "2026-12-09";

/// The id of the generic entry, always last and never "found".
pub(crate) const OTHER: &str = "other";

/// The gallery, in no order (the page sorts by name). Continue is left out of v1 (acquired by
/// Cursor, repository read-only).
pub(crate) static CATALOGUE: &[App] = &[
    App {
        id: "claude-code",
        name: "Claude Code",
        former: None,
        kind: Kind::Terminal,
        icon: Icon::Terminal,
        logo: None,
        docs: &["https://code.claude.com/docs/en/mcp"],
        checked: CHECKED,
        detect: &[probe(ALL, What::Program("claude"))],
        command: Some(Command {
            program: "claude",
            // `--scope user`: the default is the current project only.
            args: &[
                Arg::Lit("mcp"),
                Arg::Lit("add"),
                Arg::Lit("--scope"),
                Arg::Lit("user"),
                Arg::Lit("clipcraft"),
                Arg::Lit("--"),
                Arg::Cli,
                Arg::Lit("mcp"),
            ],
            automatic: true,
            extra: &[],
            no_line_on: &[],
        }),
        link: None,
        block: None,
        notes: &[],
        client_names: &["claude-code"], // U
    },
    App {
        id: "claude-desktop",
        name: "Claude Desktop",
        former: None,
        kind: Kind::Desktop,
        icon: Icon::Chat,
        logo: None,
        docs: &[
            "https://modelcontextprotocol.io/docs/develop/connect-local-servers",
            "https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop",
        ],
        checked: CHECKED,
        detect: &[
            probe(MAC, What::Bundle("Claude")),
            probe(LINUX, What::Program("claude-desktop")),
            // U: no documented install folder on Windows.
            probe(
                WIN,
                What::Path("%LOCALAPPDATA%\\AnthropicClaude\\claude.exe"),
            ),
        ],
        command: None,
        link: None,
        block: Some(Block {
            kind: BlockKind::McpServers,
            files: &[
                (
                    Os::Mac,
                    "~/Library/Application Support/Claude/claude_desktop_config.json",
                ),
                // U: the Microsoft Store build may redirect this file.
                (Os::Windows, "%APPDATA%\\Claude\\claude_desktop_config.json"),
                (Os::Linux, "~/.config/Claude/claude_desktop_config.json"),
            ],
            opens_in: Some("Settings > Developer > Edit Config"),
            restart: Restart::Quit,
        }),
        notes: &[],
        client_names: &["claude-ai"], // U
    },
    App {
        id: "cline",
        name: "Cline",
        former: None,
        kind: Kind::Extension,
        icon: Icon::Editor,
        logo: None,
        docs: &[
            "https://docs.cline.bot/mcp/mcp-overview",
            "https://docs.cline.bot/getting-started/config",
        ],
        checked: CHECKED,
        detect: &[
            probe(ALL, What::Program("cline")),
            probe(MAC, What::Bundle("Cline")),
            probe(ALL, What::Weak("~/.cline")),
        ],
        // Only the Cline CLI has it; U whether the editor extension reads the file it writes.
        command: Some(Command {
            program: "cline",
            args: &[
                Arg::Lit("mcp"),
                Arg::Lit("add"),
                Arg::Lit("clipcraft"),
                Arg::Lit("--yes"),
                Arg::Lit("--"),
                Arg::Cli,
                Arg::Lit("mcp"),
            ],
            automatic: true,
            extra: &[],
            no_line_on: &[],
        }),
        link: None,
        block: Some(Block {
            kind: BlockKind::Cline,
            // U: the file differs per editor and is opened from Cline itself.
            files: &[],
            opens_in: Some("Cline panel > MCP Servers > Configure > Configure MCP Servers"),
            restart: Restart::Restart,
        }),
        notes: &[Note::ClineCli],
        client_names: &["cline"], // U
    },
    App {
        id: "codex",
        name: "Codex",
        former: None,
        kind: Kind::Terminal,
        icon: Icon::Terminal,
        logo: None,
        docs: &[
            "https://developers.openai.com/codex/mcp",
            "https://github.com/openai/codex/blob/main/codex-rs/cli/src/mcp_cmd.rs",
        ],
        checked: CHECKED,
        // U: the Windows file names (`codex.exe` or `codex.cmd`).
        detect: &[probe(ALL, What::Program("codex"))],
        command: Some(Command {
            program: "codex",
            args: &[
                Arg::Lit("mcp"),
                Arg::Lit("add"),
                Arg::Lit("clipcraft"),
                Arg::Lit("--"),
                Arg::Cli,
                Arg::Lit("mcp"),
            ],
            automatic: true,
            extra: &[],
            no_line_on: &[],
        }),
        link: None,
        block: Some(Block {
            kind: BlockKind::Codex,
            files: &[
                (Os::Mac, "~/.codex/config.toml"),
                (Os::Windows, "%USERPROFILE%\\.codex\\config.toml"),
                (Os::Linux, "~/.codex/config.toml"),
            ],
            opens_in: None,
            restart: Restart::Restart,
        }),
        notes: &[Note::CodexShared],
        client_names: &["codex-mcp-client", "codex"], // U
    },
    App {
        id: "copilot-cli",
        name: "Copilot CLI",
        former: None,
        kind: Kind::Terminal,
        icon: Icon::Terminal,
        logo: None,
        docs: &[
            "https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers",
            "https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-command-reference",
        ],
        checked: CHECKED,
        detect: &[probe(ALL, What::Program("copilot"))],
        command: Some(Command {
            program: "copilot",
            args: &[
                Arg::Lit("mcp"),
                Arg::Lit("add"),
                Arg::Lit("clipcraft"),
                Arg::Lit("--"),
                Arg::Cli,
                Arg::Lit("mcp"),
            ],
            automatic: true,
            extra: &[],
            no_line_on: &[],
        }),
        link: None,
        block: Some(Block {
            kind: BlockKind::Copilot,
            files: &[
                (Os::Mac, "~/.copilot/mcp-config.json"),
                // U: the Windows folder.
                (Os::Windows, "%USERPROFILE%\\.copilot\\mcp-config.json"),
                (Os::Linux, "~/.copilot/mcp-config.json"),
            ],
            opens_in: None,
            restart: Restart::Restart,
        }),
        notes: &[Note::CopilotShared],
        client_names: &["github-copilot-cli", "copilot"], // U
    },
    App {
        id: "devin-desktop",
        name: "Devin Desktop",
        former: Some("Windsurf"),
        kind: Kind::Editor,
        icon: Icon::Editor,
        logo: None,
        docs: &[
            "https://docs.devin.ai/desktop/devin-local/customizations",
            "https://docs.devin.ai/cli/extensibility/mcp/configuration",
            "https://docs.devin.ai/desktop/devin-desktop-faq",
        ],
        checked: CHECKED,
        detect: &[
            probe(MAC, What::Bundle("Devin")),
            probe(MAC, What::Bundle("Windsurf")),
            probe(
                WIN,
                What::Path("%LOCALAPPDATA%\\Programs\\Devin\\Devin.exe"),
            ),
            probe(WIN, What::Path("%ProgramFiles%\\Devin\\Devin.exe")),
            probe(
                WIN,
                What::Path("%LOCALAPPDATA%\\Programs\\Windsurf\\Windsurf.exe"),
            ),
            probe(WIN, What::Path("%ProgramFiles%\\Windsurf\\Windsurf.exe")),
            probe(LINUX, What::Program("devin-desktop")),
            probe(LINUX, What::Program("windsurf")),
        ],
        // Only with the separate Devin CLI; `-s user` because the default scope is local.
        command: Some(Command {
            program: "devin",
            args: &[
                Arg::Lit("mcp"),
                Arg::Lit("add"),
                Arg::Lit("-s"),
                Arg::Lit("user"),
                Arg::Lit("clipcraft"),
                Arg::Lit("--"),
                Arg::Cli,
                Arg::Lit("mcp"),
            ],
            automatic: true,
            extra: &[probe(
                WIN,
                What::Path("%LOCALAPPDATA%\\devin\\bin\\devin.exe"),
            )],
            no_line_on: &[],
        }),
        link: None,
        block: Some(Block {
            kind: BlockKind::McpServers,
            files: &[
                (Os::Mac, "~/.config/devin/mcp_config.json"),
                (Os::Windows, "%APPDATA%\\devin\\mcp_config.json"),
                (Os::Linux, "~/.config/devin/mcp_config.json"),
            ],
            opens_in: Some("Customize > MCPs > This computer"),
            restart: Restart::Restart,
        }),
        notes: &[Note::DevinOlder],
        client_names: &["devin", "windsurf"], // U
    },
    App {
        id: "gemini-cli",
        name: "Gemini CLI",
        former: None,
        kind: Kind::Terminal,
        icon: Icon::Terminal,
        logo: None,
        docs: &[
            "https://github.com/google-gemini/gemini-cli/blob/main/docs/tools/mcp-server.md",
            "https://github.com/google-gemini/gemini-cli/blob/main/docs/reference/configuration.md",
        ],
        checked: CHECKED,
        // U: `gemini.cmd` on Windows (an npm shim: found, not run).
        detect: &[probe(ALL, What::Program("gemini"))],
        // `-s user`: the default is the project. No `--` before the command. U that it never
        // asks a question.
        command: Some(Command {
            program: "gemini",
            args: &[
                Arg::Lit("mcp"),
                Arg::Lit("add"),
                Arg::Lit("-s"),
                Arg::Lit("user"),
                Arg::Lit("clipcraft"),
                Arg::Cli,
                Arg::Lit("mcp"),
            ],
            automatic: true,
            extra: &[],
            no_line_on: &[],
        }),
        link: None,
        block: Some(Block {
            kind: BlockKind::McpServers,
            files: &[
                (Os::Mac, "~/.gemini/settings.json"),
                (Os::Windows, "%USERPROFILE%\\.gemini\\settings.json"),
                (Os::Linux, "~/.gemini/settings.json"),
            ],
            opens_in: None,
            restart: Restart::Restart,
        }),
        notes: &[],
        client_names: &["gemini-cli-mcp-client"], // confirmed in the source
    },
    App {
        id: "goose",
        name: "Goose",
        former: None,
        kind: Kind::Terminal,
        icon: Icon::Terminal,
        logo: None,
        docs: &[
            "https://github.com/aaif-goose/goose/blob/main/documentation/docs/getting-started/using-extensions.md",
            "https://github.com/aaif-goose/goose/blob/main/documentation/docs/guides/config-files.md",
        ],
        checked: CHECKED,
        detect: &[
            probe(ALL, What::Program("goose")),
            probe(MAC, What::Bundle("Goose")),
            probe(
                WIN,
                What::Path("%LOCALAPPDATA%\\Programs\\Goose\\Goose.exe"),
            ),
        ],
        // `goose configure` asks questions, and the extension link allows only a few programs.
        command: None,
        link: None,
        block: Some(Block {
            kind: BlockKind::Goose,
            files: &[
                (Os::Mac, "~/.config/goose/config.yaml"),
                (Os::Windows, "%APPDATA%\\Block\\goose\\config\\config.yaml"),
                (Os::Linux, "~/.config/goose/config.yaml"),
            ],
            opens_in: None,
            restart: Restart::Restart,
        }),
        notes: &[],
        client_names: &["goose"], // U
    },
    App {
        // The id stays `cursor`: it is the product's id in its own files and link.
        id: "cursor",
        name: "Grok Build",
        former: Some("Cursor"),
        kind: Kind::Editor,
        icon: Icon::Editor,
        logo: None,
        docs: &[
            "https://docs.grok.com/build/agents-window/mcp",
            "https://docs.grok.com/build/mcp/install-links",
            "https://docs.grok.com/build/reference/deeplinks",
        ],
        checked: CHECKED,
        detect: &[
            probe(MAC, What::Bundle("Grok Build")),
            probe(MAC, What::Bundle("Cursor")),
            // U: the Windows install folder and the Linux program name.
            probe(
                WIN,
                What::Path("%LOCALAPPDATA%\\Programs\\cursor\\Cursor.exe"),
            ),
            probe(LINUX, What::Program("cursor")),
        ],
        command: None,
        link: Some(LinkKind::Cursor),
        block: Some(Block {
            kind: BlockKind::McpServers,
            files: &[
                (Os::Mac, "~/.cursor/mcp.json"),
                (Os::Windows, "%USERPROFILE%\\.cursor\\mcp.json"),
                (Os::Linux, "~/.cursor/mcp.json"),
            ],
            opens_in: None,
            restart: Restart::Restart,
        }),
        notes: &[],
        client_names: &["cursor-vscode", "cursor"], // U
    },
    App {
        id: "lm-studio",
        name: "LM Studio",
        former: None,
        kind: Kind::Desktop,
        icon: Icon::Chat,
        logo: None,
        docs: &[
            "https://lmstudio.ai/docs/app/mcp",
            "https://lmstudio.ai/docs/app/mcp/deeplink",
        ],
        checked: CHECKED,
        detect: &[
            probe(MAC, What::Bundle("LM Studio")),
            // U: the Windows install folder.
            probe(
                WIN,
                What::Path("%LOCALAPPDATA%\\Programs\\LM Studio\\LM Studio.exe"),
            ),
            // An AppImage has no fixed place; the app's own folder is a weak sign.
            probe(LINUX, What::Weak("~/.lmstudio")),
        ],
        command: None,
        link: Some(LinkKind::LmStudio),
        // The file is edited in the app, in Cursor's notation; its path on disk is U, so none
        // is shown.
        block: Some(Block {
            kind: BlockKind::McpServers,
            files: &[],
            opens_in: Some("Program tab > Install > Edit mcp.json"),
            restart: Restart::Restart,
        }),
        notes: &[Note::LmStudioVersion],
        client_names: &["lm-studio"], // U
    },
    App {
        id: "opencode",
        name: "OpenCode",
        former: None,
        kind: Kind::Terminal,
        icon: Icon::Terminal,
        logo: None,
        docs: &[
            "https://opencode.ai/docs/mcp-servers",
            "https://opencode.ai/docs/config",
            "https://opencode.ai/docs/migrate-v1",
        ],
        checked: CHECKED,
        detect: &[
            probe(ALL, What::Program("opencode")),
            probe(MAC, What::Bundle("OpenCode")),
        ],
        // Version 2 has `mcp add --global`; version 1 uses the same program name and its `mcp
        // add` is not documented (U, it may ask questions). ClipCraft cannot tell them apart
        // without starting the program, so it only offers the line to copy.
        command: Some(Command {
            program: "opencode",
            args: &[
                Arg::Lit("mcp"),
                Arg::Lit("add"),
                Arg::Lit("clipcraft"),
                Arg::Lit("--global"),
                Arg::Lit("--"),
                Arg::Cli,
                Arg::Lit("mcp"),
            ],
            automatic: false,
            extra: &[],
            no_line_on: &[],
        }),
        link: None,
        block: Some(Block {
            kind: BlockKind::OpenCode,
            // U: the Windows path (`opencode debug paths config` prints it).
            files: &[
                (Os::Mac, "~/.config/opencode/opencode.json"),
                (Os::Linux, "~/.config/opencode/opencode.json"),
            ],
            opens_in: None,
            restart: Restart::Restart,
        }),
        notes: &[Note::OpenCodeTwo],
        client_names: &["opencode"], // U
    },
    App {
        id: "vscode",
        name: "VS Code",
        former: None,
        kind: Kind::Editor,
        icon: Icon::Editor,
        logo: None,
        // U: VS Code's docs were restructured on the day of the check; `--add-mcp` and the
        // link write the editor-managed file, which they now call deprecated. Check on a real
        // install before release.
        docs: &[
            "https://github.com/microsoft/vscode-docs/blob/main/docs/agent-customization/mcp-servers.md",
            "https://github.com/microsoft/vscode-docs/blob/main/docs/agents/reference/mcp-configuration.md",
            "https://github.com/microsoft/vscode-docs/blob/main/docs/configure/command-line.md",
        ],
        checked: CHECKED,
        detect: &[
            probe(MAC, What::Bundle("Visual Studio Code")),
            probe(
                WIN,
                What::Path("%LOCALAPPDATA%\\Programs\\Microsoft VS Code\\Code.exe"),
            ),
            probe(
                WIN,
                What::Path("%ProgramFiles%\\Microsoft VS Code\\Code.exe"),
            ),
            probe(LINUX, What::Program("code")),
        ],
        // On Windows `code` is `code.cmd`, which is not run: the link is used there.
        command: Some(Command {
            program: "code",
            args: &[Arg::Lit("--add-mcp"), Arg::VscodeJson],
            automatic: true,
            extra: &[probe(
                MAC,
                What::BundleFile("Visual Studio Code", "Contents/Resources/app/bin/code"),
            )],
            no_line_on: WIN,
        }),
        link: Some(LinkKind::Vscode),
        block: Some(Block {
            kind: BlockKind::VscodeFile,
            files: &[
                (Os::Mac, "~/.copilot/mcp-config.json"),
                (Os::Windows, "%USERPROFILE%\\.copilot\\mcp-config.json"),
                (Os::Linux, "~/.copilot/mcp-config.json"),
            ],
            opens_in: None,
            restart: Restart::Restart,
        }),
        notes: &[Note::CopilotShared],
        client_names: &["visual studio code", "vscode"], // U
    },
    App {
        id: "zed",
        name: "Zed",
        former: None,
        kind: Kind::Editor,
        icon: Icon::Editor,
        logo: None,
        docs: &[
            "https://zed.dev/docs/ai/mcp",
            "https://zed.dev/docs/configuring-zed",
        ],
        checked: CHECKED,
        // U: the Windows install folder.
        detect: &[
            probe(MAC, What::Bundle("Zed")),
            probe(ALL, What::Program("zed")),
            probe(ALL, What::Program("zeditor")),
            probe(ALL, What::Program("zedit")),
        ],
        command: None,
        link: None,
        block: Some(Block {
            kind: BlockKind::Zed,
            files: &[
                (Os::Mac, "~/.config/zed/settings.json"),
                // U: the Windows path.
                (Os::Windows, "%APPDATA%\\Zed\\settings.json"),
                (Os::Linux, "~/.config/zed/settings.json"),
            ],
            opens_in: Some("zed: open settings file"),
            restart: Restart::Restart,
        }),
        notes: &[],
        client_names: &["zed"], // U
    },
    // Any other app that starts a local MCP server: the generic block and the two plain facts.
    App {
        id: OTHER,
        name: "Another app",
        former: None,
        kind: Kind::Any,
        icon: Icon::Link,
        logo: None,
        docs: &["https://modelcontextprotocol.io/docs/develop/connect-local-servers"],
        checked: CHECKED,
        detect: &[],
        command: None,
        link: None,
        block: Some(Block {
            kind: BlockKind::McpServers,
            files: &[],
            opens_in: None,
            restart: Restart::Restart,
        }),
        notes: &[],
        client_names: &[],
    },
];

// ------------------------------------------------------------------------------- the builders

/// The entry with this id.
pub(crate) fn by_id(id: &str) -> Option<&'static App> {
    CATALOGUE.iter().find(|a| a.id == id)
}

impl App {
    pub(crate) fn is_other(&self) -> bool {
        self.id == OTHER
    }
}

/// The apps in the order the page shows them: by name, "Another app" last.
pub(crate) fn sorted() -> Vec<&'static App> {
    let mut apps: Vec<&App> = CATALOGUE.iter().collect();
    apps.sort_by_key(|a| (a.is_other(), a.name.to_lowercase()));
    apps
}

/// Letters and digits only, lower case: what two spellings of a name are compared by.
fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The paired client (by the name it gave) that stands for this app, if any. A hint only: the
/// name is self-declared, so nothing is ever granted, hidden or decided from it. The old name
/// of a renamed app counts.
pub(crate) fn paired_as<'a>(
    app: &App,
    client_names: impl Iterator<Item = &'a str>,
) -> Option<&'a str> {
    if app.is_other() {
        return None;
    }
    let mut known: Vec<String> = vec![norm(app.id), norm(app.name)];
    known.extend(app.former.map(norm));
    known.extend(app.client_names.iter().map(|n| norm(n)));
    let mut names = client_names;
    names.find(|n| {
        let n = norm(n);
        !n.is_empty() && known.contains(&n)
    })
}

/// The arguments the program is run with: one string each, never joined or split.
pub(crate) fn args(cmd: &Command, cli: &str) -> Vec<String> {
    cmd.args
        .iter()
        .map(|a| match a {
            Arg::Lit(s) => (*s).to_string(),
            Arg::Cli => cli.to_string(),
            Arg::VscodeJson => vscode_json(cli),
        })
        .collect()
}

/// The line to copy into a terminal, with the program's name as people type it. None where
/// the entry offers none on that system.
pub(crate) fn command_line(cmd: &Command, cli: &str, os: Os) -> Option<String> {
    if cmd.no_line_on.contains(&os) {
        return None;
    }
    let mut line = cmd.program.to_string();
    for a in args(cmd, cli) {
        line.push(' ');
        line.push_str(&quoted(&a, os.is_windows()));
    }
    Some(line)
}

/// The server as VS Code's `--add-mcp` and its link take it.
fn vscode_json(cli: &str) -> String {
    serde_json::json!({
        "name": "clipcraft", "type": "stdio", "command": cli, "args": ["mcp"],
    })
    .to_string()
}

fn pretty(value: &serde_json::Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// A TOML string: a literal one (no escapes, so a Windows path stays as it is) unless it has a
/// `'` or a control character.
fn toml_string(s: &str) -> String {
    if s.chars().any(|c| c == '\'' || c.is_control()) {
        // A JSON string is a valid TOML basic string.
        serde_json::to_string(s).unwrap_or_default()
    } else {
        format!("'{s}'")
    }
}

/// The text to put in the app's settings file.
pub(crate) fn block_text(kind: BlockKind, cli: &str) -> String {
    use serde_json::json;
    match kind {
        BlockKind::McpServers => servers_json(cli),
        BlockKind::Copilot => pretty(&json!({
            "mcpServers": { "clipcraft": {
                "type": "local", "command": cli, "args": ["mcp"], "tools": ["*"],
            } }
        })),
        BlockKind::VscodeFile => pretty(&json!({
            "mcpServers": { "clipcraft": {
                "type": "stdio", "command": cli, "args": ["mcp"], "tools": ["*"],
            } }
        })),
        BlockKind::Codex => format!(
            "[mcp_servers.clipcraft]\ncommand = {}\nargs = [\"mcp\"]\n",
            toml_string(cli)
        ),
        BlockKind::OpenCode => pretty(&json!({
            "mcp": { "clipcraft": { "type": "local", "command": [cli, "mcp"], "enabled": true } }
        })),
        BlockKind::Zed => pretty(&json!({
            "context_servers": { "clipcraft": { "command": cli, "args": ["mcp"], "env": {} } }
        })),
        // A JSON string is a valid YAML double-quoted string.
        BlockKind::Goose => format!(
            "extensions:\n  clipcraft:\n    name: ClipCraft\n    cmd: {}\n    args: [mcp]\n    enabled: true\n    type: stdio\n    timeout: 300\n",
            serde_json::to_string(cli).unwrap_or_default()
        ),
        BlockKind::Cline => pretty(&json!({
            "mcpServers": { "clipcraft": {
                "command": cli, "args": ["mcp"], "disabled": false, "autoApprove": [],
            } }
        })),
    }
}

impl Block {
    /// The file as shown on this system.
    pub(crate) fn file(&self, os: Os) -> Option<&'static str> {
        self.files.iter().find(|(o, _)| *o == os).map(|(_, f)| *f)
    }
}

/// The scheme an app link must start with to be opened.
pub(crate) const fn link_scheme(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::Cursor => "cursor://anysphere.cursor-deeplink/mcp/install?",
        LinkKind::LmStudio => "lmstudio://add_mcp?",
        LinkKind::Vscode => "vscode:mcp/install?",
    }
}

/// Every scheme prefix an app link may start with.
pub(crate) fn link_schemes() -> [&'static str; 3] {
    [
        link_scheme(LinkKind::Cursor),
        link_scheme(LinkKind::LmStudio),
        link_scheme(LinkKind::Vscode),
    ]
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The app's own link that adds ClipCraft's server, built only from the table and `cli`.
pub(crate) fn link_url(kind: LinkKind, cli: &str) -> String {
    let config = || {
        let json = format!(
            "{{\"command\":{},\"args\":[\"mcp\"]}}",
            serde_json::to_string(cli).unwrap_or_default()
        );
        percent_encode(&base64::engine::general_purpose::STANDARD.encode(json))
    };
    match kind {
        LinkKind::Cursor | LinkKind::LmStudio => {
            format!("{}name=clipcraft&config={}", link_scheme(kind), config())
        }
        LinkKind::Vscode => format!("{}{}", link_scheme(kind), percent_encode(&vscode_json(cli))),
    }
}

#[cfg(test)]
mod tests;
