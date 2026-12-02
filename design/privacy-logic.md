# How ClipCraft handles passwords, cards, keys, temporary items and secrets

This is new in ClipCraft; classic clipboard managers keep everything you copy.

## 1. Spotting sensitive text (every time you copy)

ClipCraft watches the clipboard about twice a second. When new text appears it runs these checks, in this order. The first one that matches decides the type. Text longer than 4096 characters is never checked.

1. **Card number**
   - Contains only digits, spaces and dashes, with 13 to 19 digits in total.
   - Passes the Luhn checksum, the check-digit rule every real card number follows.
   - This means "4111 1111 1111 1111" counts, but a random 16-digit order number almost never does.
2. **Secret key**
   - A private-key block (`-----BEGIN … PRIVATE KEY-----`), or
   - one unbroken word of 16+ characters that starts with a known key prefix: `sk-`, `sk_live_`, `rk_live_`, `ghp_`, `gho_`, `ghs_`, `github_pat_`, `glpat-`, `xoxb-`, `xoxp-`, `AIza`, `AKIA`, or
   - a login token (JWT): starts with `eyJ` and has three dot-separated parts.
3. **Password-like**
   - One word (no spaces), 8 to 64 characters long.
   - Mixes at least 3 of 4 kinds of character: lowercase, UPPERCASE, digits, symbols. At least one must be a digit or a symbol.
   - Ignored if it looks like a web link, a file path, an e-mail address or a piece of code (`()`, `::`, `->`, `{`, `;`…).
4. **Marked by the app it came from** (macOS only)
   - Password managers tag what they copy as *confidential*. Settings → Types decides what happens to that: keep it as temporary, don't save it, or save it normally.
   - A confidential *picture* can't be temporary, so it is saved only with "save it normally"; otherwise it is left out and never written to `images/`.
   - Copies tagged *short-lived* (such as auto-generated one-time codes) are never saved.

You can always fix a wrong guess: **⏱ Make temporary** on any item, or **Keep it (not temporary)** on a flagged one.

What happens to spotted text depends on Settings → Privacy & secrets: **Make them temporary** (the default), **Don't record them at all**, or **Keep them, just hidden**.

## 2. Temporary items

- When copied, the item gets a removal time: the copy time plus the time chosen in Settings (60 s by default, from 10 s up to 1 h).
- The history shows a countdown ring. It turns red in the last 10 seconds.
- The clipboard watcher checks every half second. When the time is up it removes the item, even if the window is hidden.
- With **Also wipe them from the clipboard** on, it also clears the system clipboard if the clipboard still holds that same text.
- Quitting (or **Restart to update**) wipes the clipboard too if it still holds a temporary item, a secret waiting to be wiped, or an item that just expired (with the same option on), since nothing would wipe it later.
- Temporary and hidden items are **never written to disk**, so they vanish when ClipCraft quits.
- Their contents stay hidden (`•••• •••• •••• 1111`, `•••••••• (13 chars)`) until you press **Show**. Search matches only their type, never their contents.
- Pinning one stops the countdown, but it still isn't saved to disk.

## 3. Secrets

- **Save to Secrets…** stores the value in your system's secure vault:
  - macOS Keychain, Windows Credential Manager, or Linux Secret Service.
  - The vault entry uses service "ClipCraft" and the account `secret-<number>`.
- ClipCraft's own files keep only the **name**, the dates, the use count and a fingerprint (explained below).
- In the history and the menu-bar menu a secret shows only as **🔒 name ••••••**. Saving turns the original history item into that line, in place.
- **Copying a secret**:
  - The copy never enters the history.
  - With the wipe option on, the clipboard is cleared again after the temporary time.
- **Recognising copies**:
  - Each secret has a *fingerprint*: a scrambled 64-bit summary made with a random key.
  - That key is kept in ClipCraft's folder as `fingerprint.key`, readable only by your account.
  - When you copy text whose fingerprint matches a secret (spaces around it are ignored), the history shows the 🔒 name instead of the text.
- **No password prompt at start-up**: starting ClipCraft never opens the vault. The vault is opened only when you save, use, show or delete a secret.
- **Trade-off**: because the fingerprint key and the fingerprints are both on disk, someone with access to your files could test guesses against a short secret. The values themselves never leave the vault.

## 4. What is left on disk

- ClipCraft's folder lets only your account in (0700 on macOS and Linux), and every file it writes there is readable only by you (0600): `history.db` and its `-wal`/`-shm` files, pictures, the JSON files, `fingerprint.key`. An existing folder is tightened at start. Exports and backups are written the same way. On Windows your `%APPDATA%` folder already keeps other accounts out.
- `history.db` overwrites deleted rows with zeros (`PRAGMA secure_delete`).
- After **Save to Secrets**, **Make temporary** and on quit, the database's write-ahead log is folded in and emptied, so old copies of the text don't stay in it. After **Clear history** the database file is also rebuilt (`VACUUM`), so nothing that was cleared is left in it. This runs on the save thread.
- **Out of reach**: copies made outside ClipCraft's files — Time Machine or other backups taken earlier, file-system snapshots, and blocks an SSD keeps after a file is rewritten — can't be erased by the app.

## Where it lives in the code

| Part | File | What it does |
|---|---|---|
| Detection | `src/store.rs` | `detect_sensitive`, `is_card_number`, `is_secret_key`, `is_password_like` |
| Confidential marks | `src/platform.rs` | `clipboard_marks` |
| Temporary items | `src/store.rs` | `add_text_marked` sets the removal time; `expire` removes it |
| Clipboard wiping | `src/monitor.rs`, `src/app.rs` | Clears the clipboard after an item expires; `wipe_clipboard_on_quit` |
| Deleted data on disk | `src/db.rs`, `src/save.rs` | `secure_delete`, `HistoryDb::scrub`, `Store::request_scrub` |
| File permissions | `src/private.rs` | Owner-only folder and files |
| Secrets | `src/secrets.rs` | Vault access and fingerprints |
| Secret entries in the history | `src/store.rs` | `add_secret`, `read_secret`, `absorb_plain_copies` |
| Secret screens | `src/secrets_ui.rs` | Secrets screens and the save dialog |
