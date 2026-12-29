# Searching by app, by date and by kind

The search box of History and of the pop-up finds text, and can also narrow the list by the app
an item was copied from, by the day it was copied and by what it is (a link, a colour or code).
Type a filter in the box, then a space:
it moves to a chip under the box and the list stays narrowed.

| Type | It keeps |
| --- | --- |
| `app:Safari` | items copied from an app whose name starts with `Safari`, any case. A name with spaces goes in quotes: `app:"Google Chrome"` |
| `today`, `yesterday` | items copied on that day |
| `7d`, `30d` | items copied in the last 7 (or 30) days, today included. Any whole number from 1 to 3650 |
| `since:2026-12-01` | items copied on that day or later |
| `until:2026-12-31` | items copied on that day or earlier |
| `is:link` | items that are one web address and nothing else (a sentence with a link in it is text) |
| `is:color` (or `is:colour`) | colour codes, as Settings → Content types reads them: the same items that show a swatch |
| `is:code` | items shown as code in a language |

- **Days are your days.** A day runs from midnight to midnight in your computer's time zone, so
  "yesterday" is the day before today where you are, and a day when the clocks change is 23 or 25
  hours long. "Copied" is the time of the latest copy, the one the list shows.
- **Several filters.** They narrow each other: `app:Safari 7d`, or `since:2026-12-01
  until:2026-12-05` for a range. Two `app:` filters let through items from either app, and two
  `is:` filters items of either kind: `is:link is:color`.
- **With the rest of the search.** What is not a filter is searched as before, in the mode from
  Settings, and the kind filter in the sidebar (Text, Images, ...) still applies. `invoice
  app:Safari yesterday` finds "invoice" copied from Safari yesterday.
- **Words in your language.** The English words work in every language. ClipCraft also takes
  the words of its own language, for example `heute`, `gestern`, `7t` and `seit:2026-12-01` in
  German, and `art:farbe` for `is:color`. The tooltip of the search box shows them in your language.
- **A word on its own** (`today`, `7d`) becomes a filter only when you type the space after it, so
  starting to type "today's notes" does not empty the list. To search for the word itself, put it
  in quotes: `"today"`. `app:`, `since:`, `until:` and `is:` narrow the list while you are still typing.
- **Anything else is text.** A date that does not exist (`since:2026-02-30`), a date written
  another way, an empty `app:`, a word after `is:` that is not a kind, or a word that is not one of the above is
  searched for as text.

## Removing a filter

- **Backspace** in the empty search box removes the last chip. With letters in the box it
  deletes the letters first.
- **Click** the x on a chip, or Tab to it and press Space or Enter.
- **Esc** clears the text, and then the chips.
- When nothing matches, the **Clear filters** button gets the list back.

## What a filter never shows

Hidden items and saved secrets keep the rules they always had: they are found by their kind, never
by their text. An `app:` filter never lets one of them through, so it cannot be used to find out
which app a secret came from, and an `is:` filter never lets one through either, so it cannot be
used to find out what one holds. A date filter treats them like any other item in the list, which
already shows when they were copied.

Filters work on History and in the pop-up's History tab. Snippets and Secrets search their text
only. A script or an AI tool (MCP) searches with its own arguments, not with these words.
