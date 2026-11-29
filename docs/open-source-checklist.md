# Public readiness checklist

What to do before the repository `MurilloMaia/clipcraft` is switched from private to public.
Everything here is for the owner; delete this file (or keep it as a record) once it is done.

## 1. History and personal data

A scan was run on 2026-11-26 over all 57 commits on every branch fetched from `origin`.

- [x] **gitleaks 8.30.1** (`gitleaks git --log-opts="--all" --redact .`): no leaks found.
- [x] **Manual grep of the full history** (`git log --all -p`, every added line, plus every
      commit message) for token prefixes (`ghp_`, `github_pat_`, `sk-`, `sk_live_`, `AKIA`,
      `AIza`, `xoxb-`, `glpat-`), private-key blocks, `password = "…"`-style assignments,
      Apple Developer ID / team IDs, and local paths (`/Users/…`, `/home/…`,
      `/private/tmp`, `/var/folders`):
  - The only token-like strings are the fake test values `ghp_abcdefghijklmnop1234` and
    `ghp_sampleSAMPLEsample0000` (sample data and a detection test). They are not real.
  - No local paths, keys, certificates or signing identities. No `.pem`, `.p12`, `.p8` or
    `.env` file was ever committed.
  - The e-mail addresses in file contents are all from the bundled fonts' license files (the
    DejaVu and Noto authors) or `someone@example.com`.
- [x] **Issue and pull request text** (all 79 issues and 44 pull requests, with their
      comments): no e-mail addresses, local paths or tokens.
- [ ] **Decide about your personal e-mail address in commit metadata.** 13 of the 57 commits
      have a personal (non-`noreply`) e-mail address as author and committer, and one commit
      message carries it in a `Co-authored-by:` line. The other commits use the GitHub
      `noreply` address. Once the repository is public, anyone can read these addresses with
      `git log`. The options are:
  - Accept it (common, and the simplest).
  - Rewrite those commits with `git filter-repo --mailmap` to use the `noreply` address. This
    changes every commit hash after the first rewritten one, breaks links to old commits, and
    needs a force-push to `main`, so do it only before going public, if at all.
  - Either way, set GitHub → Settings → Emails → "Keep my email addresses private" and
    "Block command line pushes that expose my email", and use the `noreply` address in
    `git config user.email` from now on.

To run the scan again:

```bash
gitleaks git --log-opts="--all" --redact .
git log --all --format='%an <%ae> | %cn <%ce>' | sort | uniq -c
```

## 2. Files to fill in

- [ ] **Code of Conduct contact.** Replace `[TODO: CONDUCT CONTACT ADDRESS]` in
      [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md) with an address you will watch. A
      dedicated alias is better than a personal inbox.
- [ ] **Security response time.** [SECURITY.md](../SECURITY.md) promises an acknowledgement
      within 7 days. Change it if that is not realistic.
- [ ] **Sponsorship (optional).** [.github/FUNDING.yml](../.github/FUNDING.yml) is all
      comments. Uncomment a line to show a Sponsor button, or delete the file.

## 3. GitHub settings

- [ ] **Turn on private vulnerability reporting:** Settings → Code security → Private
      vulnerability reporting → Enable. [SECURITY.md](../SECURITY.md) and the issue forms
      link to it, and the link only works once this is on.
- [ ] **Description:** for example "A private, keyboard-first clipboard manager for macOS,
      Windows and Linux, written in Rust with egui." Website: leave empty, or the Releases page.
- [ ] **Topics:** for example `clipboard-manager`, `clipboard`, `rust`, `egui`, `macos`,
      `windows`, `linux`, `privacy`, `snippets`, `productivity`, `desktop-app`.
- [ ] **Social preview image:** Settings → General → Social preview. `docs/images/history-dark.png`
      works (GitHub asks for at least 640×320, ideally 1280×640).
- [ ] **Features:** keep Issues on. Decide on Discussions (if you turn it on, add a "Questions"
      link to `.github/ISSUE_TEMPLATE/config.yml`). Turn off Wiki and Projects if unused.
- [ ] **Labels:** the issue forms add `bug` and `enhancement`. Check both labels exist.
- [ ] **Branch protection for `main`:** require a pull request, and the CI checks once
      Actions is back on. Block force-pushes.
- [ ] **Project board:** [design/roadmap.md](../design/roadmap.md) links to a user project
      (`users/MurilloMaia/projects/3`). Make that project public too, or remove the link.

## 4. GitHub Actions

- [ ] **Turn Actions back on** (Settings → Actions → General). Then:
  - Uncomment the CI badge at the top of [README.md](../README.md).
  - For a public repository, set "Fork pull request workflows" to require approval for
    first-time contributors, and keep the default `GITHUB_TOKEN` permission read-only.
  - `release.yml` passes only the named Apple signing secrets to `package.yml` (no
    `secrets: inherit`), and only on a tag push. Secrets are never passed to workflows
    started from forks, but check this again before adding any.

## 5. Signing

The macOS and Windows builds are unsigned, and the README says so and explains how to open
them. Before the first public release, decide:

- [ ] **macOS ([#55](https://github.com/MurilloMaia/clipcraft/issues/55)):** an Apple Developer account (paid, yearly) for a Developer ID
      certificate and notarization. Without it, users must use "Open Anyway", and macOS may
      ask for the Accessibility and keychain permissions again after updates. The scripts are
      ready: [macos-signing.md](macos-signing.md).
- [ ] **Windows ([#56](https://github.com/MurilloMaia/clipcraft/issues/56)):** a code-signing certificate, or a service such as Azure Trusted
      Signing or SignPath (free for some open-source projects). Without it, SmartScreen warns
      on every download.
- [ ] Or publish unsigned builds for now and say so in the release notes, as the README
      already does.

## 6. Before the first public release

- [ ] Publish a release, so the README's install steps, the update check and the Releases
      link have something to point at. Until then, the README sends people to build from
      source.
- [ ] Check the installer file names in [README.md](../README.md#install) against the real
      release assets.
- [ ] Consider adding `rust-version` to `Cargo.toml` after checking the oldest Rust that
      builds ClipCraft. egui 0.37 needs at least 1.95, which is what the README and
      CONTRIBUTING say today.

## 7. Already fine to publish

- **Design and wireframes.** [docs/wireframes/](wireframes/README.md) (the Slate design, its
  FigCraft file, 104 PNG frames, contrast tables and the scripts that build them),
  [docs/specs/](specs/slate.md) and [design/](../design/roadmap.md) (the brief, the earlier
  "Cryo Console" spec, the UX review, the roadmap and the privacy logic) contain no personal
  data, credentials or local paths. They show how the app was designed and reviewed, which is
  a good thing to have in a portfolio. `design/brief.md` is written as a prompt for a design
  assistant; keep it or remove it as you prefer.
- **Fonts.** Inter, DejaVu and Noto are under licenses that allow redistribution, and their
  license files ship next to them in `assets/fonts/`.
- **Licenses.** `LICENSE-MIT` and `LICENSE-APACHE` are in place, and `Cargo.toml` says
  `MIT OR Apache-2.0`.
- **Update check.** While the repository is private, the update check gets a 404 and shows
  "No update information is published yet". Once it is public and a release is published, the
  check starts working with no app change ([updates.md](updates.md)).
