> **Historical (2026-11-26 to 2026-12-07), not maintained.** The owner's checklist for switching the
> repository from private to public. The repository went public with 0.8.0 (2026-11-29). Kept as a
> record; see the [docs index](../README.md) for current documents.

# Public readiness checklist

What to do before the repository `MurilloMaia/clipcraft` is switched from private to public.
Everything here is for the owner; delete this file (or keep it as a record) once it is done.

## 1. History and personal data

Scanned again on 2026-11-28 over every commit reachable from any ref of a mirror clone of
`origin` (all branches plus every pull request head: 355 commits), and over the text of all
193 issues and pull requests with their comments.

- [x] **gitleaks** (`ghcr.io/gitleaks/gitleaks`, `detect --log-opts=--all`): one finding, a
      false positive: the made-up key `0123456789abcdef-fedcba9876543210` in the test
      `an_unreadable_fingerprint_key_is_kept_with_its_fingerprints` (`apps/clipcraft/src/store.rs`). It is
      listed in [.gitleaksignore](../../.gitleaksignore).
- [x] **TruffleHog 3** (`git file://…`): 0 verified and 0 unverified secrets.
- [x] **Manual grep of every revision** for private-key blocks, token prefixes (`ghp_`,
      `github_pat_`, `sk-`, `AKIA`, `AIza`, `xox?-`), key and certificate files (`.p12`, `.p8`,
      `.pem`, `.key`, `.env`, keychains), `/Users/…` paths and e-mail addresses:
  - The only token-like strings are the fake test values `ghp_abcdefghijklmnop1234` and
    `ghp_sampleSAMPLEsample0000`.
  - No key, certificate, keychain or `.env` file was ever committed. `security find-identity`
    appears only in the local-signing script and its documentation.
  - No `/Users/…` path in any revision. `murillomaia` appears only in the bundle identifier
    `io.github.murillomaia.clipcraft`.
  - E-mail addresses in file contents come from the bundled fonts' license files or
    `someone@example.com`.
  - Issue #188 mentions a macOS temporary folder (`/var/folders/…/T/tours-audit/`). It holds
    no user name; edit it out if you like.
- [x] **Screenshots and design files** (`docs/images/`, `docs/wireframes/png/`, the FigCraft
      file): sample data only.
- [x] **Large files:** the biggest blob is the 1.3 MB FigCraft file; the whole history packs
      to about 47 MB.
- [x] **Personal e-mail in commit metadata: kept, by decision.** 242 commits use a personal
      address as author and committer; the rest use the GitHub `noreply` address. One commit
      reachable only from a pull request head (`1df1af8`, a merge) has the placeholder author
      `reviewer <r@x>`. History is not rewritten. Use the `noreply` address in
      `git config user.email` from now on, and turn on GitHub → Settings → Emails → "Block
      command line pushes that expose my email".

To run the scan again:

```bash
docker run --rm -v "$PWD":/repo ghcr.io/gitleaks/gitleaks:latest detect --source /repo --log-opts=--all --redact -v
git log --all --format='%an <%ae> | %cn <%ce>' | sort | uniq -c
```

## 2. Files to fill in

- [x] **Code of Conduct contact.** [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md) sends reports
      to GitHub's private reporting form or to `@MurilloMaia` on GitHub. No e-mail address is
      published. Private vulnerability reporting must be on (section 3) for the form to work.
- [ ] **Security response time.** [SECURITY.md](../../SECURITY.md) promises an acknowledgement
      within 7 days. Change it if that is not realistic.
- [x] **Sponsorship.** The placeholder `.github/FUNDING.yml` was removed. Add one back to show
      a Sponsor button.

## 3. GitHub settings

- [ ] **Turn on private vulnerability reporting:** Settings → Code security → Private
      vulnerability reporting → Enable. [SECURITY.md](../../SECURITY.md) and the issue forms
      link to it, and the link only works once this is on.
- [ ] **Description:** for example "A private, keyboard-first clipboard manager for macOS,
      Windows and Linux, written in Rust with egui." Website: the project site,
      `https://murillomaia.github.io/clipcraft/` (section 5), once it is deployed.
- [ ] **Topics:** for example `clipboard-manager`, `clipboard`, `rust`, `egui`, `macos`,
      `windows`, `linux`, `privacy`, `snippets`, `productivity`, `desktop-app`.
- [ ] **Social preview image:** upload [docs/images/social-preview.png](../images/social-preview.png)
      (1280×640) under Settings → General → Social preview. GitHub has no API for this.
- [x] **Features:** Issues on. Discussions on since 2026-12-02; the issue forms' chooser links
      to its Q&A category (`.github/ISSUE_TEMPLATE/config.yml`).
- [ ] **Labels:** the issue forms add `bug` and `enhancement`. Check both labels exist.
- [ ] **Branch protection for `main`:** require a pull request, and the CI checks once
      Actions is back on. Block force-pushes.
      On docs-only changes those checks still report, as quick successes: ci.yml's `changes`
      job skips the build steps, not the jobs (scripts/ci-code-changed.sh), so never put a
      `paths-ignore` on ci.yml, or a required check would wait forever.
      [.github/CODEOWNERS](../../.github/CODEOWNERS) makes `@MurilloMaia` the default reviewer;
      "Require review from Code Owners" is optional for a single maintainer.
- [ ] **Code security:** turn on secret scanning with push protection, Dependabot alerts and
      the dependency graph (free for public repositories). Renovate stays the update bot, so
      Dependabot version updates can stay off.
- [x] **Project board:** the roadmap project (`users/MurilloMaia/projects/3`), linked from
      [ROADMAP.md](../../ROADMAP.md), is public since 2026-12-02.

### Done on 2026-12-02

- [x] Discussions enabled (categories: Announcements, General, Ideas, Polls, Q&A, Show and
      tell).
- [x] Homepage set to the latest release (`releases/latest`).
- [x] Immutable releases on: a published release's assets and tag cannot be changed.
- [x] Ruleset `release tags` protects `v*` tags.
- [x] Signed commits required on `main` (squash merges are signed by GitHub).
- [x] Required checks on `main`: rustfmt, cargo-deny, MSRV, and Build and test on Windows and
      Ubuntu. macOS builds and tests in its own best-effort workflow (`macos.yml`, on `main`, weekly
      and by hand), outside `CI`, so it can never block a merge or turn `CI` red: macOS is the maintainer's own platform, every change is built and
      tested on a Mac before its pull request is opened, and hosted macOS runners can queue for
      a long time.
- [x] Roadmap project board #3 made public.

## 4. Community files

On 2026-12-02 these joined the README, CONTRIBUTING, Code of Conduct, SECURITY, CODEOWNERS,
issue forms, pull request template, CHANGELOG, licences and ARCHITECTURE.md:

- [x] [SUPPORT.md](../../SUPPORT.md): where questions, bugs, feature requests and security
      reports go. GitHub links it from the issue chooser. Linked from README and CONTRIBUTING.
- [x] "Ask a question" link (Discussions → Q&A) in
      [.github/ISSUE_TEMPLATE/config.yml](../../.github/ISSUE_TEMPLATE/config.yml).
- [x] [CITATION.cff](../../CITATION.cff) (CFF 1.2.0, checked with `cffconvert --validate`):
      GitHub shows "Cite this repository". Update `version` and `date-released` with each
      release.
- [x] OpenSSF Scorecard and CodeQL badges in [README.md](../../README.md).
- [x] [docs/images/social-preview.png](../images/social-preview.png), 1280×640; upload it by
      hand (section 3).

## 5. GitHub Actions

- [ ] **Turn Actions back on** (Settings → Actions → General). Then:
  - The CI badge at the top of [README.md](../../README.md) is already on; it shows "no status"
    until the first run on `main`.
  - For a public repository, set "Fork pull request workflows" to require approval for
    first-time contributors, and keep the default `GITHUB_TOKEN` permission read-only.
  - `release.yml` passes only the named Apple signing secrets to `package.yml` (no
    `secrets: inherit`), and only on a tag push. Secrets are never passed to workflows
    started from forks, but check this again before adding any.

- [ ] **Project website on GitHub Pages:** Settings → Pages → Build and deployment → Source:
      **GitHub Actions**. [pages.yml](../../.github/workflows/pages.yml) then builds `site/` (the
      hand-written page in `site/src/`, plus screenshots, icons and fonts copied from
      `docs/images/` and `assets/` by `site/build.sh`), checks it offline with `site/check.py`,
      and deploys it to <https://murillomaia.github.io/clipcraft/> on every push to `main` that
      touches them. Pull requests only build and check. Run the first deploy by hand
      (Actions → Pages → Run workflow), then set the repository's Website to the site.

## 6. Signing

The macOS and Windows builds are unsigned, and the README says so and explains how to open
them. Before the first public release, decide:

- [ ] **macOS ([#55](https://github.com/MurilloMaia/clipcraft/issues/55)):** an Apple Developer account (paid, yearly) for a Developer ID
      certificate and notarization. Without it, users must use "Open Anyway". Releases are
      signed with the project's self-signed certificate meanwhile, so permissions should
      carry over between updates. The scripts are ready:
      [macos-signing.md](../release/macos-signing.md).
- [ ] **Windows ([#56](https://github.com/MurilloMaia/clipcraft/issues/56)):** a code-signing certificate, or a service such as Azure Trusted
      Signing or SignPath (free for some open-source projects). Without it, SmartScreen warns
      on every download.
- [ ] Or publish unsigned builds for now and say so in the release notes, as the README
      already does.

## 7. Before the first public release

- [ ] Publish a release, so the README's install steps, the update check and the Releases
      link have something to point at. Until then, the README sends people to build from
      source.
- [ ] Check the installer file names in [README.md](../../README.md#install) against the real
      release assets.
- [ ] Consider adding `rust-version` to `Cargo.toml` after checking the oldest Rust that
      builds ClipCraft. egui 0.37 needs at least 1.95, which is what the README and
      CONTRIBUTING say today.

## 8. OpenSSF Scorecard

[scorecard.yml](../../.github/workflows/scorecard.yml) runs the checks and puts each low score in
the Security tab as a code-scanning alert. State on 2026-11-29:

- [x] **SAST:** [codeql.yml](../../.github/workflows/codeql.yml) runs CodeQL on the Rust code and
      on the workflows (build-mode `none`) for pushes and pull requests to `main`, and weekly.
- [x] **Vulnerabilities:** the four "unmaintained" notices that `deny.toml` already ignores
      (RUSTSEC-2026-0192, -0370, -0371, -0372; #84) are ignored in
      [osv-scanner.toml](../../osv-scanner.toml) too, with the same reasons, and in
      [fuzz/osv-scanner.toml](../../fuzz/osv-scanner.toml) and
      [apps/clipcraft/keyring-compat/osv-scanner.toml](../../apps/clipcraft/keyring-compat/osv-scanner.toml)
      (only the zbus crates) for those crates' own `Cargo.lock` files (OSV-Scanner reads only
      the file next to each lockfile). Keep all four lists in sync.
- [x] **CodeQL alerts:** the first scan's 11 alerts were reviewed on 2026-12-02 and dismissed
      with a reason on each: `rust/hard-coded-cryptographic-value` on egui widget `id_salt`
      strings and on the zeroed buffer that `secrets::fingerprint` fills with the per-install
      key from `getrandom` (false positives), and `rust/cleartext-logging` on `assert!`
      messages in `#[cfg(test)]` code and in the keyring-compat CI harness (test code).
- [x] **Fuzzing:** cargo-fuzz (libFuzzer) targets in [fuzz/](../../fuzz/README.md) for the
      parsers of outside input: `import_snippets` (snippet exports, backups and Clipy's XML),
      `settings_file` (`settings.json`), `release_json` (the update check's GitHub answer
      and asset choice) and `sha256sums` (a release's `SHA256SUMS.txt`); `color` is next to its crate in
      `crates/clipcraft-color/fuzz`.
      [fuzz.yml](../../.github/workflows/fuzz.yml) runs each for 90 seconds on pull requests
      that touch them and every week; `cargo test` runs the seed corpora.

Low on purpose, or fixes itself:

- **Code-Review and Branch-Protection (approvals):** there is one maintainer, and GitHub does
  not let the owner approve their own pull request, so required approvals stay at 0. Both go
  up when a second maintainer reviews.
- **Maintained:** Scorecard scores 0 for a repository younger than 90 days. It rises on its
  own with regular commits and issue activity.
- **CII-Best-Practices:** needs the owner to register the project at
  [bestpractices.dev](https://www.bestpractices.dev) and fill in the questionnaire.
- **CI-Tests:** counts recent merged pull requests that ran CI. It rises as pull requests
  merge with Actions on.

## 9. Already fine to publish

- **Design and wireframes.** [docs/wireframes/](../wireframes/README.md) (the Slate design, its
  FigCraft file, 104 PNG frames, contrast tables and the scripts that build them),
  [docs/specs/](../specs/slate.md) and [design/](redesign-brief-2026-11.md) (the brief, the earlier
  "Cryo Console" spec, the UX review, the roadmap and the privacy logic) contain no personal
  data, credentials or local paths. They show how the app was designed and reviewed, which is
  a good thing to have in a portfolio. `docs/archive/redesign-brief-2026-11.md` is written as a prompt for a design
  assistant; keep it or remove it as you prefer.
- **Fonts.** Inter, DejaVu and Noto are under licenses that allow redistribution, and their
  license files ship next to them in `assets/fonts/`.
- **Licenses.** `LICENSE-MIT` and `LICENSE-APACHE` are in place, and `Cargo.toml` says
  `MIT OR Apache-2.0`.
- **Update check.** While the repository is private, the update check gets a 404 and shows
  "No update information is published yet". Once it is public and a release is published, the
  check starts working with no app change ([updates.md](../user/updates.md)).
