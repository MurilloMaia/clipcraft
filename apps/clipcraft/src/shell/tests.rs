use super::*;
use crate::i18n::Language;
use crate::theme::tests::a11y_check::{context, frame, input, named};
use eframe::egui::accesskit::{Role, Toggled};

fn model(tab: Tab) -> NavModel {
    NavModel {
        tab,
        filter: Filter::All,
        filter_counts: vec![
            (Filter::All, 18),
            (Filter::Text, 14),
            (Filter::Images, 1),
            (Filter::Pinned, 2),
            (Filter::Temporary, 2),
            (Filter::Secrets, 3),
        ],
        folders: vec![
            FolderInfo {
                id: 7,
                name: "Replies".into(),
                count: 4,
                hotkey: "CmdOrCtrl+Alt+R".into(),
                enabled: true,
                ..Default::default()
            },
            FolderInfo {
                id: 8,
                name: "Stamps".into(),
                count: 2,
                hotkey: String::new(),
                enabled: false,
                ..Default::default()
            },
        ],
        all_hotkey: "CmdOrCtrl+Shift+B".into(),
        snip_all: false,
        sel_folder: Some(7),
        secrets: 3,
        section: Section::General,
        update: true,
    }
}

/// A context sized like a window of `w` × `h` points.
fn sized(w: f32, h: f32, events: Vec<egui::Event>) -> egui::RawInput {
    // The clock moves a second per frame, so scrolling (animated) gets where it goes.
    thread_local!(static CLOCK: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) });
    let time = CLOCK.with(|c| {
        c.set(c.get() + 1.0);
        c.get()
    });
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))),
        events,
        time: Some(time),
        ..Default::default()
    }
}

fn key(k: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

#[test]
fn sidebar_mode_for_width_follows_the_breakpoints() {
    assert_eq!(sidebar_mode_for_width(760.0), SidebarMode::Rail);
    assert_eq!(sidebar_mode_for_width(859.9), SidebarMode::Rail);
    assert_eq!(sidebar_mode_for_width(860.0), SidebarMode::Full);
    assert_eq!(sidebar_mode_for_width(900.0), SidebarMode::Full);
    assert_eq!(SidebarMode::Full.width(), 224.0);
    assert_eq!(SidebarMode::Rail.width(), 52.0);
    // The detail panel: 300 below 900, 340 from 900 (resizable), and the list keeps 320.
    assert_eq!(detail_size(760.0), (300.0, 300.0, 300.0));
    assert_eq!(detail_size(880.0), (300.0, 300.0, 300.0));
    assert_eq!(detail_size(900.0).0, 340.0);
    for w in (760..1600).step_by(20) {
        let w = w as f32;
        let (def, min, max) = detail_size(w);
        assert!(min <= def && def <= max, "{w}");
        let list = w - sidebar_mode_for_width(w).width() - max;
        assert!(list >= tok::LIST_MIN_W, "{w}: the list keeps {list}");
    }
}

/// The sidebar's children: History's filters follow the chip rule (All always; the others
/// when they have items or are chosen), only the current tab's group is open, and the update
/// dot is on Settings while another tab is current, on About inside Settings.
#[test]
fn sidebar_filter_visibility_and_groups() {
    crate::i18n::set_language(Language::English);
    let mut m = model(Tab::History);
    m.filter_counts = vec![
        (Filter::All, 3),
        (Filter::Text, 3),
        (Filter::Images, 0),
        (Filter::Pinned, 0),
        (Filter::Temporary, 0),
        (Filter::Secrets, 0),
    ];
    m.filter = Filter::Pinned;
    let e = nav_entries(&m);
    let filters: Vec<Filter> = e
        .iter()
        .filter_map(|e| {
            if let NavTarget::Filter(f) = e.target {
                Some(f)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(filters, vec![Filter::All, Filter::Text, Filter::Pinned]);
    assert!(
        e.iter()
            .all(|e| !matches!(e.target, NavTarget::Folder(_) | NavTarget::Section(_)))
    );
    let history = &e[0];
    assert!(history.open && !history.current);
    assert!(
        e.iter()
            .find(|e| e.target == NavTarget::Tab(Tab::Settings))
            .unwrap()
            .dot
    );
    // Nothing copied: All alone.
    m.filter = Filter::All;
    m.filter_counts.iter_mut().for_each(|(_, n)| *n = 0);
    assert_eq!(nav_entries(&m).iter().filter(|e| e.child).count(), 1);

    let s = nav_entries(&model(Tab::Settings));
    assert_eq!(
        s.iter()
            .filter(|e| matches!(e.target, NavTarget::Section(_)))
            .count(),
        // The store edition has no AI tools page.
        Section::ALL.len()
    );
    // The sections sit under four headings (docs/specs/settings-ia.md §2): each heading is
    // on the first section of its group, in the list's order, and nowhere else.
    let headed: Vec<(Section, String)> = s
        .iter()
        .filter_map(|e| match (e.target, &e.heading) {
            (NavTarget::Section(sec), Some(h)) => Some((sec, h.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        headed.iter().map(|(sec, _)| *sec).collect::<Vec<_>>(),
        [
            Section::General,
            Section::History,
            Section::Privacy,
            Section::Data
        ]
    );
    assert_eq!(
        headed.iter().map(|(_, h)| h.as_str()).collect::<Vec<_>>(),
        [
            "App",
            "Copy and paste",
            "Privacy and access",
            "Data and help"
        ]
    );
    // A group's sections are neighbours: no group shows twice.
    let groups: Vec<_> = Section::ALL.iter().map(|s| s.group()).collect();
    let mut runs = groups.clone();
    runs.dedup();
    assert_eq!(runs.len(), 4, "{groups:?}");
    assert!(
        nav_entries(&model(Tab::History))
            .iter()
            .all(|e| e.heading.is_none()),
        "only Settings has headings"
    );
    assert!(
        !s.iter()
            .find(|e| e.target == NavTarget::Tab(Tab::Settings))
            .unwrap()
            .dot
    );
    assert!(
        s.iter()
            .find(|e| e.target == NavTarget::Section(Section::About))
            .unwrap()
            .dot
    );
    let sn = nav_entries(&model(Tab::Snippets));
    let kids: Vec<NavTarget> = sn.iter().filter(|e| e.child).map(|e| e.target).collect();
    assert_eq!(
        kids,
        vec![
            NavTarget::AllSnippets,
            NavTarget::Folder(7),
            NavTarget::Folder(8),
            NavTarget::NewFolder
        ]
    );
    // A folder left out of the menu and the pop-up is dimmed, as in the old folder column.
    let muted: Vec<NavTarget> = sn.iter().filter(|e| e.muted).map(|e| e.target).collect();
    assert_eq!(muted, vec![NavTarget::Folder(8)]);
    let secrets = nav_entries(&model(Tab::Secrets));
    assert!(
        secrets
            .iter()
            .find(|e| e.target == NavTarget::Tab(Tab::Secrets))
            .unwrap()
            .current
    );
    assert_eq!(secrets.iter().filter(|e| e.child).count(), 0);
}

/// #229: a sub-folder is one step in from its folder, a folder with sub-folders says whether
/// they are folded, and a screen reader hears both.
#[test]
fn sub_folders_are_indented_and_the_parent_says_it_is_folded() {
    let mut m = model(Tab::Snippets);
    m.folders[0].fold = Some(false);
    m.folders.insert(
        1,
        FolderInfo {
            id: 70,
            name: "Greetings".into(),
            count: 2,
            enabled: true,
            depth: 1,
            path: "Replies › Greetings".into(),
            ..Default::default()
        },
    );
    let sn = nav_entries(&m);
    let entry = |id: u64| {
        sn.iter()
            .find(|e| e.target == NavTarget::Folder(id))
            .unwrap()
    };
    assert_eq!((entry(7).depth, entry(70).depth), (0, 1));
    assert_eq!(entry(7).fold, Some(false));
    assert!(
        entry(7).name.contains("sub-folders shown"),
        "{}",
        entry(7).name
    );
    assert_eq!(entry(70).path, "Replies › Greetings");
    assert_eq!(entry(8).fold, None);
    m.folders[0].fold = Some(true);
    assert!(
        nav_entries(&m)
            .iter()
            .find(|e| e.target == NavTarget::Folder(7))
            .unwrap()
            .name
            .contains("sub-folders hidden")
    );
}

/// #360: a folder kept away from AI tools has its own icon in the sidebar (not the colour
/// alone) and a screen reader hears it.
#[test]
fn a_folder_kept_from_ai_tools_says_so_in_the_sidebar() {
    let mut m = model(Tab::Snippets);
    m.folders[1].kept = true;
    let sn = nav_entries(&m);
    let entry = |id: u64| {
        sn.iter()
            .find(|e| e.target == NavTarget::Folder(id))
            .unwrap()
    };
    assert_eq!(entry(8).icon, Icon::EyeOff);
    assert!(
        entry(8).name.contains("not shared with AI tools"),
        "{}",
        entry(8).name
    );
    assert_eq!(entry(7).icon, Icon::Folder);
    assert!(!entry(7).name.contains("AI tools"));
}

/// Choosing each kind of item lands where it should, and the shortcuts reach every tab.
#[test]
fn navigation_reaches_every_section() {
    let mut sel = NavSel {
        tab: Tab::History,
        filter: Filter::All,
        snip_all: false,
        sel_folder: Some(7),
        section: Section::General,
    };
    for tab in Tab::ALL {
        assert!(sel.apply(NavTarget::Tab(tab)).focus_search);
        assert_eq!(sel.tab, tab);
    }
    assert!(sel.apply(NavTarget::Filter(Filter::Pinned)).reset_selection);
    assert_eq!((sel.tab, sel.filter), (Tab::History, Filter::Pinned));
    assert!(!sel.apply(NavTarget::Filter(Filter::Pinned)).reset_selection);
    sel.apply(NavTarget::AllSnippets);
    assert!(sel.snip_all && sel.tab == Tab::Snippets);
    sel.apply(NavTarget::Folder(8));
    assert_eq!((sel.snip_all, sel.sel_folder), (false, Some(8)));
    assert!(sel.apply(NavTarget::NewFolder).new_folder);
    for s in Section::ALL {
        sel.apply(NavTarget::Section(s));
        assert_eq!((sel.tab, sel.section), (Tab::Settings, s));
    }
    // ⌥⌘1–4, ⌥⌘← → (wrapping), ⌘, — as before the sidebar.
    for (i, tab) in Tab::ALL.iter().enumerate() {
        assert_eq!(
            tab_after_keys(Tab::Secrets, Some(i), false, false, false),
            Some(*tab)
        );
    }
    assert_eq!(
        tab_after_keys(Tab::History, None, true, false, false),
        Some(Tab::Settings)
    );
    assert_eq!(
        tab_after_keys(Tab::Settings, None, false, true, false),
        Some(Tab::History)
    );
    assert_eq!(
        tab_after_keys(Tab::Snippets, None, false, false, true),
        Some(Tab::Settings)
    );
    assert_eq!(
        tab_after_keys(Tab::Snippets, None, false, false, false),
        None
    );
}

fn draw_sidebar(ui: &mut Ui, entries: &[NavEntry], mode: SidebarMode, saving: bool) -> SidebarOut {
    let mut out = SidebarOut::default();
    egui::Panel::left("sidebar")
        .resizable(false)
        .exact_size(mode.width())
        .frame(egui::Frame::new().inner_margin(mode.margin()))
        .show(ui, |ui| {
            out = sidebar_contents(ui, entries, mode, saving, true, true, false);
        });
    out
}

/// While ⌘ (Ctrl) is held, each closed item's shortcut badge sits left of its count, never
/// over it (P7 review), and no two badges overlap.
#[test]
fn sidebar_badges_sit_beside_the_counts() {
    crate::i18n::set_language(Language::English);
    let ctx = context();
    let entries = nav_entries(&model(Tab::Snippets));
    let mut out = SidebarOut::default();
    let mut t = 1.0;
    while t < 1.5 {
        let mut inp = input(vec![egui::Event::ModifiersChanged(
            egui::Modifiers::COMMAND,
        )]);
        inp.time = Some(t);
        frame(&ctx, inp, |ui| {
            th::track_hold(ui.ctx());
            out = draw_sidebar(ui, &entries, SidebarMode::Full, true);
        });
        t += 0.05;
    }
    let badges = th::placed_badges(&ctx);
    let mut checked = 0;
    for e in entries.iter().filter(|e| e.hint.is_some()) {
        let Some((_, item)) = out.items.iter().find(|(target, _)| *target == e.target) else {
            continue;
        };
        let badge = badges
            .iter()
            .find(|b| item.contains_rect(**b))
            .unwrap_or_else(|| panic!("{}: no badge in {item:?} ({badges:?})", e.label));
        if let Some(n) = e.count.filter(|n| *n > 0 && !e.open) {
            let caption = th::font_at(&ctx, Step::Caption, Weight::Regular);
            let count_w = ctx.fonts_mut(|f| {
                f.layout_no_wrap(n.to_string(), caption, egui::Color32::WHITE)
                    .size()
                    .x
            });
            let count = Rect::from_min_max(
                egui::pos2(item.right() - 8.0 - count_w, item.top()),
                egui::pos2(item.right() - 8.0, item.bottom()),
            );
            assert!(
                !badge.intersects(count),
                "{}: badge {badge:?} covers its count {count:?}",
                e.label
            );
            assert!(
                badge.right() <= count.left() - 4.0,
                "{}: the badge sits clear of the count",
                e.label
            );
            checked += 1;
        }
    }
    assert!(
        checked >= 2,
        "History and Secrets show a count and a badge: {checked}"
    );
    for (i, a) in badges.iter().enumerate() {
        assert!(
            badges.iter().skip(i + 1).all(|b| !a.intersects(*b)),
            "{a:?} overlaps another badge"
        );
    }
}

/// Screen readers get each sidebar item as a tab or list item with its state and its count
/// in the name; the open group is expanded; the Saving row is one switch (#41's names kept).
#[test]
fn sidebar_and_rail_items_are_named() {
    crate::i18n::set_language(Language::English);
    let ctx = context();
    let entries = nav_entries(&model(Tab::History));
    let draw = |ui: &mut Ui| {
        draw_sidebar(ui, &entries, SidebarMode::Full, true);
    };
    frame(&ctx, input(vec![]), draw);
    let (nodes, _) = frame(&ctx, input(vec![]), draw);
    let history = named(&nodes, "History, 18 items");
    assert_eq!(
        (history.role, history.selected, history.expanded),
        (Role::Tab, Some(true), Some(true))
    );
    let all = named(&nodes, "All, 18 items");
    assert_eq!((all.role, all.selected), (Role::ListItem, Some(true)));
    assert_eq!(named(&nodes, "Pinned, 2 items").selected, Some(false));
    assert_eq!(named(&nodes, "Snippets, 6 snippets").selected, Some(false));
    assert_eq!(named(&nodes, "Secrets, 3 secrets").role, Role::Tab);
    assert_eq!(
        named(&nodes, "Settings, A new version of ClipCraft is available").role,
        Role::Tab
    );
    let saving = named(&nodes, "Save new copies");
    assert_eq!(
        (saving.role, saving.toggled),
        (Role::Switch, Some(Toggled::True))
    );

    let sn = nav_entries(&model(Tab::Snippets));
    let draw = |ui: &mut Ui| {
        draw_sidebar(ui, &sn, SidebarMode::Full, false);
    };
    frame(&ctx, input(vec![]), draw);
    let (nodes, _) = frame(&ctx, input(vec![]), draw);
    let replies = named(
        &nodes,
        &format!(
            "Replies, 4 snippets, shortcut {}",
            crate::platform::pretty_hotkey("CmdOrCtrl+Alt+R")
        ),
    );
    assert_eq!(
        (replies.role, replies.selected),
        (Role::ListItem, Some(true))
    );
    assert_eq!(named(&nodes, "New folder").role, Role::ListItem);
    assert_eq!(
        named(&nodes, "Save new copies").toggled,
        Some(Toggled::False)
    );

    // The rail: the four tabs, by the same names, and the Saving dot.
    let ctx = context();
    let draw = |ui: &mut Ui| {
        draw_sidebar(ui, &entries, SidebarMode::Rail, true);
    };
    frame(&ctx, input(vec![]), draw);
    let (nodes, _) = frame(&ctx, input(vec![]), draw);
    let history = named(&nodes, "History, 18 items");
    assert_eq!((history.role, history.selected), (Role::Tab, Some(true)));
    assert_eq!(named(&nodes, "Snippets, 6 snippets").selected, Some(false));
    assert!(
        nodes
            .iter()
            .all(|n| n.label.as_deref() != Some("All, 18 items")),
        "no children in the rail"
    );
    assert_eq!(named(&nodes, "Save new copies").role, Role::Switch);
}

/// Tab reaches every sidebar item in reading order, then the Saving row; ↑ ↓ move the focus
/// between items (and never reach the list); Enter and Space choose the focused one.
#[test]
fn sidebar_keyboard_moves_and_activates() {
    crate::i18n::set_language(Language::English);
    let ctx = context();
    let entries = nav_entries(&model(Tab::Settings));
    let last = std::cell::RefCell::new(SidebarOut::default());
    let draw = |ui: &mut Ui| {
        *last.borrow_mut() = draw_sidebar(ui, &entries, SidebarMode::Full, true);
    };
    let run = |events: Vec<egui::Event>| {
        frame(&ctx, sized(900.0, 1200.0, events), draw);
        frame(&ctx, sized(900.0, 1200.0, vec![]), draw);
        ctx.memory(eframe::egui::Memory::focused)
    };
    let ids = |ctx: &egui::Context| -> Vec<egui::Id> {
        ctx.data(|d| d.get_temp(sidebar_ids_key())).unwrap()
    };
    run(vec![]);
    let all = ids(&ctx);
    assert_eq!(
        all.len(),
        entries.len() + 1,
        "every item and the Saving row"
    );
    for want in &all {
        assert_eq!(
            run(vec![key(egui::Key::Tab, egui::Modifiers::NONE)]),
            Some(*want)
        );
    }
    // Back on the first item, ↓ ↓ ↑ walk the items.
    ctx.memory_mut(|m| m.request_focus(all[0]));
    run(vec![]);
    assert_eq!(
        run(vec![key(egui::Key::ArrowDown, egui::Modifiers::NONE)]),
        Some(all[1])
    );
    assert_eq!(
        run(vec![key(egui::Key::ArrowDown, egui::Modifiers::NONE)]),
        Some(all[2])
    );
    assert_eq!(
        run(vec![key(egui::Key::ArrowUp, egui::Modifiers::NONE)]),
        Some(all[1])
    );
    assert_eq!(
        run(vec![key(egui::Key::ArrowUp, egui::Modifiers::NONE)]),
        Some(all[0])
    );
    assert_eq!(
        run(vec![key(egui::Key::ArrowUp, egui::Modifiers::NONE)]),
        Some(all[0]),
        "stays at the top"
    );
    // Enter on "Appearance".
    let appearance = entries
        .iter()
        .position(|e| e.target == NavTarget::Section(Section::Appearance))
        .unwrap();
    ctx.memory_mut(|m| m.request_focus(all[appearance]));
    run(vec![]);
    frame(
        &ctx,
        sized(
            900.0,
            1200.0,
            vec![key(egui::Key::Enter, egui::Modifiers::NONE)],
        ),
        draw,
    );
    assert_eq!(
        last.borrow().activated,
        Some(NavTarget::Section(Section::Appearance))
    );
    frame(
        &ctx,
        sized(
            900.0,
            1200.0,
            vec![key(egui::Key::Space, egui::Modifiers::NONE)],
        ),
        draw,
    );
    assert_eq!(
        last.borrow().activated,
        Some(NavTarget::Section(Section::Appearance))
    );
    // Space on the Saving row toggles saving.
    ctx.memory_mut(|m| m.request_focus(*all.last().unwrap()));
    run(vec![]);
    frame(
        &ctx,
        sized(
            900.0,
            1200.0,
            vec![key(egui::Key::Space, egui::Modifiers::NONE)],
        ),
        draw,
    );
    assert!(last.borrow().toggle_saving);
}

/// A short window with Settings open: the sidebar scrolls, and Tab onto an item below the
/// fold scrolls it into view (the successor of the chip row's reveal test).
#[test]
fn sidebar_scroll_reveals_the_focused_item() {
    crate::i18n::set_language(Language::English);
    let ctx = context();
    let entries = nav_entries(&model(Tab::Settings));
    let last = std::cell::RefCell::new(SidebarOut::default());
    let draw = |ui: &mut Ui| {
        *last.borrow_mut() = draw_sidebar(ui, &entries, SidebarMode::Full, true);
    };
    let (w, h) = (760.0, 300.0);
    frame(&ctx, sized(w, h, vec![]), draw);
    let clip = last.borrow().list_clip;
    let below: Vec<usize> = last
        .borrow()
        .items
        .iter()
        .enumerate()
        .filter(|(_, (_, r))| r.bottom() > clip.bottom())
        .map(|(i, _)| i)
        .collect();
    assert!(
        !below.is_empty(),
        "Settings is taller than a 300-point window"
    );
    for i in 0..entries.len() {
        frame(
            &ctx,
            sized(w, h, vec![key(egui::Key::Tab, egui::Modifiers::NONE)]),
            draw,
        );
        for _ in 0..3 {
            frame(&ctx, sized(w, h, vec![]), draw);
        }
        let (_, r) = last.borrow().items[i];
        assert!(
            r.top() >= clip.top() - 0.5 && r.bottom() <= clip.bottom() + 0.5,
            "item {i} at {r:?} is not inside {clip:?}"
        );
        assert!(
            !r.intersects(last.borrow().saving),
            "item {i} under the Saving row"
        );
    }
}

/// Every label of the sidebar fits its 224 points beside its icon and count, in English and
/// Portuguese ("Privacidade e secrets", "Todos os snippets" …), and the rail's tooltips name
/// every tab (spec §7.4).
#[test]
fn sidebar_labels_fit_in_both_languages() {
    for lang in Language::CONCRETE.iter().copied() {
        crate::i18n::set_language(lang);
        let ctx = context();
        let mut entries = Vec::new();
        for tab in Tab::ALL {
            let mut m = model(tab);
            m.folders[0].name = crate::i18n::t("New folder").to_string();
            // "No folder" and a sub-folder (named as a new folder is), one step further in
            // (#229).
            m.folders.insert(
                0,
                FolderInfo {
                    id: 90,
                    name: crate::i18n::t("No folder").to_string(),
                    loose: true,
                    enabled: true,
                    count: 1,
                    ..Default::default()
                },
            );
            m.folders.push(FolderInfo {
                id: 91,
                name: crate::i18n::t("New folder").to_string(),
                depth: 1,
                count: 1,
                enabled: true,
                ..Default::default()
            });
            entries.extend(nav_entries(&m));
        }
        let mut checked = 0;
        frame(&ctx, input(vec![]), |ui| {
            for e in &entries {
                let font = th::font_at(
                    ui.ctx(),
                    Step::Body,
                    if e.current || e.open {
                        Weight::Medium
                    } else {
                        Weight::Regular
                    },
                );
                let w = ui
                    .painter()
                    .layout_no_wrap(e.label.clone(), font, egui::Color32::WHITE)
                    .size()
                    .x;
                let count_w = match e.count.filter(|n| *n > 0 && !e.open) {
                    Some(n) => {
                        ui.painter()
                            .layout_no_wrap(
                                n.to_string(),
                                th::font_at(ui.ctx(), Step::Caption, Weight::Regular),
                                egui::Color32::WHITE,
                            )
                            .size()
                            .x
                            + 8.0
                    }
                    None => 0.0,
                };
                // Panel padding 12 + list inset 2 each side; item padding 12 / 8; indent 16;
                // icon 16 + gap 8; the update dot 12.
                let room = tok::SIDEBAR_W
                    - 2.0 * (12.0 + 2.0)
                    - 12.0
                    - 8.0
                    - if e.child { 16.0 } else { 0.0 }
                    - 16.0 * f32::from(e.depth)
                    - 24.0
                    - count_w
                    - if e.dot { 12.0 } else { 0.0 };
                assert!(
                    w <= room,
                    "{lang:?}: {:?} is {w} wide, room {room}",
                    e.label
                );
                checked += 1;
            }
            // The Saving row: its label beside the switch.
            for (label, icon) in [(t("Saving copies"), 0.0), (t("Paused"), 24.0)] {
                let w = ui
                    .painter()
                    .layout_no_wrap(
                        label.to_string(),
                        th::font_at(ui.ctx(), Step::Body, Weight::Medium),
                        egui::Color32::WHITE,
                    )
                    .size()
                    .x;
                assert!(
                    w <= tok::SIDEBAR_W - 24.0 - 12.0 - icon - 8.0 - tok::SWITCH.0 - 8.0,
                    "{lang:?}: {label}"
                );
            }
        });
        assert!(checked >= 4 + 6 + 4 + 10);
    }
    crate::i18n::set_language(Language::English);
}

/// The shell at 760 × 480 and 900 × 600, in English and Portuguese, with History's filters and
/// with Settings open: the sidebar, the status bar and the content never overlap; no sidebar
/// item overlaps another or shows under the Saving row; the status bar's left text ends
/// before its right side starts.
#[test]
fn shell_parts_never_overlap() {
    for lang in Language::CONCRETE.iter().copied() {
        crate::i18n::set_language(lang);
        for (w, h) in [(760.0, 480.0), (900.0, 600.0)] {
            for tab in [Tab::History, Tab::Snippets, Tab::Settings] {
                let ctx = context();
                let mode = sidebar_mode_for_width(w);
                let entries = nav_entries(&model(tab));
                let mut status = None;
                let mut side = SidebarOut::default();
                let mut central = Rect::NOTHING;
                let mut bars = (Rect::NOTHING, Rect::NOTHING);
                let last = crate::store::LastCopy {
                    app: Some("Visual Studio Code".into()),
                    saved: true,
                    reason: "",
                    at: 100,
                };
                let model_s = StatusModel {
                    left: status_left(tab, &last, 101, true),
                    hotkey: "CmdOrCtrl+Shift+V".into(),
                };
                for _ in 0..3 {
                    frame(&ctx, sized(w, h, vec![]), |ui| {
                        egui::Panel::bottom("status")
                            .exact_size(tok::STATUS_H)
                            .frame(egui::Frame::new().inner_margin(Margin {
                                left: 12,
                                right: 4,
                                top: 0,
                                bottom: 0,
                            }))
                            .show(ui, |ui| {
                                bars.0 = ui.max_rect();
                                status = Some(status_contents(ui, &model_s));
                            });
                        egui::Panel::left("sidebar")
                            .resizable(false)
                            .exact_size(mode.width())
                            .frame(egui::Frame::new().inner_margin(mode.margin()))
                            .show(ui, |ui| {
                                bars.1 = ui.max_rect();
                                side =
                                    sidebar_contents(ui, &entries, mode, true, true, true, false);
                            });
                        egui::CentralPanel::default()
                            .frame(egui::Frame::NONE)
                            .show(ui, |ui| central = ui.max_rect());
                    });
                }
                let tag = format!("{lang:?} {w}x{h} {tab:?}");
                let status = status.unwrap();
                assert!(
                    !bars.0.intersects(bars.1.shrink(0.5)),
                    "{tag}: status bar and sidebar"
                );
                assert!(
                    !bars.1.intersects(central.shrink(0.5)),
                    "{tag}: sidebar and content"
                );
                assert!(
                    (central.left() - mode.width()).abs() < 0.5,
                    "{tag}: the sidebar grew to {}",
                    central.left()
                );
                assert!(
                    central.width() >= tok::LIST_MIN_W + tok::DETAIL_W_NARROW,
                    "{tag}: content is {}",
                    central.width()
                );
                assert!(
                    status.left.right() <= status.right.left() - 4.0,
                    "{tag}: status texts {:?} {:?}",
                    status.left,
                    status.right
                );
                assert!(
                    status.right.left() >= bars.0.left()
                        && status.right.right() <= bars.0.right() + 0.5,
                    "{tag}: status right side out of the bar"
                );
                for (i, (_, a)) in side.items.iter().enumerate() {
                    assert!(
                        a.left() >= bars.1.left() - 0.5 && a.right() <= bars.1.right() + 0.5,
                        "{tag}: item {i} wider than the sidebar"
                    );
                    let visible = a.intersect(side.list_clip);
                    if visible.is_positive() {
                        assert!(
                            !visible.intersects(side.saving),
                            "{tag}: item {i} under the Saving row"
                        );
                    }
                    for (_, b) in &side.items[i + 1..] {
                        assert!(
                            !a.shrink(0.5).intersects(b.shrink(0.5)),
                            "{tag}: items {a:?} and {b:?} overlap"
                        );
                    }
                }
                assert!(
                    side.saving.bottom() <= bars.1.bottom() + 0.5
                        && side.saving.top() >= side.list_clip.bottom(),
                    "{tag}: Saving row"
                );
            }
        }
    }
    crate::i18n::set_language(Language::English);
}

/// The strip is an overlay: showing it never changes the size of the content under it.
#[test]
fn strip_overlay_never_changes_the_lists_rect() {
    let ctx = context();
    let lines = crate::keys::strip_lines(Tab::History, false, true, false);
    let rect_with = |show: bool| {
        let mut central = Rect::NOTHING;
        for _ in 0..2 {
            frame(&ctx, sized(900.0, 600.0, vec![]), |ui| {
                egui::Panel::bottom("status")
                    .exact_size(tok::STATUS_H)
                    .show(ui, |_| {});
                egui::Panel::left("sidebar")
                    .exact_size(tok::SIDEBAR_W)
                    .show(ui, |_| {});
                let content = ui.available_rect_before_wrap();
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| central = ui.max_rect());
                if show {
                    strip_overlay(ui.ctx(), content, &lines);
                }
            });
        }
        central
    };
    assert_eq!(rect_with(false), rect_with(true));
    let shown = ctx
        .memory(|m| m.area_rect(egui::Id::unique("shortcut-strip")))
        .expect("the strip was drawn");
    assert!(
        shown.left() >= tok::SIDEBAR_W - 0.5 && shown.bottom() <= 600.0 - tok::STATUS_H + 0.5,
        "{shown:?}"
    );
}

/// With the strip pinned open, revealing a row keeps it above the strip, and the end of each
/// list can still be brought above it (the review of #114): History's virtual list, and a
/// plain scroll area padded the way the Snippets, Secrets and Settings ones are. The list's
/// own rect does not change.
#[test]
fn rows_stay_reachable_above_the_strip() {
    for (w, h) in [(900.0, 600.0), (760.0, 480.0)] {
        let ctx = context();
        let lines = crate::keys::strip_lines(Tab::History, false, true, false);
        let heights = vec![40.0; 24];
        for target in [8usize, 15, 23] {
            for virtual_rows in [true, false] {
                let mut strip = Rect::NOTHING;
                let mut row = Rect::NOTHING;
                let mut list = Rect::NOTHING;
                for i in 0..12 {
                    frame(&ctx, sized(w, h, vec![]), |ui| {
                        egui::Panel::bottom("status")
                            .exact_size(tok::STATUS_H)
                            .show(ui, |_| {});
                        egui::Panel::left("sidebar")
                            .exact_size(sidebar_mode_for_width(w).width())
                            .show(ui, |_| {});
                        let content = ui.available_rect_before_wrap();
                        egui::CentralPanel::default().show(ui, |ui| {
                            // Reveal from the second frame on, once the strip's height is known.
                            let reveal = (i >= 1).then_some(target);
                            if virtual_rows {
                                crate::history_ui::virtual_list(
                                    ui,
                                    "strip-list",
                                    &heights,
                                    reveal,
                                    |ui, n| {
                                        let r = ui
                                            .allocate_exact_size(
                                                vec2(ui.available_width(), heights[n]),
                                                Sense::hover(),
                                            )
                                            .0;
                                        if n == target {
                                            row = r;
                                        }
                                    },
                                );
                                list = ui.min_rect();
                            } else {
                                let out = egui::ScrollArea::vertical()
                                    .id_salt("strip-plain")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        for (n, rh) in heights.iter().enumerate() {
                                            let r = ui
                                                .allocate_exact_size(
                                                    vec2(ui.available_width(), rh - 2.0),
                                                    Sense::hover(),
                                                )
                                                .0;
                                            if n == target {
                                                row = r;
                                                if reveal.is_some() {
                                                    reveal_above_strip(ui, r);
                                                }
                                            }
                                        }
                                        pad_for_strip(ui);
                                    });
                                list = out.inner_rect;
                            }
                        });
                        strip = strip_overlay(ui.ctx(), content, &lines);
                        set_strip_reserve(ui.ctx(), strip.height());
                    });
                }
                let tag = format!("{w}x{h} row {target} virtual={virtual_rows}");
                assert!(strip.height() > 40.0, "{tag}: the strip is shown");
                assert!(
                    row.bottom() <= strip.top() + 0.5,
                    "{tag}: row {row:?} under the strip at {}",
                    strip.top()
                );
                assert!(row.top() >= 0.0, "{tag}: row above the view");
                assert!(
                    list.bottom() > strip.top(),
                    "{tag}: the list keeps its size under the strip ({list:?})"
                );
            }
        }
    }
}

/// The phase-9 review: with ⌘ held long enough for the strip to show, a ⌘-click on a row
/// under the strip reaches the row (it copies that row only), not the strip. The pop-up's
/// "All shortcuts…" on the strip still takes a ⌘-click, and without ⌘ (the strip pinned open)
/// the strip keeps the pointer as before.
#[test]
fn command_click_under_the_strip_reaches_the_row() {
    use egui::{Event, Modifiers, PointerButton};
    let lines = crate::keys::strip_lines(Tab::History, false, true, false);
    /// Picks where to click from the strip, its button (if shown) and the rows.
    type PickPoint = dyn Fn(Rect, Option<Rect>, &[Rect]) -> egui::Pos2;
    // Click at the point `at` picks (from the strip, its button and the rows), holding `mods`.
    // Gives the rows that were clicked, the row under the point, and whether the strip's
    // button was pressed.
    let click = |mods: Modifiers, with_link: bool, at: &PickPoint| {
        let ctx = context();
        let mut rows: Vec<Rect> = Vec::new();
        let mut clicked: Vec<usize> = Vec::new();
        let mut strip = Rect::NOTHING;
        let mut link = false;
        let mut time = 0.0;
        let mut run = |events: Vec<Event>,
                       rows: &mut Vec<Rect>,
                       clicked: &mut Vec<usize>,
                       strip: &mut Rect,
                       link: &mut bool| {
            // The held keys come first, as the window system reports them. A tenth of a
            // second per frame, so a press and its release make a click.
            time += 0.1;
            let all = std::iter::once(Event::ModifiersChanged(mods))
                .chain(events)
                .collect();
            let input = egui::RawInput {
                time: Some(time),
                ..sized(900.0, 600.0, all)
            };
            frame(&ctx, input, |ui| {
                egui::Panel::bottom("status")
                    .exact_size(tok::STATUS_H)
                    .show(ui, |_| {});
                let content = ui.available_rect_before_wrap();
                egui::CentralPanel::default().show(ui, |ui| {
                    rows.clear();
                    for n in 0..14 {
                        let r = ui
                            .allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
                        if r.1.clicked() {
                            clicked.push(n);
                        }
                        rows.push(r.0);
                    }
                });
                let extras = StripExtras {
                    link: with_link.then_some("All shortcuts…"),
                    ..Default::default()
                };
                let out = strip_overlay_with(ui.ctx(), content, &lines, &extras);
                *strip = out.rect;
                *link |= out.link;
            });
        };
        for _ in 0..2 {
            run(vec![], &mut rows, &mut clicked, &mut strip, &mut link);
        }
        let link_rect = ctx
            .data(|d| d.get_temp::<Option<Rect>>(strip_link_key()))
            .flatten();
        let pos = at(strip, link_rect, &rows);
        run(
            vec![Event::PointerMoved(pos)],
            &mut rows,
            &mut clicked,
            &mut strip,
            &mut link,
        );
        run(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: mods,
            }],
            &mut rows,
            &mut clicked,
            &mut strip,
            &mut link,
        );
        run(
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: mods,
            }],
            &mut rows,
            &mut clicked,
            &mut strip,
            &mut link,
        );
        let under = rows.iter().position(|r| r.contains(pos));
        (clicked, under, link)
    };
    // Low in the strip's list, at its left: a row of the list lies under that point.
    let on_row = |strip: Rect, _: Option<Rect>, rows: &[Rect]| {
        let p = pos2(strip.left() + 60.0, strip.bottom() - 12.0);
        assert!(
            strip.contains(p) && rows.iter().any(|r| r.contains(p)),
            "a row is under the strip at {p:?}"
        );
        p
    };
    let on_link =
        |_: Rect, link: Option<Rect>, _: &[Rect]| link.expect("the strip has its button").center();

    for with_link in [false, true] {
        let (clicked, under, _) = click(Modifiers::COMMAND, with_link, &on_row);
        assert_eq!(
            clicked,
            vec![under.unwrap()],
            "link={with_link}: the ⌘-click reached the row under the strip"
        );
    }
    let (clicked, _, link) = click(Modifiers::COMMAND, true, &on_link);
    assert!(link, "the strip's own button still takes a ⌘-click");
    assert!(clicked.is_empty(), "and the row under the button does not");
    let (clicked, _, _) = click(Modifiers::NONE, false, &on_row);
    assert!(
        clicked.is_empty(),
        "without ⌘ (the strip pinned open) the strip keeps the pointer"
    );
}

/// The status bar: the last-copy line for a few seconds after a copy, then the key hint on a
/// list screen and nothing on Settings.
#[test]
fn status_line_shows_the_last_copy_then_the_hint() {
    crate::i18n::set_language(Language::English);
    let last = crate::store::LastCopy {
        app: Some("Notes".into()),
        saved: true,
        reason: "",
        at: 1000,
    };
    assert_eq!(
        status_left(Tab::History, &last, 1002, true),
        Some(("Last copy: from Notes — saved".to_string(), true))
    );
    let hint = status_left(Tab::History, &last, 1000 + LAST_COPY_SECS, true).unwrap();
    assert!(!hint.1 && hint.0.starts_with("↑ ↓"));
    assert_eq!(
        status_left(Tab::Settings, &last, 1000 + LAST_COPY_SECS, true),
        None
    );
    assert_eq!(
        status_left(Tab::Settings, &last, 1001, true).map(|x| x.1),
        Some(true)
    );
    assert!(
        status_left(Tab::Snippets, &crate::store::LastCopy::default(), 5, false)
            .is_some_and(|(s, last)| !last && s.contains("copy"))
    );
}
