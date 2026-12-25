use super::*;
use crate::theme::Os;

const ALL_OS: [Os; 4] = [Os::Mac, Os::Windows, Os::Gnome, Os::Kde];

/// The ids of the menu's own items (not the clips, snippets and secrets), top to bottom.
fn command_ids(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|l| match l {
            Line::Item { id, .. } | Line::Check { id, .. } if !id.contains(':') => Some(id.clone()),
            _ => None,
        })
        .collect()
}

fn tree_folder(id: u64, name: &str, parent: Option<u64>, titles: &[(u64, &str)]) -> store::Folder {
    store::Folder {
        id,
        name: name.into(),
        enabled: true,
        parent,
        snippets: titles
            .iter()
            .map(|(i, t)| store::Snippet {
                id: *i,
                title: (*t).into(),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

/// The Snippets part of the menu: from its header to the separator after it.
fn snippet_lines(folders: Vec<store::Folder>) -> Vec<Line> {
    crate::i18n::set_language(crate::i18n::Language::English);
    let mut s = Store::empty(None);
    s.settings.tray_show_snippets = true;
    s.settings.snippets_above_history = true;
    s.folders = folders;
    let lines = menu_lines(&s, None, Os::Mac);
    let start = header_at(&lines, "Snippets").expect("a Snippets header") + 1;
    let end = lines[start..]
        .iter()
        .position(|l| matches!(l, Line::Separator))
        .map_or(lines.len(), |n| start + n);
    lines[start..end].to_vec()
}

fn item_ids(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|l| match l {
            Line::Item { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect()
}

/// Snippet folders are a tree of menus named by their own names (#365): loose snippets
/// straight in the menu first, then each folder's snippets before its sub-folders, with the
/// ids `snip:<id>` unchanged, an empty sub-folder saying "Empty", and a disabled parent
/// taking everything under it away.
#[test]
fn snippet_folders_are_a_tree_of_menus() {
    let mut loose = tree_folder(1, "No folder", None, &[(10, "loose & free")]);
    loose.loose = true;
    let python = tree_folder(2, "python", None, &[(20, "main")]);
    let io = tree_folder(3, "io", Some(2), &[(30, "read"), (31, "write")]);
    let data = tree_folder(4, "data", Some(2), &[]);
    let off = tree_folder(5, "off", None, &[(50, "hidden")]);
    let mut off_child = tree_folder(6, "inside", Some(5), &[(60, "also hidden")]);
    off_child.enabled = true;
    let mut off = off;
    off.enabled = false;
    let top = snippet_lines(vec![loose, python, io, data, off, off_child]);

    assert_eq!(item_ids(&top), ["snip:10"], "loose snippets come first");
    assert!(matches!(&top[0], Line::Item { text, .. } if text == "loose && free"));
    let subs: Vec<&Line> = top
        .iter()
        .filter(|l| matches!(l, Line::Sub { .. }))
        .collect();
    assert_eq!(
        subs.len(),
        1,
        "one top-level folder; the disabled one and its child are out"
    );
    let Line::Sub { text, lines } = subs[0] else {
        panic!("not a folder menu")
    };
    assert_eq!(text, "python", "named by its own name, not a path");
    assert_eq!(item_ids(lines), ["snip:20"]);
    assert!(
        matches!(lines[0], Line::Item { .. }),
        "its snippets come before its sub-folders"
    );
    let names: Vec<&str> = lines
        .iter()
        .filter_map(|l| match l {
            Line::Sub { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["io", "data"], "sub-folders in the sidebar's order");
    let Line::Sub {
        lines: io_lines, ..
    } = &lines[1]
    else {
        panic!("not a folder menu")
    };
    assert_eq!(item_ids(io_lines), ["snip:30", "snip:31"]);
    let Line::Sub {
        lines: data_lines, ..
    } = &lines[2]
    else {
        panic!("not a folder menu")
    };
    assert!(
        matches!(data_lines.as_slice(), [Line::Note(n)] if n == "Empty"),
        "an empty sub-folder says so"
    );
}

/// A top-level folder that holds only sub-folders is a menu of those, not "Empty"; a
/// disabled sub-folder is left out of an enabled parent; `&` in a folder name is doubled.
#[test]
fn a_folder_of_only_sub_folders_and_a_disabled_sub_folder() {
    let a = tree_folder(1, "R&D", None, &[]);
    let b = tree_folder(2, "kept", Some(1), &[(20, "x")]);
    let mut c = tree_folder(3, "dropped", Some(1), &[(30, "y")]);
    c.enabled = false;
    let top = snippet_lines(vec![a, b, c]);
    let [Line::Sub { text, lines }] = top.as_slice() else {
        panic!("{top:?}")
    };
    assert_eq!(text, "R&&D");
    assert!(matches!(lines.as_slice(), [Line::Sub { text, .. }] if text == "kept"));
}

#[test]
fn every_tray_mark_draws_a_distinct_visible_glyph() {
    let glyphs: Vec<_> = TrayIconMark::ALL
        .into_iter()
        .map(|mark| (mark, mark_alpha(mark, 44)))
        .collect();
    for (index, (mark, pixels)) in glyphs.iter().enumerate() {
        assert_eq!(pixels.len(), 44 * 44, "{mark:?} has the expected canvas");
        assert!(
            pixels.iter().any(|alpha| *alpha > 0),
            "{mark:?} has visible artwork"
        );
        assert!(
            pixels.contains(&0),
            "{mark:?} does not fill the whole canvas"
        );
        for (other, other_pixels) in &glyphs[index + 1..] {
            assert_ne!(pixels, other_pixels, "{mark:?} differs from {other:?}");
        }
    }
}

/// The monochrome ClipCraft mark is a solid clipboard 42 px tall on a 44 px canvas: its
/// clip sits in a notch at the top, and the selected row (a box holding a check and a dash)
/// and the two text lines are cut out of it. The picker, the template icon and the blue
/// Windows/Linux mask all use it.
#[test]
fn the_monochrome_clipcraft_mark_is_a_solid_clipboard() {
    let n = 44usize;
    let image = image::load_from_memory(include_bytes!(
        "../../../../assets/icons/tray/clipcraft-mark.png"
    ))
    .expect("the committed mark decodes")
    .to_rgba8();
    assert_eq!((image.width(), image.height()), (44, 44));
    let alpha = mark_alpha(TrayIconMark::AppMark, n);
    assert_eq!(alpha.len(), n * n);
    let at = |x: usize, y: usize| alpha[y * n + x];
    let solid_in = |cells: Vec<(usize, usize)>| -> Vec<(usize, usize)> {
        cells
            .into_iter()
            .filter(|&(x, y)| at(x, y) >= 128)
            .collect()
    };
    // It is nearly as tall as the canvas, narrower than it, and centred both ways.
    let column = solid_in((0..n).map(|y| (n / 2, y)).collect());
    let (top, bottom) = (column[0].1, column[column.len() - 1].1);
    assert!(bottom - top + 1 >= 40, "tall: {top}..{bottom}");
    assert!(
        top.abs_diff(n - 1 - bottom) <= 1,
        "centred: {top}..{bottom}"
    );
    let row = solid_in((0..n).map(|x| (x, n / 2 + 3)).collect());
    let (left, right) = (row[0].0, row[row.len() - 1].0);
    assert!(right - left + 1 < bottom - top + 1, "taller than wide");
    assert!(
        left.abs_diff(n - 1 - right) <= 1,
        "centred: {left}..{right}"
    );
    // The body is solid; the clip sits above it with a gap between them.
    assert!(at(8, 25) >= 200, "the body is solid");
    assert!(at(22, 3) >= 200, "the clip is solid");
    assert!(at(22, 7) < 64, "a gap between the clip and the body");
    // The selected row is a box cut out of the body, with a solid check and dash in it.
    assert!(at(28, 14) < 64, "the row's box is cut out");
    assert!(at(14, 19) >= 200, "the check is solid");
    assert!(at(27, 17) >= 200, "the dash after the check is solid");
    // The text lines below it are cut out too.
    assert!(at(21, 29) < 64, "the first line is cut out");
    // It is black with transparency, so a template icon tints it from the shape alone.
    assert!(
        image.pixels().all(|p| p[3] == 0 || p.0[..3] == [0, 0, 0]),
        "no colour in a monochrome mark"
    );
}

/// Both ClipCraft icons draw: the colour one keeps its colours (not a mask), the monochrome
/// one is a mask, and the two differ.
#[test]
fn the_two_clipcraft_icons_differ_and_only_the_colour_one_has_colour() {
    let colour = app_icon_rgba(44);
    assert!(
        colour
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] > 0 && p[..3] != [0, 0, 0])
    );
    assert_ne!(
        mark_alpha(TrayIconMark::AppIcon, 44),
        mark_alpha(TrayIconMark::AppMark, 44)
    );
}

fn find<'a>(lines: &'a [Line], want: &str) -> Option<&'a Line> {
    lines
        .iter()
        .find(|l| matches!(l, Line::Item { id, .. } | Line::Check { id, .. } if id == want))
}

fn header_at(lines: &[Line], text: &str) -> Option<usize> {
    lines
        .iter()
        .position(|l| matches!(l, Line::Header(h) if h == text))
}

/// Every item is there on every system, in the spec's order (§6.10), and each id still means
/// what `parse` reads (menu ids never change).
#[test]
fn tray_menu_items_are_present_on_every_system() {
    let mut s = crate::views::demo_store();
    s.settings.tray_clear_item = true;
    for os in ALL_OS {
        let lines = menu_lines(&s, Some("9.9.9"), os);
        assert_eq!(
            command_ids(&lines),
            [
                PAUSE,
                IGNORE_NEXT,
                CLEAR,
                SHOW,
                SNIPPETS,
                SECRETS,
                SETTINGS,
                #[cfg(not(feature = "app-store"))]
                UPDATE,
                #[cfg(not(feature = "app-store"))]
                CHECK_UPDATES,
                QUIT
            ],
            "{os:?}"
        );
        for id in command_ids(&lines) {
            assert!(parse(&id).is_some(), "{os:?}: {id} is not read back");
        }
        // The clips, snippets and secrets the menu lists are read back too.
        let mut picked = 0;
        let mut walk = vec![lines.clone()];
        while let Some(ls) = walk.pop() {
            for l in ls {
                match l {
                    Line::Item { id, .. } if id.contains(':') => {
                        assert!(parse(&id).is_some(), "{id}");
                        picked += 1;
                    }
                    Line::Sub { lines, .. } => walk.push(lines),
                    _ => {}
                }
            }
        }
        assert!(
            picked > 10,
            "{os:?}: the demo history, snippets and secrets are listed"
        );
        // Settings… shows its key everywhere (⌘, / Ctrl+,); Quit shows ⌘Q on the Mac only.
        assert!(
            matches!(find(&lines, SETTINGS), Some(Line::Item { accel: Some(a), .. }) if a == "CmdOrCtrl+Comma")
        );
        let quit_key = matches!(find(&lines, QUIT), Some(Line::Item { accel: Some(_), .. }));
        assert_eq!(quit_key, os == Os::Mac, "{os:?}");
        // The update line only while a newer version is out.
        assert!(find(&menu_lines(&s, None, os), UPDATE).is_none());
    }
}

/// "Pinned" names the pinned rows above the history (`09-01`); the history's own numbered
/// rows come after its header, with number keys.
#[test]
fn pinned_rows_have_their_own_header() {
    let s = crate::views::demo_store();
    assert!(
        s.clips.iter().any(|c| c.pinned),
        "the demo data has pinned items"
    );
    let lines = menu_lines(&s, None, Os::Mac);
    let pinned = header_at(&lines, crate::i18n::t("Pinned")).expect("a Pinned header");
    let history = header_at(&lines, crate::i18n::t("History")).expect("a History header");
    assert!(pinned < history);
    let between: Vec<&Line> = lines[pinned + 1..history].iter().collect();
    let pinned_ids: Vec<String> = s
        .ordered()
        .iter()
        .filter(|c| c.pinned)
        .map(|c| format!("clip:{}", c.id))
        .collect();
    assert_eq!(between.len(), pinned_ids.len());
    assert!(
        between
            .iter()
            .zip(&pinned_ids)
            .all(|(l, id)| matches!(l, Line::Item { id: i, accel: None, .. } if i == id))
    );
    assert!(matches!(&lines[history + 1], Line::Item { accel: Some(a), .. } if a == "CmdOrCtrl+1"));
    // Without pinned items there is no Pinned header.
    let mut none = crate::views::demo_store();
    none.clips.iter_mut().for_each(|c| c.pinned = false);
    assert!(header_at(&menu_lines(&none, None, Os::Mac), crate::i18n::t("Pinned")).is_none());
}

/// #228: a pin the person named shows its title in the menu, in the order they gave the pins;
/// an unpinned item shows its text as always.
#[test]
fn pinned_rows_show_their_title_and_the_order_given() {
    let mut s = crate::store::Store::empty(None);
    s.settings.save_duplicates = false;
    for t in ["one", "two", "three"] {
        s.add_text(t.to_string());
    }
    let id =
        |s: &crate::store::Store, t: &str| s.clips.iter().find(|c| c.text() == Some(t)).unwrap().id;
    for t in ["one", "two"] {
        let i = id(&s, t);
        s.clips
            .iter_mut()
            .find(|c| c.id == i)
            .unwrap()
            .set_pinned(true);
    }
    let two = id(&s, "two");
    s.rename_clip(two, "Greeting");
    let one = id(&s, "one");
    s.move_pins(&[one], crate::reorder::MoveTo::Top).unwrap();
    let lines = menu_lines(&s, None, Os::Mac);
    let items: Vec<String> = lines
        .iter()
        .filter_map(|l| match l {
            Line::Item { text, id, .. } if id.starts_with("clip:") => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert!(items[0].contains("one"), "{items:?}");
    assert!(
        items[1].contains("Greeting") && !items[1].contains("two"),
        "{items:?}"
    );
    assert!(items[2].contains("three"), "{items:?}");
}

/// While paused the pause item reads "Resume saving" and has no tick (spec §6.10), and the
/// history header says it is paused; its id is the same.
#[test]
fn tray_labels_while_paused() {
    let mut s = crate::views::demo_store();
    for paused in [false, true] {
        s.paused = paused;
        let lines = menu_lines(&s, None, Os::Windows);
        let want = if paused {
            crate::i18n::t("Resume saving")
        } else {
            crate::i18n::t("Pause saving")
        };
        assert!(
            matches!(find(&lines, PAUSE), Some(Line::Item { text, .. }) if text == want),
            "paused={paused}"
        );
        assert!(
            !lines
                .iter()
                .any(|l| matches!(l, Line::Check { id, .. } if id == PAUSE)),
            "never a ticked item"
        );
        let header = if paused {
            crate::i18n::t("History (paused)")
        } else {
            crate::i18n::t("History")
        };
        assert!(header_at(&lines, header).is_some());
    }
    assert!(matches!(parse(PAUSE), Some(Action::TogglePause)));
    // Ignore next copy keeps its tick.
    s.ignore_next = true;
    assert!(matches!(
        find(&menu_lines(&s, None, Os::Mac), IGNORE_NEXT),
        Some(Line::Check { checked: true, .. })
    ));
}

/// Nothing copied yet (`09-04`): the history header with its note, and every command.
#[test]
fn an_empty_history_still_has_every_command() {
    let s = crate::views::empty_demo_store();
    let lines = menu_lines(&s, None, Os::Gnome);
    let history = header_at(&lines, crate::i18n::t("History")).unwrap();
    assert!(
        matches!(&lines[history + 1], Line::Note(n) if n == crate::i18n::t("Nothing copied yet"))
    );
    assert!(header_at(&lines, crate::i18n::t("Pinned")).is_none());
    for id in [
        PAUSE,
        IGNORE_NEXT,
        SHOW,
        SNIPPETS,
        SECRETS,
        SETTINGS,
        #[cfg(not(feature = "app-store"))]
        CHECK_UPDATES,
        QUIT,
    ] {
        assert!(find(&lines, id).is_some(), "{id}");
    }
    // Clear history is there but off while there is nothing to clear.
    if let Some(Line::Item { enabled, .. }) = find(&lines, CLEAR) {
        assert!(!enabled);
    }
}

/// The store updates the store edition (App Review 2.4.5 vii): its menu has no update item,
/// not even when settings written by the other copy remember a newer version.
#[cfg(feature = "app-store")]
#[test]
fn the_store_edition_menu_has_no_update_items() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let s = Store::empty(None);
    let ids = command_ids(&menu_lines(&s, Some("9.9.9"), Os::Mac));
    assert!(ids.iter().any(|i| i == QUIT), "a whole menu");
    assert!(!ids.iter().any(|i| i == CHECK_UPDATES || i == UPDATE));
}
