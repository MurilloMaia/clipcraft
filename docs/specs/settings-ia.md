# Settings: where things are

How Settings is organised, and why. Written from an audit of the thirteen flat sections ClipCraft
had up to 0.13.0 (every section rendered with `--screenshot`, light and dark, and every control
listed). It changes layout and wording only: `settings.json` keeps every field, name and meaning.

## 1. What the audit found

What people come to Settings for, and where they had to look:

| A person wants to… | Where it was | Problem |
| --- | --- | --- |
| Clear the history, or stop it growing | General (limit, automatic deletion), Menu bar ("Ask before clearing"), Advanced ("Also clear the system clipboard"), Privacy & secrets (the "Clear history…" button) | One topic in four sections |
| Decide what is never saved | Types (kinds, confidential copies), Exclude apps (apps, and text patterns that have nothing to do with apps), Privacy & secrets (passwords, cards, keys), Advanced ("Skip one copy", a note with no control) | Four sections, and "Exclude apps" hid the text rules |
| Change how pasting works | General → Behavior (paste automatically, hide the window, `{cursor}`, what goes between items), Types → Formatting (paste with the formatting) | Two sections, under titles that do not say "paste" |
| Turn the update check off | Privacy & secrets → Network | The "Check for updates" button and the version are in About |
| Export the history | Privacy & secrets → Your data | Backup & import had an "Export" group holding only a sentence that sent you there |
| Reset ClipCraft | Advanced → Start over | The backup a reset offers is in Backup & import |
| Change what ⌥ and ⇧ do while choosing | Advanced | Shortcuts describes both keys and said "Turn them on in Advanced" |

Other findings:

- **General was a junk drawer**: six groups, about 1 500 points tall, with a group called
  "Behavior". Half of it was the history's size and order.
- **Advanced was a leftover**: four unrelated groups, one of them text only.
- **Names in the builder's terms**: "Types", "Behavior", "Network", "Recognise", "Tidying",
  "Your data" (a folder path).
- **A permanent "NEW" badge** on the Privacy & secrets title. It marks nothing new.
- **Thirteen items in one list** with no grouping; related sections were not neighbours
  (Shortcuts between Exclude apps and Privacy; Help and About after Advanced).
- Keyboard, focus and contrast: the sections' controls already had names, roles and visible
  focus. No defect found there; the new sidebar headings are checked against the same rules (§4).

## 2. The new structure

One more level: the fourteen sections sit under four headings in the sidebar (and in the narrow
layout's section menu). A heading is a label, not a stop: `⌥⌘↑ ↓`, Tab and the arrows move
through the sections as before.

```
App
  General            Shortcut · Search · Startup · Window
  Appearance         (preview) · Language · Theme · Effects · Layout
  Pop-up             Position · Items · Show · Snippet description · Keys in the pop-up
  Menu bar / Tray    Icon · Items · Menu items · Previews · When a copy is saved
  Shortcuts          From any app · Moving through the list · While choosing an item ·
                     Discover them · Using an item · the key list
Copy and paste
  History & clearing How much to keep (limit, age) · Order · Automatic deletion · Clear history
  Content types      Save to history · Text in pictures · Code · Colors ·
                     Dates, numbers and addresses
  Pasting            After choosing an item · Formatting · Several items at once · Snippets
Privacy and access
  Privacy & secrets  Temporary items · Sensitive text · Text rules (Don't save, Sensitive, AI only; #367) ·
                     Confidential copies · Secrets · Screen sharing · How ClipCraft spots sensitive text
  Exclusions         Apps · Skip one copy (the text group moved to Text rules, #367)
  AI tools           (unchanged)
Data and help
  Backup & data      Back up · Automatic backups (#328) · Restore · Import from another app · Export · Storage ·
                     Start over · History file (only when the history can't be read)
  Help               (unchanged)
  About              Updates now holds "Check for updates automatically"
```

The order inside a page goes from what most people change to what few do, and a page never
points at another page for a control it could hold.

## 3. What moves, and why

| Control or group | From | To | Why |
| --- | --- | --- | --- |
| History limit; Sort history by; Pinned items; Copying the same thing; Automatic deletion | General | **History & clearing** (new) | The history's size and order are one topic, and General becomes short. "Remove items older than" sits beside the limit: both say how much is kept |
| Ask before clearing the history | Menu bar → Clear history | History & clearing → Clear history | It applies to the window, the pop-up and the shortcut too, not only the menu |
| Also clear the system clipboard | Advanced | History & clearing → Clear history | Same topic |
| "Clear history…" button | Privacy & secrets → Your data | History & clearing → Clear history | The action sits beside its two options |
| Paste automatically (and the macOS permission help); Hide the window after choosing; Move the cursor to `{cursor}`; Between items pasted together | General → Behavior | **Pasting** (new) | "How do I change what happens when I choose an item" had no page |
| Formatting (keep it, paste with it) | Types | Pasting | People meet it when a paste loses its bold; the two boxes stay together because the second depends on the first |
| Confidential copies; "Don't save what was copied on my other Apple devices" | Types | Privacy & secrets | They are about password managers and other devices, next to "Passwords, cards, keys" |
| Skip one copy (note) | Advanced | Exclusions | The third way to keep something out, beside apps and text |
| While choosing an item (⌥ deletes, ⇧ pastes and deletes) | Advanced | Shortcuts | They are keys; Shortcuts already explained them |
| Check for updates automatically | Privacy & secrets → Network | About → Updates | Beside the version and the "Check for updates" button |
| Export history… | Privacy & secrets → Your data | Backup & data → Export | The Export group now has the button instead of a signpost |
| Restore factory settings…; History file | Advanced | Backup & data | A reset offers a backup first; both are about the data files |
| Start hidden in the menu bar / tray | General → Window | General → Startup | With "Start ClipCraft when I log in" and the splash screen |
| Add a menu item to clear the history | Menu bar → Clear history | Menu bar → Menu items | The group had one box left |
| When a copy is saved (blink, sound) | Menu bar, second group | Menu bar, last group | Off by default and rarely changed: after what the menu shows |
| Reduce motion | Appearance → Layout | Appearance → Effects | It is about movement, not layout (it stays usable in High contrast) |
| The data folder's path | Privacy & secrets → Your data | (dropped) | Backup & data shows it under Storage, About opens the folder |

**Advanced is gone.** Everything in it had a better home.

### Renamed

| Was | Is | Why |
| --- | --- | --- |
| Types (section) | Content types | "Types" alone says nothing in a list |
| Exclude apps (section) | Exclusions | It also holds text that is never saved. The translations keep the "ignore" word the locales already use, never "exclude" (Portuguese "O que ignorar", #22) |
| Backup & import (section) | Backup & data | It now also holds export, storage and the reset |
| Behavior (group) | Startup | The paste options left; what stayed is about starting |
| History (group, in General) | How much to keep, Order | Two groups, each named for what it holds |
| Recognise (group) | Dates, numbers and addresses | Says what it reads |
| Tidying → Indent with | Indent with | The row label was a second name for one control |
| "NEW" badge on Privacy & secrets | (removed) | Nothing there is new |

Sentences that named an old place say the new one ("Settings → Shortcuts" for the ⇧⏎ note,
"Settings → About" for the update check, "Settings → History & clearing" and "Settings → Backup &
data" in the tours).

## 4. What keeps working

- **`settings.json`**: untouched. No field is added, renamed or reinterpreted.
- **Hooks**: `CLIPCRAFT_START_TAB=settings:<name>` accepts every old name. `advanced` opens
  Backup & data (where the reset went); `types`, `exclude` and `data` keep their names; `history`
  and `pasting` are new. docs/dev/testing.md lists them.
- **Tours**: every `Anchor::SettingsRow` moved with its control, and each step's set-up opens
  the section that now holds it (Skip one copy → Exclusions; Confidential → Privacy & secrets;
  Export history and Restore factory settings → Backup & data; the update check → About; Sort
  and duplicates → History & clearing). The catalogue's tests check each anchor is drawn.
  Two things came with the moves:
  - The `order` tour's last card now meets a row in the middle of the window, where the room
    beside it lay between the card's two heights (a docked card is wider, so shorter), and the
    card jumped between two places on every frame. `tour_ui` no longer lets a docked card's
    shorter height decide the next frame's place; the `order` put-back tests fail without it.
  - `import-export` and `reset` end on Backup & data, whose Storage line reads the database's
    index size. `the_look_only_tours_never_touch_data` therefore compares every file but
    SQLite's lock table (`history.db-shm`), which any reader rewrites; the database, its log
    and every other file are still compared byte for byte.
- **Keyboard and screen readers**: a sidebar heading is a `Heading` for a screen reader, takes
  no focus, and uses the `Caption` step in `text_tertiary`, the same as the "Pinned" and "Recent"
  headings (`text_tertiary` is held to 4.5:1 on every surface by the contrast tests in
  `theme.rs`). The section menu of the narrow layout shows the same headings. In the rail
  (icons only) there are no sections, so no headings.

## 5. Chosen not to change

- **Appearance, Pop-up, AI tools, Help**: each is one topic in a sensible order.
- **"Open ClipCraft" is in General and again (as "Open history") in Shortcuts.** It is the one
  shortcut most people look for, so it stays first in Settings (#29).
- **Search stays in General.** It applies to History, Snippets and the pop-up alike.
- **"Play a sound when a copy is saved" stays with the menu-bar blink.** The two are one feature
  (a sign that a copy was saved) with one explanation.
- **The Exclusions hook and enum names** (`exclude`, `Section::Exclude`, `Section::Types`,
  `Section::Data`): only the titles people read changed.
- **"Advanced pattern" and "Pattern (for experts)"**: both are honest about who they are for.

## 6. Follow-ups (need a new setting or behaviour, so not done here)

- A search field for Settings: with fourteen sections, typing "sound" or "formatting" should
  find the row.
- "Skip one copy" is still only a note. A button there ("Ignore the next copy") would need the
  tray's action exposed to the window.
- "Play a sound" could move to General if the blink and the sound got separate explanations.
- "Pinned items: At the top / Folded into one line" and "Sort history by" are also reachable
  from the History screen's own menu in other clipboard managers; a "View" menu there would let
  Settings drop them.
- The intro paragraph on Privacy & secrets ("New in ClipCraft: …") is marketing copy; it could
  become one plain sentence, which changes four translations and the wireframe.
- Remember the last open Settings section between runs (today it always opens on General).
