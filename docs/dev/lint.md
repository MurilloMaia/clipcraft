# Source rules (ast-grep)

A few of ClipCraft's code rules are checked by [ast-grep](https://ast-grep.github.io/) rather
than by clippy: they are about how ClipCraft starts programs, reads arguments and reads keys,
which clippy has no lint for. The rules, their tests and the config live in `lint/ast-grep/`; the CI job
is `.github/workflows/ast-grep.yml` ("ast-grep rules"). The rules are ClipCraft's own, written
for this repository.

| Rule | Severity | What it reports |
| --- | --- | --- |
| `args-os` | error | `std::env::args()` and `env::args()`: they panic on an argument that is not valid Unicode (#283). Use `args_os()`. |
| `string-error` | error | `Result<_, String>` anywhere: a return type, a `type` alias, a nested type. Use a typed `thiserror` error. |
| `no-script-host` | error | `Command::new` of `cmd`, `powershell`, `pwsh`, `rundll32`, `osascript`, `wscript`, `cscript` or `mshta` (any case, with or without `.exe` or a directory). |
| `no-shell-c` | error | `Command::new("sh" \| "bash" \| "zsh" \| "dash" \| "ash" \| "ksh")` followed by `-c` (`.arg("-c")` or `.args(["-c", ...])`, also `-lc`). `apps/clipcraft/src/update_install.rs` and its tests (`update_install/tests.rs`) are excluded: the update swap helper runs a script fixed at compile time with the paths as positional arguments (see [AGENTS.md](../../AGENTS.md), "Starting other programs"). |
| `no-raw-key` | error | `consume_key`, `consume_shortcut` and `key_pressed` outside `keymap.rs` and test code (a `mod tests`, `tests.rs`, `tests/`; #376): a shortcut is an action of `crates/clipcraft-keymap` and is read with `keymap::take`, `take_in` or `pressed_in`, so a person can change it. A text row's own Enter and a control's own arrows are marked on the line with `// ast-grep-ignore: no-raw-key (why)`. |
| `no-inline-test-module` | error | An inline `mod name { ... }` that carries `#[cfg(test)]` (or `cfg(all(test, ...))`), in `apps/` and `crates/` (#407): a module's tests are in `<module>/tests.rs` or `<module>/tests/`, declared with `#[cfg(test)] mod tests;` ([docs/dev/testing.md](testing.md#where-a-test-goes)). A `mod name;` declaration and `cfg(not(test))` are not reported. |

A warning is printed and the job still passes; an error fails the job.

## Run it locally

Install the version CI uses (see `AST_GREP_VERSION` in the workflow). Download the zip for
your system from the [releases page](https://github.com/ast-grep/ast-grep/releases), or use a
package manager (`brew install ast-grep`); the binary is called `ast-grep` (`sg` is a
deprecated alias). Run from the repository root:

```sh
# The rules' own tests (valid and invalid snippets):
ast-grep test --config lint/ast-grep/sgconfig.yml --skip-snapshot-tests

# The rules over the code, as CI does:
ast-grep scan --config lint/ast-grep/sgconfig.yml apps crates

# One rule, one line per finding:
ast-grep scan --config lint/ast-grep/sgconfig.yml --filter string-error --report-style short apps crates
```

Paths in a rule's `ignores` are relative to the directory you run from, so run from the
repository root.

## Add or change a rule

1. Add `lint/ast-grep/rules/<id>.yml` with `id`, `language: rust`, `severity`, a `message` that
   says what to do instead, and a `note` that says why. Start at `warning` when the code
   already has hits; make it `error` once there are none, so the job fails on a new violation.
2. Add `lint/ast-grep/rule-tests/<id>-test.yml` with `id`, `valid` snippets (code the rule must
   leave alone, including near misses) and `invalid` snippets (code it must report).
3. Run `ast-grep test` and `ast-grep scan` (above) and note the counts in the pull request.
4. Add the rule to the table above and, if it is a convention, to the "Conventions" list in
   [AGENTS.md](../../AGENTS.md).

Hints: a type such as `Result<$T, String>` is not a valid pattern on its own, so write it as a
`pattern` object with a `context` (`fn f() -> Result<$T, String> {}`) and a `selector`. A call
with a literal argument is easiest to match by kind and regex (see `no-script-host.yml`),
because a pattern for `Command::new("x")` does not match `std::process::Command::new("x")`.

To allow one site, prefer a comment on the line above it, `// ast-grep-ignore: <rule-id>`, with
the reason next to it. A whole file goes in the rule's `ignores` list, with the reason in the
rule's `note`; keep that list as short as the AGENTS.md exceptions.

## The CI job

- It runs on pull requests and on pushes to `main`, and skips the work (but still reports
  success) for docs-only changes, using `scripts/ci-code-changed.sh` as `ci.yml` does.
- ast-grep is downloaded from its GitHub release at a pinned version and checked against a
  pinned SHA-256 before it runs: no install script, no `cargo install`. To update, change
  `AST_GREP_VERSION` and `AST_GREP_SHA256` in the workflow together.
- The token is read-only, checkout keeps no credentials, and nothing from the event reaches a
  script except through `env`.
- "ast-grep rules" is a required check on `main` (since 2026-12-07).
