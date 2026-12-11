# One detail panel: History and Snippets drawn from the same parts

Status: **decided** (2026-12-10): the owner accepted D1–D6 as recommended (§11). Revision 2. Nothing is built yet.
Revision 2 follows an independent review against the code. It fixed the claims about today's code
(§2), cut PR 1 down to moves that change no pixel (§8), described the differences in scrolling and
width (§5.0), and kept delete asking first (D4).

This spec makes the History item panel and the Snippets editor panel look and behave alike. They
are built from the same components, and the data stays as it is. Nothing changes in
`history.db`, the snippet files, `settings.json` or MCP.

It replaces an earlier idea, which the owner and an independent review set aside on 2026-12-09:
one "item" with *saved* and *pinned* as flags. With the storage split between SQLite and folder
files, saving is a copy, not a flag. The review also found that the app already has "Add to
snippets" (⇧⌘S) and "Edit text…" (⇧⌘E). So the panels can share one look without merging the
two kinds of data.

Where the code and this document differ once it is built, the code wins, and an "As built" note
goes here. Paths are under `apps/clipcraft/src/` unless they say otherwise. The spec was written
against 0.14.0 (`cf32d23`), and its line numbers are from there. It was checked again against
0.15.0 (`d71da68`): the panels' structure is the same, keys now come from the keymap (§7), and a
history item pasted from a snippet has its own header (§2).

## 1. The problem

The two panels show the same kind of thing: a header, a way to use the item, its content and
facts about it. They were built at different times, and they differ in places where nothing
calls for it.

- **Code.** The History panel is built from the parts in `detail.rs` (`header`, `action_row`,
  `content_box`, `meta_row`, `note`). The pop-up's read-only snippet panel uses some of them, and
  so does History's preview of a secret (`secrets_ui.rs::secret_preview`). The Snippets editor
  (`snippets_ui/editor.rs::snippet_editor`) uses none of them; it draws its own header, button row,
  language select and help lines. The Secrets tab's editor (`secrets_ui.rs:715-780`) is a third
  hand-drawn panel. This spec leaves it to a follow-up (§10).
- **What people see.** The same thing appears in different forms. The language select has
  different menu items, a different Format button and a different label ("Language" or "Show
  as"). "Times used" is a details line in one panel and, once the snippet has been used, a grey
  sentence at the very bottom in the other. Block spacing is 12 in one and 8/6/4 in the other.

Each difference is small. Together they make the two panels feel like two different apps, and
each fix has to be made twice.

## 2. What exists today

| Part | History (`detail.rs::history_detail`) | Snippets (`snippets_ui/editor.rs::snippet_editor`) | Pop-up snippet (`popup.rs::popup_snippet_detail`) |
|---|---|---|---|
| Panel | `detail::reserve` / `contents`, its own drag handle and saved width; **the whole panel scrolls** (`detail.rs:69`); the content box's height comes from `reserve`'s count of the lines below it (`detail.rs:872-903`) | `Panel::right("snippet-details").resizable(true)` (`snippets_ui.rs:873`); **header and actions stay put**, only the fields scroll (`:2258`); the text box grows without limit (`desired_rows(6)`) | inside the pop-up's detail column (`tok::DETAIL_W`) |
| Header | `detail::header`: 24-pt tile, 12 to the title, title in `Heading` as a truncating `Label` (the kind: "Text", "Code", "Picture"…), **one** badge (Temporary, Hidden or Pinned). Since 0.15.0 an item pasted from a snippet shows the snippet tile, the title "Snippet" and a note under the header ("From the snippet “{}”. Using it pastes the snippet as it is now.", or that the snippet no longer exists) | Its own header: tile, 8 to the title, the title painted with `text_elided`, **two** badges (folder, "Made by AI"), its own width maths | `detail::header`, the folder as the badge |
| Origin | (none) | `help_line` under the header: "Made by {} (an AI tool), {}." and "You have edited it since." | (none) |
| Action row | `detail::action_row`: Paste · Copy only · Pin · More actions · · · Delete; `RowFit` moves Delete, then Copy only, into More when narrow; tested (`action_row_gives_way_from_the_end`, `detail_actions_fit_in_both_languages`) | `app::use_buttons` (it also registers `Anchor::DetailPaste`, `app.rs:160`) + Delete + a "Paste as…" icon (text only); no `RowFit`, no More | `app::use_buttons` only |
| Delete | Deletes at once; Undo toast (`app.rs`, `offer_undo`) | Asks in place, then deletes, then offers Undo, which brings back the folder and the shortcut (`undo.rs` `restore_snippet`; test `delete_snippet_asks_then_undo_restores_folder_and_shortcut`). By keyboard, ⌘⌫ asks and a second ⌘⌫ deletes (`snippets_ui.rs:722-739`); a multiple selection asks too. Folders and secrets ask the same way | (none) |
| Language | Only for an item shown as code. Label `tc("code", "Language")`, `widgets::select_named` 120 wide with `lang_menu` (ticked menu items, ⌘E), Format as a labelled button with `Icon::Menu` (⇧⌘F) at the end of the row, or on the next line; "Copy minified" for JSON | Always, for a text snippet. Label "Show as", an `egui::ComboBox` with `selectable_label`s, its width worked out with the Folder select beside it; Format as a plain button, disabled for plain text with the tip "Turn it into code first" | (none; colours the code) |
| Content | `content_box` (fill `window`, `R_CARD`, padding 12), read-only | A bare multi-line `TextEdit`, margin 8, editable, coloured as you type; for an image snippet the picture and "W × H pixels", no chips | `content_box`, read-only, after the Description |
| Fields | Pin title and picture name as `meta_row` lines in the details | `field_label` above Title (`th::field`), Shortcut, Description, Folder, Show as | Description as a label + text, **before** the content |
| Details | Definition list (`meta_row`/`meta_text`, labels 104 wide, inner spacing 6, `detail.rs:983`): Name or Title, Ends with, Copied, Last used, Times used, Size or Dimensions or Files, Formatting, Text in it, From | "Used: N times" as a `help_line` at the end, only when used at least once; Created is stored but not shown | (none) |
| Notes | `detail::note` | `snippets_ui::help_line`, which is **the same code** as `note` | (none) |
| Spacing | `item_spacing.y = 12` between blocks | `add_space(8.0)`, inner `item_spacing.y = 6.0`, `add_space(4.0)` | 12 |

The pop-up's History detail is the same `history_detail` (`popup.rs:1982`), so whatever changes in
History also changes there.

Slate (`docs/specs/slate.md` §6.1, §6.2) describes the two panels separately, and this spec adds
the parts they share.

## 3. Goals and limits

Goals:

1. One anatomy for the History panel, the Snippets editor and the pop-up's snippet panel.
2. Every part shared by two panels drawn by one function in `detail.rs` (or `widgets.rs`).
3. The visible differences that remain are the ones the data calls for: a snippet has a shortcut,
   placeholders and a folder; a history item has a source app, a countdown and formatting.

Limits (not in this spec):

- No change to the data model, the files, the database or MCP.
- Editing a snippet stays **in the panel**, saved as it is typed. No modal and no Save button.
  The one save-and-cancel form, the "Edit text…" sheet (`pins.rs:392-441`), stays as it is; a
  snippet does not get one.
- No Pin for snippets, no "Saved" switch, no shared list or search.
- The pop-up keeps having no editor (`detail.rs:1418`).
- Delete keeps asking first on snippets (D4).
- The Secrets tab's editor (§10).

## 4. The shared anatomy

Every detail panel shows these blocks, top to bottom, 12 points apart (`item_spacing.y = 12`, as
History does today). A block that has nothing to show is left out, and leaves no gap.

| # | Block | Component | History | Snippet (main window) | Snippet (pop-up) |
|---|---|---|---|---|---|
| 1 | Header | `detail::header` | kind title ("Snippet" for an item pasted from one, with its note); state badge | snippet title; folder badge, "Made by AI" badge | snippet title; folder badge |
| 2 | Status line | `detail::countdown` | countdown of a temporary item | (none) | (none) |
| 3 | Action row | `detail::action_row` | Paste · Copy only · Pin · More · · · Delete | Paste · Copy only · More · · · Delete, with the in-place question under it | Paste · Copy only |
| 4 | Kind actions | per kind | link, files, colour, smart parts | (none) | (none) |
| 5 | Language row | `detail::lang_row` (new) | only when shown as code; "Copy minified" for JSON | for a text snippet | (none) |
| 6 | Description | `detail::description` (new) | (none) | the Description field (5.7) | read-only, before the content, as today |
| 7 | Content | `detail::content_box` / `detail::content_editor` (new) | read-only | editable, height capped, "Insert ▾" and "?" under it (#403); or the picture | read-only |
| 8 | Fields | `form` helpers (§6) | Title (pins), Name (pictures), inside Details | Title, Shortcut, Folder | (none) |
| 9 | Details | `detail::details` (new) + `meta_row` | as today | Created, Times used, Made by; Dimensions for a picture | (none) |
| 10 | Notes | `detail::note` | as today | the pop-up help line under Description | (none) |

## 5. Part by part

### 5.0 Panel frame: what scrolls and how wide

The two panels differ in structure as well as look, and the anatomy only reads alike if this
part is decided:

- **Scrolling.** The snippet panel keeps its header and action row in place and scrolls the rest,
  because the text box is editable and long. History keeps scrolling as a whole. Both are kept; a
  long snippet can no longer push its fields off screen, because the text box gets a maximum
  height (5.5).
- **Width.** History's `reserve` with its own handle and the Snippets `Panel::right` stay two
  mechanisms in this spec. Merging them is a layout change with its own risks (Tab order, the
  saved width) and goes in its own issue.
- **History's height maths.** `reserve` counts the lines under the content box. A Details heading
  in History adds one line to that count, in the same change, and the pop-up gets it too.

### 5.1 Header

- `detail::header` takes a list of badges instead of one: `badges: &[(&str, BadgeKind)]`, at most
  two, drawn from the right edge, the state badge outermost.
- A badge holds user text (a folder name), and `widgets::badge` never cuts its text. The header
  gives each badge at most 120 points and cuts a longer text with "…" (full text in the tooltip),
  so the title always keeps at least 40 points.
- The Snippets editor draws its header with it in PR 2 (8 points from tile to title become 12,
  and the title becomes a truncating label, like History). Its badges are the folder (`Neutral`)
  and, for a snippet an AI tool made, "Made by AI" (`Accent`), nearest the title.
- The title stays what each panel shows today: the kind for History, the title for a snippet (D2).

### 5.2 Action row

`detail::action_row` becomes the only button row. Today it always draws Pin and takes the
More-menu items as a closure. It gets an options struct:

```rust
pub(crate) struct RowOptions<'a> {
    pub pin: Option<bool>,   // None: no Pin button (snippets)
    pub delete: &'a str,     // "Delete", "Delete snippet", "Remove from history"
    pub asking: bool,        // Delete is waiting for its answer (the button shows it, as
                             // `delete_button(.., asking)` does today)
}
```

- Every hint on the row comes from the keymap by action id (`hint_action("list.use")`,
  `"list.copy_only"`, `"history.pin"`, `"list.delete"`, `"paste.as"`), as History's row does
  since 0.15.0, so a key the person moves in Settings shows its new keys on both panels.

- The snippet row becomes Paste · Copy only · More actions · · · Delete, fitted with `RowFit` as
  History is. "Paste as…" moves from its icon button into More actions, with its ⇧⌘A hint, as the
  multi-select panel shows it (`snippets_ui.rs:1421`); hidden for an image snippet, as today.
  More actions also holds "Move to folder" (D3).
- The in-place question ("Delete this snippet? …", `confirm_in_place`) shows under the row, in
  the same place whether Delete was pressed on the row, in More actions, or with ⌘⌫. The
  `CLIPCRAFT_CONFIRM=delete-snippet` hook keeps showing it.
- `RowFit::for_room` gets the Pin width as an input; without Pin it drops the icon **and** its
  gap. The calls in the existing fit tests change with the signature, and their assertions stay
  as they are. A new case covers a row without Pin.
- The pop-up keeps `app::use_buttons` (two buttons, no row to fit).

### 5.3 Delete

Delete keeps asking first on snippets, as on folders and secrets (D4). The review checked the
reasons for changing it, and none holds:

- Undo brings back the snippet's shortcut too.
- The keyboard path is ⌘⌫ twice. If one press deleted, the habit would delete two snippets, and
  only the last can be undone.
- Asking only when there is a shortcut would make one key behave differently depending on
  something the screen does not show.

The Undo toast after the question stays. It costs nothing.

### 5.4 Language row

- One function: `detail::lang_row(ui, id_salt, current: Option<Lang>, label) -> LangRow { choice,
  format }`. It draws a label, `widgets::select_named` with `lang_menu` (ticks, a scroll, "Plain
  text", "Detect automatically", the ⌘E hint), and Format (labelled button with `Icon::Menu`,
  ⇧⌘F) at the end of the row, or on the next line when it doesn't fit. With `current = None`,
  Format is disabled with the snippet's tip ("Turn it into code first (Show as code)"). The
  select's width follows the room (at most 160), so a long name is cut, not wrapped.
- History calls it only for an item shown as code, as today; the Snippets editor calls it for
  every text snippet. "Copy minified" stays History's, under the row.
- The snippet's `egui::ComboBox` and its shared-width maths go away. Folder gets its own
  full-width select (`widgets::select_named` with `folder_tree::pick_label`).
- One label everywhere: **"Show as"** (D5). The select holds "Plain text" and "Detect
  automatically", which are not languages, and the More menu already says "Show as code". It is
  already translated. In the same PR, the tour sentence "Coloured. The Language menu changes how
  it is read." (`tour_catalogue/keeping.rs:579`) becomes "Coloured. The Show as menu changes how
  it is read." in all four languages. The `code|Language` key goes away if nothing else uses it.
- The tour anchors keep their places: `Anchor::DetailLangMenu` and `Anchor::DetailFormat` on
  History (`tour_ui.rs`).

### 5.5 Content

- Read-only content keeps `detail::content_box`.
- New `detail::content_editor(ui, id, &mut String, lang, max_h, keep_tab_esc) -> ContentEdit` (the response, the caret and its line, #408): a frameless
  `TextEdit` inside the content box's look (fill `window`, `R_CARD`, padding 12), coloured by
  `code::highlight` as today, with the focus ring on the box (`th::focus_ring`). It grows with the
  text up to `max_h` (half the panel's height, at least 6 lines) and then scrolls inside, so the
  fields under it stay in reach.
- The "Insert" chips stay under it, unchanged (`Anchor::SnippetInsert`).
- An image snippet shows the picture in a `content_box` instead, and "W × H pixels" moves to
  Details as **Dimensions**, as History shows a picture (already translated).
- The "Edit text…" sheet is left as it is. Moving it onto `content_editor` is a later, separate
  change.

### 5.6 Details

- A small heading "Details" (`Label`, `text_secondary`; already translated) above the definition
  list, in both panels.
- A snippet gets the definition list History has, with the facts the file already holds:
  - **Created**: `Snippet::created`, shown with `store::shown_date`. New string "Created".
  - **Times used**: `Snippet::uses`, shown even at 0, like History. It replaces the "Used: N
    times" line.
  - **Made by**: for a snippet an AI tool made. New strings "Made by", "{} (an AI tool), {}" and
    "Edited by you since". They replace the help line under the header, and the old strings go
    away if nothing else uses them.
- Inner spacing stays History's 6.

### 5.7 Fields and notes

- `field_label`, `help_line` and `name_field` move from `snippets_ui.rs` to `widgets.rs`;
  `help_line` and `detail::note` become one function, `note`.
- History's Title and Name stay as `meta_row` lines in the details. The snippet's Title,
  Shortcut, Description and Folder stay as fields with a label above them. A label beside a field
  fits one line; a label above fits a field that can grow.
- The Shortcut's "already used" error stays under its field.

### 5.8 Spacing

One rule for both panels, in tokens next to `GAP` and `PAD` in `detail.rs`:

| Constant | Value | Between |
|---|---|---|
| `BLOCK_GAP` (new) | 12 | the blocks of §4 |
| `FIELD_GAP` (new) | 4 | a field label and its control |
| `META_ROW_GAP` (new, today a literal 6) | 6 | lines of the details |
| `GAP` | 8 | items in a row; fields inside one block |

## 6. Components to extract

| Component | Today | Goes to | Used by |
|---|---|---|---|
| `header` with up to two badges, each capped | `detail.rs` (one badge) + a copy in `snippet_editor` | `detail.rs` | History, Snippets, pop-up, `secret_preview` |
| `action_row` + `RowOptions` | `detail.rs` (always Pin) | `detail.rs` | History, Snippets, `secret_preview` |
| `lang_row` | inline in `history_detail` + a different one in `snippet_editor` | `detail.rs` | History, Snippets |
| `lang_menu` | `detail.rs`, a method that uses no app state | `detail.rs`, a free function | `lang_row`, the More menu's "Show as code" submenu |
| `content_editor` | (new; a bare `TextEdit` in `snippet_editor`) | `detail.rs` | Snippets |
| `details` heading | (new) | `detail.rs` | History, Snippets |
| `description` | inline in `popup_snippet_detail` | `detail.rs` | pop-up (read-only), Snippets (field) |
| `note` (= `help_line`) | `detail.rs` and `snippets_ui.rs`, the same code twice | `detail.rs` | Snippets, Secrets, `ai_confirm_ui`, `history_pick`, `pins`, `transform_ui`, History |
| `field_label`, `name_field` | `snippets_ui.rs` (`pub(crate)`) | `widgets.rs` | Snippets, Secrets, the sheets |

None of them moves to a crate, because all of them need egui.

## 7. Accessibility and keyboard

- The Tab order stays list → panel. Today a snippet's order is Paste, Copy only, Delete, Paste
  as…, Title, Shortcut, Description, Folder, Show as, Format, text, chips. With the anatomy of §4
  it becomes Paste, Copy only, More, Delete, Show as, Format, Description, text, chips, Title,
  Shortcut, Folder (D1).
- Every control keeps its accessible name (`name_field`, `name_control`). The Details heading is a
  label, not a control.
- No new shortcut and no new keymap action. Since 0.15.0 every key can be moved (`keymap.rs`,
  `docs/specs/shortcuts.md`), so the panels name actions, not keys: `history.code` (Show as, ⌘E by
  default), `history.format` (Format, ⇧⌘F), `list.delete` (Delete, asking first on snippets),
  `paste.as` (Paste as…), `history.pin` (Pin, History only), `list.use` and `list.copy_only` (⏎ /
  ⌘⏎). Hints go through `hint_action` and menu keys through `keymap::shown`; keys are read with
  `keymap::take`, never with a fixed `consume_key`. A test with a moved key (`keymap::tests::remap`)
  checks that the snippet's row shows and obeys the new key.
- The content editor's focus ring is on the box, at least 3:1 against `glass_fill(Surface)`.

## 8. Plan: three PRs

AGENTS.md: keep moving code and changing behaviour in separate PRs.

1. **Moves only, no pixel changes.** `note` = `help_line`; `field_label` and `name_field` to
   `widgets.rs`; `lang_menu` as a free function; `header` takes a badge slice (History and the
   pop-up pass one); `action_row` takes `RowOptions`, with History and `secret_preview` as its
   only callers; the spacing constants named. The Snippets editor keeps drawing its own header,
   row and combo box. Before and after screenshots must match.
2. **The snippet panel takes the anatomy.** Header, row with More (Paste as…, Move to folder) and
   the question under it, `lang_row` labelled "Show as", Folder on its own row, `content_editor`
   with its maximum height, Description before the content, Details (Created, Times used, Made
   by, Dimensions). New strings in all four languages and `template.yml`. A `CHANGELOG.md` line.
   Screenshots of the snippet panel in the PR description.
3. **History and the pop-up line up.** "Show as" on History's language row and the tour sentence;
   the Details heading in History, with `reserve` counting it; the same in the pop-up's History
   detail. Screenshots of History and the pop-up. A `CHANGELOG.md` line if PR 2's is not enough.

## 9. How it is checked

- `cargo test`: the existing `action_row` tests keep their assertions (only the call changes), a
  new case covers a row without Pin, and a snippet's row is measured in English and Portuguese. A
  test checks that two long badges leave the title at least 40 points in the narrowest panel.
  `delete_snippet_asks_then_undo_restores_folder_and_shortcut` keeps passing. The i18n tests need
  the new strings in every language, and `template.yml` is refreshed.
- `--screenshot` before and after, for each PR (`docs/dev/testing.md` lists the hooks;
  `CLIPCRAFT_START_TAB`, `CLIPCRAFT_LANG`, `CLIPCRAFT_CONFIRM=delete-snippet`): History text, code
  and picture; a text snippet, a code snippet, an image snippet, a snippet an AI tool made, a long
  snippet; the narrow panel; `pt-BR`; the delete question. In PR 1 the images match the "before"
  ones.
- The tours still find every anchor (`tour_ui.rs`): `DetailPaste`, `DetailPin`, `DetailMore`,
  `DetailBin`, `DetailLangMenu`, `DetailFormat`, `SnippetShortcut`, `SnippetInsert`.
- Keyboard pass by hand: Tab through both panels, ⌘⌫ twice on a snippet, no mouse.

## 10. Follow-ups, not in this spec

- **The Secrets tab's editor** (`secrets_ui.rs:715-780`): a third hand-drawn panel with Pin and an
  in-place question. Once PR 2 is in, it can move onto the same parts. Its own issue.
- **One width mechanism** for the History and Snippets panels (5.0). Its own issue.
- **"Edit text…" on `content_editor`** (5.5).

## 11. Decisions

The owner accepted every recommendation on 2026-12-10.

| # | Question | Decision |
|---|---|---|
| D1 | In the snippet panel, do Description and the content come before Title, Shortcut and Folder? | **Yes**, with the text box capped (5.5) and the header and row kept in place, so the fields stay in reach. The text is what a snippet is, and the pop-up already shows Description first. |
| D2 | Does a pinned item with a title show that title in the header, instead of "Text"? | **Not now.** The kind title is a Slate decision (§6.1); look again after PR 3. |
| D3 | Does a snippet's More menu hold only "Paste as…" and "Move to folder"? | **Only the two.** "Duplicate" is a new feature for its own issue. |
| D4 | Does deleting a snippet stop asking first? | **No.** Undo brings the shortcut back, and ⌘⌫ twice is the keyboard habit (5.3). The redundant Undo stays. |
| D5 | Which label does the language select use? | **"Show as"**, in both panels, with the tour sentence changed in the same PR. |
| D6 | Does the Details heading go into History's secret preview? | **Yes**: it already has the list (`secrets_ui.rs:985-996`). The Secrets tab waits for its follow-up. |
