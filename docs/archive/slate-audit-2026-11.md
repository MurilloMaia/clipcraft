> **Historical (2026-11-27), not maintained.** The final check of the "Slate" redesign (0.6) against
> the feature inventory, as the app was then. See the [docs index](../README.md) for current
> documents.

# Slate: final audit against FEATURES.md (phase 9)

Every row of [`docs/wireframes/FEATURES.md`](../wireframes/FEATURES.md), checked against the app
after Slate phases 1 to 9 (issue #110). For each row: where it lives now, how to reach it, how it
was checked, and its status.

- **OK**: present and working as FEATURES.md says.
- **changed-by-design**: present, but deliberately different from FEATURES.md. The reason is
  given, with the spec section or issue that decided it.
- **missing**: not reachable in the app. None is left open. The three rows found missing were
  fixed in the phase 9 PR and are marked "fixed in P9".

How rows were checked:

- **Code**: read in `src/`.
- **Test**: a unit test, named by its function.
- **Render**: a `--screenshot` render with the hooks named (spec §8.2). The phase 9 render sweep
  covered every screen, dialog, toast, the pop-up and the welcome: the key screens in all six
  themes, the rest in Light, Dark and High contrast, in English and Portuguese, at 900 × 600
  and 760 × 480.

Paths are `file::function` under `src/`. "⌘" reads Ctrl on Windows and Linux.

## Summary

| Status | Rows |
|---|---|
| OK | 116 (3 of them fixed in P9) |
| changed-by-design | 17 |
| missing | 0 |
| **Total** | **133** |

Fixed in phase 9:

- **2.14**: ⌘-click on a History row now copies only. Before, only the pop-up did this. See
  `history_ui::click_how` and its test `command_click_copies_only`.
- **5.7**: Settings → Shortcuts has the "Using an item" table of `04-07` again. Issue #29 had
  replaced it with the key list.
- **14.5**: "Hold ⌥ / ⇧ while choosing" is in the shortcut list again, as the "While choosing"
  row of that table.

The Settings → Shortcuts key list is also drawn in two columns now, as in `04-07`. Before, it was
one column with striped rows in the pre-Slate style.

Two related problems were found during the audit:

- **Snippet import made copies.** Import… from a folder's pop-over added the file's folders as new
  folders, so a re-import gave the same shortcuts twice. This was fixed in P9 by
  `importer::merge_folders`; test `export_then_import_never_duplicates`.
- **Picture snippets lose their picture on export / import.** This is filed as #120 (milestone
  0.6). It is not a FEATURES row.

Frames `01-17` and `01-18` (History loading and error) are deliberately not built, per spec Q8:
the history loads before the first frame, and the list has no error path. See row 2.24.

## 1. Window structure and navigation

| # | Feature | Where | How to reach | How verified | Status |
|---|---|---|---|---|---|
| 1.1 | Top tabs become a sidebar; icon rail when narrow | `shell::nav_entries`, `sidebar_contents`, `sidebar_mode_for_width` | Left sidebar; ⌥⌘1–4, ⌥⌘← → | Tests `sidebar_mode_for_width_follows_the_breakpoints`, `navigation_reaches_every_section`, `sidebar_keyboard_moves_and_activates`, `sidebar_labels_fit_in_both_languages`. Render at 900 and 760 | OK |
| 1.2 | "Saving copies" switch, paused state, ⌥⌘P | `widgets::saving_row`, `saving_rail`; `shell::toggle_saving` | Sidebar foot, or the rail's dot / pause button | Test `sidebar_and_rail_items_are_named`. Render `CLIPCRAFT_PAUSED=1` | OK |
| 1.3 | Counts in the sidebar (zero hidden) and About; "Open from any app" + shortcut + keyboard button | `shell::nav_entries`, `status_contents`, `status_button`; `about_ui::about` | Sidebar; status bar right | Tests `sidebar_filter_visibility_and_groups`, `shell_parts_never_overlap` | OK |
| 1.4 | "Last copy: from {app} — saved / not saved", else the key hint | `shell::status_left` | Status bar left | Test `status_line_shows_the_last_copy_then_the_hint` | OK |
| 1.5 | Update dot on Settings, then on About only | `shell::nav_entries`; `about_ui::update_dot_at` | Sidebar | Test `every_update_state_has_its_status_line`. Render `CLIPCRAFT_UPDATE=available` | OK |
| 1.6 | "NEW" badge at the Privacy title | `settings_ui::settings_tab` | Settings → Privacy & secrets | Code. Render `settings:privacy` | OK |
| 1.7 | Minimum size 760 × 480; narrow layout; filters as one pop-up button | `window::MIN_SIZE`, `min_inner_size`; `shell::filter_button` | Narrow window | Tests `min_window_*`, `narrow_screens_have_no_overlap`. Render at 760 × 480, en / pt | OK |
| 1.8 | Closing keeps it running; one-time "still running" with "Got it" | `window::first_close`; `onboarding::close_hint_ui` | Close the window | Tests `closing_the_window_explains_once`, `close_message_says_where_clipcraft_is`. Render `OPEN_DIALOG=still-running` | OK |
| 1.9 | Dock icon hidden while hidden (macOS) | `settings_ui::general` (`hide_dock_in_tray`); `platform::hide` | Settings → General, Window | Code. Render `settings:general` | OK |
| 1.10 | "Global shortcuts unavailable" / "tray icon couldn't be created" | `history_ui::history_banner` | History banner | Code. Render `CLIPCRAFT_BANNER=shortcuts` and `=tray` | OK |

## 2. History

| # | Feature | Where | How to reach | How verified | Status |
|---|---|---|---|---|---|
| 2.1 | Search field, ⌘F, clear ✕, Esc clears then hides; hint in the status bar | `history_ui::HistoryState::search_box`, `history_keys`; `shell::status_left` | History | Tests `delete_keys_edit_the_search_text_*`, `arrows_and_enter_reach_the_list_from_its_search_box`. Render `CLIPCRAFT_SEARCH=zzz` | OK |
| 2.2 | Search modes; highlight matches (colour / underline / off) | `search.rs`; `settings_ui::general`, `popup_settings`; `popup::popup_row` | Settings → General → Search; Settings → Pop-up | Tests `modes`, `fuzzy_ranges_join_neighbors` | changed-by-design: highlighting is drawn in the pop-up only, as in 0.4. The setting sits under Settings → Pop-up. History rows never highlighted. |
| 2.3 | Filters with counts, shown only with items; narrow "All ▾" | `history_ui::chip_shown`; `shell::nav_entries`, `filter_button` | Sidebar under History | Tests `sidebar_filter_visibility_and_groups`, `empty_filter_chips_are_hidden`. Render `CLIPCRAFT_FILTER=pinned` | OK |
| 2.4 | "Pinned" and "Recent" headers; counts in the sidebar | `history_ui::history_rows`; `widgets::section_header` | History list | Tests `headers_are_named`, `list_row_heights_match_the_drawn_rows` | OK. A list with one section shows no header (spec §4.4). |
| 2.5 | Row: index, tile (thumbnail / swatch / link), title, badge, pin, time; app icon in the pop-up | `history_ui::row`; `widgets::list_row_named`; `popup::popup_row` | History rows | Tests `row_slots_line_up`, `row_keycaps_sit_in_the_index_slot`, `row_buttons_take_their_click` | OK |
| 2.6 | Item kinds: text, code (21 languages), picture, colour, hidden, temporary, secret | `detail::history_detail`, `text_tile`; `code::Lang::ALL` | Select each kind | Tests `detects_common_languages`, `a_single_url_text_gets_the_link_tile`. Render `SELECT=text/image/color/temp/secret/link`, `SELECT_CODE=1` | OK |
| 2.7 | Detail panel: Copied, Last used, Times used, Size, From, dimensions | `detail::history_detail`, `meta_text` | Right panel | Code. Render `SELECT=text`, `SELECT=image` | OK |
| 2.8 | Paste, Copy only, Pin / Unpin, Delete | `detail::action_row`, `history_actions` | Detail action row | Tests `main_button_is_what_enter_does`, `detail_actions_fit_in_both_languages` | OK |
| 2.9 | More: Save to Secrets…, Make temporary / Keep, Add to snippets ▸, Show as code ▸ | `detail::history_actions`, `lang_menu` | "···" in the action row | Tests `detail_actions_fit_in_both_languages`, `history_items_become_snippets` | OK |
| 2.10 | Code: language menu, Format, Formatted / Already tidy / Couldn't format | `detail::history_detail`; `history_ui::format_clip` | A code item; ⌘E, ⇧⌘F | Tests `formats_json_sql_and_braces`, `text_becomes_code_and_is_formatted`. Render `SELECT_CODE=1` | OK |
| 2.11 | Picture: preview, rename, size | `detail::history_detail` | A picture item | Test `pin_secret_and_name_picture`. Render `SELECT=image` | OK |
| 2.12 | Hidden item: masked, Show / Hide ⌘I, re-masked after 10 s, "Removes itself in {}" bar, red in the last 10 s | `detail::text_content`, `countdown`; `views::reveal_ring` | A temporary / hidden item | Tests `shown_values_are_masked_after_ten_seconds`, `the_countdown_turns_danger_in_its_last_ten_seconds`. Render `SELECT=temp` | OK |
| 2.13 | Secret in history: name, Show, Open in Secrets ⌘O, Remove from history, Stored in | `secrets_ui::secret_preview`; `history_ui::history_keys` | A secret item | Tests `secrets_show_in_history_by_reference`, `history_rows_are_named_and_never_read_a_value`. Render `SELECT=secret` | OK |
| 2.14 | Use: Enter, double-click, ⌘1–9; ⌘⏎ / ⌘-click copy only; hold ⌥ / ⇧ | `history_ui::history_keys`, `history_tab`, `click_how`, `modified_use` | History list | Tests `command_click_copies_only` (new), `enter_follows_the_paste_setting`, `delete_gestures_are_off_for_new_settings_only` | OK (fixed in P9: ⌘-click only selected the row in the window) |
| 2.15 | Delete with Undo toast ⌘Z, "Restored", "Couldn't bring it back." | `app::delete_clip`, `undo_delete`; `views::draw_undo`; `undo.rs` | ⌘⌫ or the bin, then Undo | Tests in `undo.rs`, `toasts_sit_in_the_list_column`. Render `CLIPCRAFT_TOAST=undo` | OK |
| 2.16 | Clear history… ⌥⌘⌫, keep pinned or clear everything | `app::request_clear`, `clear_keys`; `views::clear_dialog` | ⌥⌘⌫ | Tests `clear_dialog_tab_order_is_safe`, `dialog_buttons_fit`, `clear_history_keys_avoid_the_x11_session_killer`. Render `OPEN_DIALOG=clear` | changed-by-design: Ctrl+Shift+Delete off the Mac. Ctrl+Alt+Backspace ends an X11 session (`keys::clear_keys`). |
| 2.17 | Empty: "Nothing copied yet" + shortcut; detail panel hidden | `history_ui::HistoryState::empty_state`, `history_tab` | Empty history | Render `CLIPCRAFT_EMPTY=1` | OK |
| 2.18 | No matches: "Nothing matches “{}”", "… in {}", "Nothing in {}", "Show all" | `history_ui::HistoryState::empty_state` | Search or filter with no result | Render `SEARCH=zzz`, `FILTER=pinned` | OK |
| 2.19 | Paused banner with "Resume" | `history_ui::history_banner` | Pause saving | Render `CLIPCRAFT_PAUSED=1` | OK |
| 2.20 | Paste blocked: one-line banner, "Fix…" opens the steps and both buttons | `history_ui::history_banner`; `views::paste_permission_row` | History banner | Test `accessibility_settings_link_points_at_the_privacy_pane`. Render `PASTE_BLOCKED=1`, `=open` | OK |
| 2.21 | Shortcut badges and the strip while ⌘ is held | `theme::paint_hint`; `shell::shortcut_strip`; `keys::lines` | Hold ⌘, or the status-bar keyboard button | Tests `badges_never_overlap_and_stay_in_the_window`, `strip_overlay_never_changes_the_lists_rect`. Render `SHOW_HINTS=1` | OK |
| 2.22 | Focus ring and Tab order (sidebar → search → rows, pin, bin → actions) | `history_ui::history_tab`; `theme` focus ring | Tab | Tests `history_tab_order_is_reading_order`, `tab_walks_the_components_with_an_outside_ring`. Render `CLIPCRAFT_TAB=6` | OK |
| 2.23 | Sort by last used / time copied / most used | `store::ordered`; `settings_ui::general` | Settings → General | Test `duplicates_sorting_and_confidential` | OK |
| 2.24 | (new) Loading and error states (`01-17`, `01-18`) | none | none | Spec §10 Q8 | changed-by-design: not built. History loads before the first frame and the list has no error path (Q8). |

## 3. Snippets

| # | Feature | Where | How to reach | How verified | Status |
|---|---|---|---|---|---|
| 3.1 | Folders with count and shortcut, All snippets, New folder ⇧⌘N | `shell::nav_entries`; `snippets_ui::new_folder` | Sidebar under Snippets; folder pop-up button when narrow | Tests `navigation_reaches_every_section`, `sidebar_badges_sit_beside_the_counts`. Render `START_TAB=snippets` at both sizes | OK |
| 3.2 | Folder header and Folder pop-over (name, recorder, Type the shortcut, menu / pop-up switch, delete in place) | `snippets_ui::snippets_tab`, `folder_popover` | "···" in the list header | Tests `folder_popover_actions`, `folder_popover_stays_open_while_recording`, `delete_folder_asks_in_place_first`. Render `OPEN_POPOVER=folder`, `folder-recording`, `CONFIRM=delete-folder` | OK |
| 3.3 | Snippet list: New snippet ⌘N, search, rows, pictures | `snippets_ui::snippets_tab`, `snippet_row` | Snippets list | Test `rows_are_named_by_title_and_search_matches_the_text`. Render `SEARCH=re` | OK |
| 3.4 | Editor: Paste, Copy only, Delete in place, Title, Shortcut, Description, Folder, Show as, Format, text, Insert | `snippets_ui::snippet_editor` | Select a snippet | Tests `placeholders_go_in_at_the_cursor`, `delete_snippet_asks_then_undo_restores_folder_and_shortcut`. Render `CONFIRM=delete-snippet`, `SELECT_CODE=1` | OK |
| 3.5 | Import… (.json / Clipy .xml), Export… | `snippets_ui::folder_popover`, `import_snippets`, `export_snippets`; `importer::merge_folders` | Folder pop-over; "No folders yet" screen | Tests `export_then_import_never_duplicates` (new), `import_messages_say_what_was_skipped` (new), `reads_clipy_snippet_export` | OK (P9: an import from a folder's pop-over goes into that folder, and an import never makes duplicates or reuses a shortcut) |
| 3.6 | Empty states | `snippets_ui::snippets_tab` | No folders, or an empty folder | Render `EMPTY=1 START_TAB=snippets` | changed-by-design: one message per window. "Pick a snippet…" went away because the editor hides when nothing is selected (spec §4.15). |
| 3.7 | Sample folders (Replies, Stamps) | `store::starter_folders` | Any render | Render | OK |
| 3.8 | "{}: {} is already used by another shortcut" | `hotkeys::HotkeysState::apply`; shown in `folder_popover`, `snippet_editor` | Record a taken shortcut | Code. Render `OPEN_POPOVER=folder-recording` | OK |

## 4. Secrets

| # | Feature | Where | How to reach | How verified | Status |
|---|---|---|---|---|---|
| 4.1 | List with count, New secret ⌘N, Find by name, last used | `secrets_ui::secrets_tab` | Secrets | Tests `rows_are_named_and_no_value_reaches_a_screen_reader`, `last_used_is_short` | OK |
| 4.2 | Detail: name, masked value, Paste, Copy only, Show / Hide ⌘I, Pin, Change value…, Delete secret in place | `secrets_ui::secret_detail` | Select a secret | Tests `a_shown_secret_is_masked_again_after_ten_seconds`, `delete_secret_asks_in_place_first`. Render `SHOW_SECRET=1`, `CONFIRM=delete-secret` | changed-by-design: the character count shows only while the value is shown. The value stays in the system vault until Show reads it. |
| 4.3 | Details: Saved on, Last used, Times used, Stored in, the clipboard-wipe note | `secrets_ui::secret_detail` | Secret detail | Render `START_TAB=secrets` | OK |
| 4.4 | Empty state | `secrets_ui::secrets_tab` | No secrets | Render `EMPTY=1 START_TAB=secrets` | OK |
| 4.5 | (new) Vault locked (`03-06`) | none | none | Spec §10 Q8 | changed-by-design: shown only where the keyring reports it. None of the three backends reports a separate "locked" state today, so it is not drawn. |
| 4.6 | Save to Secrets dialog | `secrets_ui::secret_dialog_ui` | More → Save to Secrets…, ⌘S | Test `secrets_round_trip_in_memory`. Render `OPEN_DIALOG=secret` | OK |
| 4.7 | Change value and "Replace the value saved in {}?" | `secrets_ui::change_value_ui` | Change value… | Test `change_value_asks_then_writes_the_vault`. Render `OPEN_DIALOG=change-value`, `replace-value` | OK |
| 4.8 | Vault errors: save / read / delete | `secrets_ui`; `app` | When the vault fails | Code | changed-by-design: the save error is a status line in the Save dialog, which stays open so nothing typed is lost. Read and delete errors are toasts. |

## 5. Settings

| # | Section | Where | How to reach | How verified | Status |
|---|---|---|---|---|---|
| 5.1 | General: shortcut, opens, search, login, paste automatically (+ help), hide after, limit (+ dialog), sort, automatic deletion (+ dialog), window | `settings_ui::general` | Settings → General | Tests `lowering_counts_and_applies`, `periodic_clear_keeps_pinned`. Render `settings:general`, `OPEN_DIALOG=lower`, `old-items` | OK |
| 5.2 | Appearance: preview, language, seven theme cards, accent, glow, glass, background, density, size, icons, monospace, reduce motion | `settings_ui::appearance` | Settings → Appearance | Tests `clicking_a_theme_card_applies_both_fields`, `accent_and_effects_are_disabled_where_the_theme_decides`, `look_hooks_set_the_right_fields`. Render in all themes | OK |
| 5.3 | Pop-up: position, highlight, preview, search, icons, swatches, footer, pictures, description delay, keys | `settings_ui::popup_settings` | Settings → Pop-up | Test `untouched_settings_round_trip_through_the_new_controls`. Render `settings:popup` | OK ("Keys in the pop-up" is a button that opens Shortcuts, #32) |
| 5.4 | Menu bar / Tray menu: every listed option | `settings_ui::menu` | Settings → Menu bar | Tests `new_controls_write_what_is_picked`, `drop_downs_and_number_fields_have_names`. Render `settings:menu` | changed-by-design: "Copying the same thing" is in General (History group), where 0.4 had it too. Everything else is in this section. |
| 5.5 | Types: text, pictures, confidential, other devices, short-lived, Code | `settings_ui::types` | Settings → Types | Test `duplicates_sorting_and_confidential`. Render `settings:types` | OK |
| 5.6 | Exclude apps: modes, list + −, Recent apps, by name, Wayland note, the three text rules, advanced patterns, "Not a valid pattern" | `settings_ui::exclude`, `ignore_text`; `app_picker.rs` | Settings → Exclude apps | Tests `ignore_choices_only_touch_their_own_patterns`, `picker_list_fits_the_window`. Render `settings:exclude`, `OPEN_PICKER=1` | changed-by-design: the "Examples ▾" menu was replaced in 0.3 (#70) by the 6-digit / long numbers / words choices it used to fill in. FEATURES listed it from a stale string. |
| 5.7 | Shortcuts: five global (record / Type the shortcut / remove), note, Discover them, "Using an item", full reference | `settings_ui::shortcuts`; `shortcuts::record_field`; `keys::shortcut_reference` | Settings → Shortcuts | Tests `type_the_shortcut_works_through_its_own_controls`, `the_reference_shows_every_screen_once` (new). Render `settings:shortcuts`, `OPEN_POPOVER=type-shortcut` | OK (fixed in P9: "Using an item" was missing, and the reference is now two columns) |
| 5.8 | Privacy & secrets: intro, disclosure, temporary N s, wipe, detection, Secrets count, Manage, updates, Export history | `settings_ui::privacy`, `how_it_works` | Settings → Privacy & secrets | Test `update_settings_load_from_old_files_and_round_trip`. Render `settings:privacy` | OK |
| 5.9 | Advanced: Clipy import, Restore factory, clear system clipboard, skip one copy, hold ⌥ / ⇧ | `settings_ui::advanced` | Settings → Advanced | Tests `delete_gestures_are_off_for_new_settings_only`, `reset_word_is_asked_only_for_everything`. Render `settings:advanced`, `OPEN_DIALOG=reset` | OK |
| 5.10 | About: version, update states, library, health, privacy, beyond, Handy, credits ("Slate") | `about_ui::about`, `about_updates` | Settings → About | Tests `every_update_state_has_its_status_line`, `platform_in_plain_words`. Render `settings:about`, `UPDATE=available/none/failed/noinfo/checking` | OK |

## 6. Quick pop-up

| # | Feature | Where | How to reach | How verified | Status |
|---|---|---|---|---|---|
| 6.1 | Opens from any app ⇧⌘V; four positions | `popup::open_popup`; `hotkeys::handle_global_hotkeys` | Global shortcut | Tests `side_panel_grows_right_unless_the_screen_ends`, `the_preview_moves_the_popup_only_within_its_own_screen`. Render `OPEN_POPUP=1` | OK |
| 6.2 | One header: search, History / Snippets, Preview ⌃Space, Window | `popup::popup_header`, `take_popup_keys` | Pop-up | Tests `popup_keys_route_to_the_list`, `the_window_keys_work_in_the_popup` | OK |
| 6.3 | Search field ("Type to search" variants), can be off | `popup::search_hint`; `settings_ui::popup_settings` | Pop-up; Settings → Pop-up | Test `the_search_placeholder_names_the_scope` | changed-by-design: the placeholder names its scope ("Search history", "Search {folder}"), spec §6.7. |
| 6.4 | Rows: app icon on the tile, pin, title, badge, ⌘1–9, picture height, swatch, secrets by name | `popup::popup_row`, `popup_row_height` | Pop-up list | Tests `picture_rows_follow_the_picture_size_setting`, `popup_rows_are_named_and_secrets_never_spoken` | OK |
| 6.5 | Preview = the window's detail panel | `popup::popup_side_panel` → `detail.rs` | Preview button / ⌃Space | Tests `popup_size_is_the_list_plus_the_detail_panel`, `save_opens_the_dialog_and_enter_closes_the_popup` | OK |
| 6.6 | Without preview (compact) | `popup::popup_size` | ⌃Space, or the setting | Test `popup_size_is_the_list_plus_the_detail_panel` | OK |
| 6.7 | Snippets tab "Folder › Title"; description after a rest | `popup::popup_snippet_detail`, `description_due` | Tab in the pop-up | Test `description_opens_after_resting_and_restarts_on_a_new_item`. Render `POPUP_DESC=1` | OK |
| 6.8 | Footer: Open ClipCraft, Settings…, Clear history… at the right; can be off | `popup::popup_footer` | Pop-up | Test `popup_rows_are_named_and_secrets_never_spoken` | OK |
| 6.9 | Empty and no match | `popup::popup_empty` | Pop-up | Render `OPEN_POPUP=1 EMPTY=1`, `SEARCH=zzz` | OK |
| 6.10 | Strip and badges while ⌘ is held | `popup::strip_lines`, `paint_hint_in` | Hold ⌘ | Tests `the_strip_lists_six_keys`, `row_keycaps_while_command_is_held`. Render `SHOW_HINTS=1` | OK |
| 6.11 | A folder's shortcut opens the pop-up on that folder | `hotkeys::handle_global_hotkeys` → `popup::open_popup_folder` | Folder shortcut | Test `snippet_search_and_the_folder_popup` | OK |

## 7. Welcome, import and reset

| # | Feature | Where | How to reach | How verified | Status |
|---|---|---|---|---|---|
| 7.1 | Welcome: language, three steps, Start, Skip | `onboarding::welcome_ui`, `welcome_start`, `welcome_privacy` | First run; About → Show the welcome again | Tests `welcome_has_three_pages_on_a_mac_and_two_elsewhere`, `enter_walks_the_pages_and_never_applies_clipy`. Render `OPEN_WELCOME=1 WELCOME_PAGE=1/2/3` | changed-by-design: the paste-permission page is macOS only, so other systems get two pages (spec §6.6). |
| 7.2 | "Bring my Clipy settings over" | `onboarding::clipy_block` | Welcome, last page (macOS, Clipy found) | Tests `clipy_settings_are_not_applied_unless_ticked`, `reads_clipy_settings_by_name` | OK |
| 7.3 | "weren't found" / "none matched" outcomes | `onboarding::clipy_block` | Welcome | Test `clipy_outcomes` | changed-by-design: with no Clipy, the block isn't shown at all (#13). "None matched" is shown. |
| 7.4 | Restore factory: three levels, backup, type RESET | `onboarding::reset_ui` | Settings → Advanced | Test `reset_word_is_asked_only_for_everything`. Render `OPEN_DIALOG=reset`, `reset-everything` | OK |
| 7.5 | "Show the welcome again" | `about_ui::about` | Settings → About → Handy | Code. Render `settings:about` | OK |

## 8. Dialogs

| # | Dialog | Where | How verified | Status |
|---|---|---|---|---|
| 8.1 | Clear history? | `views::clear_dialog` | Tests `enter_in_a_dialog_presses_cancel`, `dialog_buttons_fit`. Render `OPEN_DIALOG=clear`, en / pt | OK |
| 8.2 | Restore factory settings | `onboarding::reset_ui` | Render `OPEN_DIALOG=reset`, `reset-everything` | OK |
| 8.3 | Save to Secrets | `secrets_ui::secret_dialog_ui` | Render `OPEN_DIALOG=secret` | OK |
| 8.4 | Change the value / Replace the value | `secrets_ui::change_value_ui` | Test `change_value_asks_then_writes_the_vault`. Render `change-value`, `replace-value` | OK |
| 8.5 | Lower the history limit? | `settings_ui` (lowering dialog) | Test `lowering_counts_and_applies`. Render `OPEN_DIALOG=lower` | OK |
| 8.6 | Remove old items? | `settings_ui` (lowering dialog) | Render `OPEN_DIALOG=old-items` | OK |
| 8.7 | Choose apps to exclude (+ loading) | `app_picker::open_app_picker` | Test `picker_list_fits_the_window`. Render `OPEN_PICKER=1` | OK |
| 8.8 | Type the shortcut | `shortcuts.rs` (`Manual`) | Tests `type_the_shortcut_builds_it_from_ticks_and_a_key`, `type_the_shortcut_works_through_its_own_controls`. Render `OPEN_POPOVER=type-shortcut` | OK |
| 8.9 | Welcome to ClipCraft | `onboarding::welcome_start` | Render `OPEN_WELCOME=1` | OK |
| 8.10 | ClipCraft is still running | `onboarding::close_hint_ui` | Render `OPEN_DIALOG=still-running` | OK |
| 8.11 | In-place deletes: folder, snippet, secret | `snippets_ui`, `secrets_ui` | Tests `delete_folder_asks_in_place_first`, `delete_snippet_asks_then_undo_restores_folder_and_shortcut`, `delete_secret_asks_in_place_first` | OK |
| 8.12 | Button order per system | `widgets::dialog_buttons_for`, `cancel_first` | Tests `dialog_button_order_per_system`, `two_button_dialogs_tab_cancel_then_confirm` | OK |

## 9. Messages (toasts)

| # | Kind and examples | Where | How verified | Status |
|---|---|---|---|---|
| 9.1 | Success: Copied, Pasted, Saved “{}” to Secrets, Formatted, Backup saved, Added to “{}” | `app` (pick, format, add to snippets); `secrets_ui`; `onboarding` | Code (each string). Render `CLIPCRAFT_TOAST=success` | OK |
| 9.2 | Info: Shown as {} code, Already tidy, Saving copies again, Paused | `app`; `snippets_ui`; `shell::toggle_saving` | Code. Render `TOAST=info` | OK |
| 9.3 | Error: clipboard, format, save secret, import | `app`; `snippets_ui::import_snippets`; `secrets_ui` | Test `errors_stay_at_least_six_seconds`. Render `TOAST=error` | changed-by-design: "Couldn't save the secret" is shown in the Save dialog, which stays open (see 4.8). The other three are toasts. |
| 9.4 | Undo: Deleted + Undo ⌘Z | `views::draw_undo`; `undo.rs` | Test `one_toast_at_a_time_the_newest`. Render `TOAST=undo` | OK |

## 10. Menu-bar / tray menu

| # | Item | Where | How verified | Status |
|---|---|---|---|---|
| 10.1 | History header (paused), Pinned header, numbered items, "11 – 20" groups, "Nothing copied yet" | `tray::menu_lines` | Tests `pinned_rows_have_their_own_header`, `tray_labels_while_paused`, `an_empty_history_still_has_every_command` | OK |
| 10.2 | Snippets header, folder submenus above / below, "Empty" | `tray::menu_lines` | Test `tray_menu_items_are_present_on_every_system` | OK |
| 10.3 | Secrets submenu with a lock, names only | `tray::menu_lines` | Test `tray_menu_items_are_present_on_every_system` | OK |
| 10.4 | Pause saving, Ignore next copy (tick), Clear history | `tray::menu_lines` | Test `tray_labels_while_paused` | changed-by-design: Pause has no tick. While paused it reads "Resume saving" (`09-04`, spec §6.10). |
| 10.5 | Open ClipCraft…, Edit snippets…, Manage secrets…, Settings… ⌘, | `tray::menu_lines` | Test `tray_menu_items_are_present_on_every_system` | OK |
| 10.6 | "Version {} is available…", Check for updates | `tray::menu_lines` | Test `tray_menu_items_are_present_on_every_system` | OK |
| 10.7 | Quit ClipCraft ⌘Q | `tray::menu_lines` | Test `tray_menu_items_are_present_on_every_system` | changed-by-design: the ⌘Q key is shown on macOS only. The item is there on every system. |
| 10.8 | Icons for pinned / temporary, pictures, swatches | `tray::label`, `thumbnail`, `swatch` | Code | OK |
| 10.9 | Icon styles Clipboard / Stack / Bookmark | `tray::glyph`; `settings_ui::menu` | Code. Render `settings:menu` | OK |

## 11. Keyboard shortcuts

| # | Scope | Where | How verified | Status |
|---|---|---|---|---|
| 11.1 | Global: history, snippets, secrets, clear, settings; per folder and per snippet | `store::Settings`; `hotkeys::HotkeysState::apply`, `handle_global_hotkeys` | Tests `records_any_mix_of_modifiers`, `every_key_name_is_a_valid_shortcut` | OK |
| 11.2 | Window: ⌥⌘← →, ⌥⌘1–4, ⌘,, ⌥⌘P, ⌥⌘⌫, ⌘Q | `app::global_keys` | Tests `navigation_reaches_every_section`, `clear_history_keys_avoid_the_x11_session_killer` | changed-by-design: Clear history is Ctrl+Shift+Delete off the Mac (see 2.16). |
| 11.3 | History: all 16 keys | `history_ui::history_keys` | Tests `edit_keys_go_to_the_list_only_when_nothing_is_being_typed`, `arrow_steps_stay_in_the_list` | OK |
| 11.4 | Snippets: all listed keys | `keys::take_list_keys`; `snippets_ui` | Tests `arrows_and_enter_reach_the_list_from_its_search_box`, `without_a_text_field_every_key_goes_to_the_list` | OK |
| 11.5 | Secrets: all listed keys | `keys::take_list_keys`; `secrets_ui` | Same tests as 11.4 | OK |
| 11.6 | Settings ⌥⌘↑ ↓ | `app::global_keys` | Test `navigation_reaches_every_section` | OK |
| 11.7 | Pop-up: all listed keys | `popup::take_popup_keys` | Tests `popup_keys_route_to_the_list`, `window_and_popup_share_the_item_keys` | changed-by-design: ⌥⌘⌫ is Ctrl+Shift+Delete off the Mac (see 2.16). |
| 11.8 | While choosing: hold ⌥ deletes, ⇧ pastes then deletes | `history_ui::modified_use`; `settings_ui::advanced` | Test `delete_gestures_are_off_for_new_settings_only` | OK (in the window, as in 0.4, and now named so on the Shortcuts page) |

## 12. Accessibility

| # | Feature | Where | How verified | Status |
|---|---|---|---|---|
| 12.1 | Screen-reader names with state; "Hidden item"; secrets by name | `theme::accessible`; `views::spoken_title`; `widgets` | Tests `components_have_names_roles_and_states`, `history_rows_are_named_and_never_read_a_value`, `sidebar_and_rail_items_are_named`, `hand_drawn_controls_have_names_and_states` | OK |
| 12.2 | Focus ring and reading-order Tab | `theme` focus ring | Tests `history_tab_order_is_reading_order`, `tab_focus_shows_a_ring_in_layout_order` | OK |
| 12.3 | Enter presses the focused button; in a list it uses the item | `keys::enter_for_list` | Tests `enter_goes_to_a_focused_button_not_the_list`, `enter_presses_the_focused_component` | OK |
| 12.4 | AA contrast in every theme and accent | `theme` tokens; `tools/tokens.py` | Tests `token_pairs_reach_aa_in_every_theme_and_accent`, `rust_tokens_equal_tokens_py`; `tokens.py`: 0 below AA | OK |
| 12.5 | Text ≥ 11 pt, controls ≥ 32 pt | `theme::tok` | Tests `type_scale_is_eleven_points_or_more`, `gallery_targets_are_32_points_or_more` | OK |
| 12.6 | Interface size, density, reduce motion | `settings_ui::appearance` | Tests `reduce_motion_keeps_only_opacity_fades`, `look_hooks_set_the_right_fields` | OK |
| 12.7 | English and Portuguese | `i18n.rs`, `i18n_pt.rs` | Tests `every_visible_text_has_a_portuguese_entry`, `every_portuguese_entry_is_used` (new), `per_os_sentences_need_both_entries` (new). Render sweep in pt | OK |

## 13. Behaviour with no screen of its own

| # | Behaviour | Where | How verified | Status |
|---|---|---|---|---|
| 13.1 | Clipboard watcher; temporary items removed every 0.5 s, never on disk | `monitor.rs`; `db.rs` | Tests `expiry_removes_sensitive`, `saves_only_what_changed_and_keeps_order` | OK |
| 13.2 | Sensitive-text spotting (Luhn, key prefixes, passwords) | `store::detect_sensitive` | Tests `detects_cards`, `detects_passwords_and_keys` | OK |
| 13.3 | Secrets in the system vault; fingerprints keep them out of history | `secrets.rs`; `store` | Tests `fingerprint_key_is_kept_locally_and_reused`, `copies_of_a_secret_show_as_its_name` | OK |
| 13.4 | Short-lived, confidential, other-device copies | `platform`; `monitor` | Test `duplicates_sorting_and_confidential` | OK |
| 13.5 | Duplicates: save again or replace | `store` | Test `duplicates_sorting_and_confidential` | OK |
| 13.6 | SQLite, data folder, `CLIPCRAFT_DATA_DIR`, `--screenshot` hooks | `db.rs`; `main.rs`; `app::new`, `screenshot::check_store` | Tests `opens_a_database_from_an_earlier_version`; every render of the sweep | OK |
| 13.7 | Daily update check, no personal data | `update.rs` | Tests `at_most_once_a_day_and_never_when_off`, `user_agent_is_name_version_and_system_only` | OK |
| 13.8 | Start at login, start hidden, Dock icon, tray styles | `platform`; `settings_ui` | Code | OK |
| 13.9 | Clipy import, .json import / export, history export, backup before reset | `importer.rs`; `snippets_ui`; `settings_ui`; `onboarding` | Tests `reads_clipy_snippet_export`, `export_then_import_never_duplicates`, `import_message_counts_in_both_languages` | OK (picture snippets: #120) |
| 13.10 | Bundled symbol fonts on Windows and Linux | `fonts.rs` | Test `every_glyph_the_app_draws_is_covered` (macOS and Linux Docker) | OK |

## 14. Items FEATURES.md left open

| # | Item | Where | How verified | Status |
|---|---|---|---|---|
| 14.1 | Accent, glow, glass, grid kept; High contrast draws none | `settings_ui::appearance`; `theme::palette_for` | Tests `high_contrast_draws_no_effects`, `optional_themes_ignore_the_accent` | OK |
| 14.2 | Theme choice stays in Settings → Appearance | `settings_ui::appearance` | Test `clicking_a_theme_card_applies_both_fields` | OK |
| 14.3 | Links get a chain-link tile; no file kind | `detail::is_link`, `text_tile` | Test `a_single_url_text_gets_the_link_tile`. Render `SELECT=link` | OK |
| 14.4 | Folder count, shortcut on a second line | `shell::nav_entries` | Tests `sidebar_badges_sit_beside_the_counts`, `sidebar_labels_fit_in_both_languages` | OK |
| 14.5 | Hold ⌥ / ⇧ kept as settings and in the shortcut list | `settings_ui::advanced`, `shortcuts` ("Using an item" → "While choosing") | Render `settings:shortcuts`, en / pt | OK (fixed in P9: it was missing from the list) |
| 14.6 | Emoji icon set | `settings_ui::appearance`; `icons.rs` | Test `every_icon_renders_as_lines_and_its_emoji_is_covered` | OK |
| 14.7 | Credits name the "Slate" design | `about_ui::about` | Test in `about_ui.rs`. Render `settings:about` | OK |
