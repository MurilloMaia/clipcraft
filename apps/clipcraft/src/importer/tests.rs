use super::*;

/// A folder the person kept away from AI tools, merged by name into a folder of theirs that
/// is shared (restoring a backup, their own import), makes that folder kept away too: its
/// snippets never become shared by the merge, and the result says so. An AI tool's import
/// never takes the mark (adversarial review of 0.14.0).
#[test]
fn a_kept_folder_merged_into_a_shared_one_keeps_it_away_from_ai_tools() {
    use clipcraft_snippets::folder_tree::kept_from_ai;
    crate::i18n::set_language(crate::i18n::Language::English);
    let file_text = r#"[{"id": 9, "name": "home", "enabled": true, "share_with_ai": false,
            "snippets": [{"id": 1, "title": "Gate", "content": "gate code 4521"}]},
            {"id": 10, "name": "Work", "enabled": true,
            "snippets": [{"id": 2, "title": "Hi", "content": "hello"}]}]"#;
    let mine = || {
        let mut s = Store::empty(None);
        for (id, name) in [(70, "Home"), (71, "Work")] {
            s.folders.push(Folder {
                id,
                name: name.into(),
                enabled: true,
                ..Folder::default()
            });
        }
        s
    };
    let mut s = mine();
    let r = merge_folders(&mut s, parse_snippets(file_text).unwrap(), None);
    assert_eq!((r.new_folders, r.snippets, r.kept_now), (0, 2, 1));
    assert!(kept_from_ai(&s.folders, 70), "Home is kept away now");
    assert!(!kept_from_ai(&s.folders, 71), "Work stays shared");
    assert!(
        imported_message(&r, None).ends_with(
            "1 folder you already had is now kept away from AI tools, as it was in the file."
        ),
        "{}",
        imported_message(&r, None)
    );
    // Merged again: already kept, nothing more to say.
    let r = merge_folders(&mut s, parse_snippets(file_text).unwrap(), None);
    assert_eq!(r.kept_now, 0);
    // Into a folder the person chose: the same.
    let mut s = mine();
    let r = merge_folders(&mut s, parse_snippets(file_text).unwrap(), Some(71));
    assert_eq!(r.kept_now, 1);
    assert!(kept_from_ai(&s.folders, 71));
    // An AI tool's import: the mark of its file is not taken, and nothing is made kept.
    let mut s = mine();
    let r = merge_folders_for_ai(&mut s, parse_snippets(file_text).unwrap(), &|_| false);
    assert_eq!(r.kept_now, 0);
    assert!(!kept_from_ai(&s.folders, 70) && !kept_from_ai(&s.folders, 71));
}

/// Security review: a shared snippets file must not take over keys in every app. Its
/// shortcuts are never set by the import itself; ones that are plain keys or that the
/// system relies on are removed; usable ones wait for a yes; the message counts them all.
#[test]
fn imported_shortcuts_never_take_effect_on_their_own() {
    crate::i18n::set_language(crate::i18n::Language::English);
    let file = parse_snippets(
        r#"[{"id": 9, "name": "Pack", "enabled": true, "hotkey": "Enter", "snippets": [
                {"id": 1, "title": "paste", "content": "a", "hotkey": "CmdOrCtrl+V"},
                {"id": 2, "title": "space", "content": "b", "hotkey": "Space"},
                {"id": 3, "title": "fine", "content": "c", "hotkey": "CmdOrCtrl+Alt+K"},
                {"id": 4, "title": "taken", "content": "d", "hotkey": "CmdOrCtrl+Shift+V"}
            ]}]"#,
    )
    .unwrap();
    let mut s = Store::empty(None);
    assert_eq!(s.settings.hotkey_history, "CmdOrCtrl+Shift+V");
    let mut r = merge_folders(&mut s, file, None);
    assert_eq!((r.new_folders, r.snippets), (1, 4));
    assert_eq!(r.refused_shortcuts, 3, "Enter, CmdOrCtrl+V, Space");
    assert_eq!(r.cleared_shortcuts, 1, "already the history shortcut");
    assert_eq!(r.offered.len(), 1);
    assert_eq!(r.offered[0].hotkey, "CmdOrCtrl+Alt+K");
    assert_eq!(r.offered[0].label, "fine");
    assert_eq!(r.file_shortcuts(), 5);
    let f = &s.folders[0];
    assert!(
        f.hotkey.is_empty() && f.snippets.iter().all(|sn| sn.hotkey.is_empty()),
        "nothing is set before a yes"
    );
    assert_eq!(
        imported_message(&r, None),
        "Added 1 folder with 4 snippets. The file came with 5 shortcuts. 1 was left off: set \
             it on the Snippets screen if you want it. 3 weren't allowed (plain keys or ones the \
             system uses, like copy or paste) and were removed. 1 shortcut was already in use and \
             was left empty."
    );

    // A yes sets the usable one, once.
    r.turned_on = turn_on_shortcuts(&mut s, &r.offered);
    assert_eq!(r.turned_on, 1);
    let fine = &s.folders[0].snippets[2];
    assert_eq!(
        (fine.title.as_str(), fine.hotkey.as_str()),
        ("fine", "CmdOrCtrl+Alt+K")
    );
    assert_eq!(turn_on_shortcuts(&mut s, &r.offered), 0, "already set");
    assert!(
        imported_message(&r, None)
            .contains("The file came with 5 shortcuts. 1 was turned on. 3 weren't allowed")
    );
}

/// Restoring one's own backup on a fresh install: every shortcut comes back with one yes.
#[test]
fn a_backups_shortcuts_come_back_with_one_yes() {
    let mut a = Store::empty(None);
    a.folders.push(Folder {
        id: 7,
        name: "Replies".into(),
        enabled: true,
        hotkey: "CmdOrCtrl+Alt+R".into(),
        snippets: vec![Snippet {
            id: 8,
            title: "Thanks".into(),
            content: "Thank you!".into(),
            hotkey: "CmdOrCtrl+Alt+T".into(),
            ..Default::default()
        }],
        ..Default::default()
    });
    let mut fresh = Store::empty(None);
    let r = merge_folders(&mut fresh, parse_snippets(&backup_json(&a)).unwrap(), None);
    assert_eq!((r.refused_shortcuts, r.cleared_shortcuts), (0, 0));
    assert_eq!(turn_on_shortcuts(&mut fresh, &r.offered), 2);
    let f = &fresh.folders[0];
    assert_eq!(f.hotkey, "CmdOrCtrl+Alt+R");
    assert_eq!(f.snippets[0].hotkey, "CmdOrCtrl+Alt+T");
}

/// #316: an imported snippet an AI tool made keeps its mark, but not the id of the tool that
/// made it: a file from another computer must not make a snippet "its own" for a tool that is
/// paired here (which could skip the question before a change).
#[test]
fn an_imported_ai_snippet_keeps_its_mark_and_loses_the_tools_id() {
    let ai = Snippet {
        id: 1,
        title: "From a tool".into(),
        content: "text".into(),
        origin: Some(clipcraft_model::Origin::ai(
            "Claude Desktop",
            "c1",
            1_765_000_000,
        )),
        ..Default::default()
    };
    let own = Snippet {
        id: 2,
        title: "Mine".into(),
        content: "other text".into(),
        ..Default::default()
    };
    let file = SnippetsFile {
        folders: vec![Folder {
            id: 0,
            name: "Shared".into(),
            enabled: true,
            snippets: vec![ai, own],
            ..Default::default()
        }],
        pictures: Default::default(),
    };
    let mut s = Store::empty(None);
    assert_eq!(merge_folders(&mut s, file, None).snippets, 2);
    let sn = &s.folders[0].snippets;
    let o = sn[0].origin.as_ref().unwrap();
    assert!(o.is_ai());
    assert_eq!(
        (o.client.as_str(), o.client_id.as_str()),
        ("Claude Desktop", "")
    );
    assert!(sn[1].origin.is_none());
}

/// #368: a folder a tool made, in a file the person imports, is the person's folder now.
#[test]
fn a_folder_a_tool_made_is_the_persons_after_their_own_import() {
    let mut s = Store::empty(None);
    let file = SnippetsFile {
        folders: vec![Folder {
            id: 0,
            name: "From a tool".into(),
            enabled: true,
            origin: Some(clipcraft_model::Origin::ai("Claude Desktop", "c1", 5)),
            snippets: vec![Snippet {
                id: 1,
                title: "t".into(),
                content: "c".into(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        pictures: Default::default(),
    };
    merge_folders(&mut s, file, None);
    assert!(s.folders.iter().any(|f| f.name == "From a tool"));
    assert!(!s.folders.iter().any(clipcraft_model::Folder::made_by_ai));
}

/// #128: an imported picture whose file can't be written is kept, not dropped: it stays
/// in memory and the next save that can writes it.
#[cfg(unix)]
#[test]
fn an_imported_picture_that_cant_be_written_is_written_later() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("import-images-read-only-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let images = dir.join("images");
    std::fs::create_dir_all(&images).unwrap();
    let rgba = vec![120u8; 2 * 2 * 4];
    let mut png = Vec::new();
    image::RgbaImage::from_raw(2, 2, rgba.clone())
        .unwrap()
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let file = SnippetsFile {
        folders: vec![Folder {
            id: 0,
            name: "Pictures".into(),
            enabled: true,
            snippets: vec![Snippet {
                id: 1,
                title: "Logo".into(),
                image: Some((2, 2)),
                ..Default::default()
            }],
            ..Default::default()
        }],
        pictures: std::collections::HashMap::from([(1, png)]),
    };
    if !crate::store::tests::make_read_only(&images) {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let mut s = Store::empty(Some(dir.clone()));
    let r = merge_folders(&mut s, file, None);
    assert_eq!(r.snippets, 1);
    let sn = s.folders[0].snippets[0].clone();
    assert_eq!(sn.image, Some((2, 2)));
    assert!(s.image(sn.id).is_some(), "kept in memory");
    assert!(s.save().is_err(), "the picture couldn't be written yet");
    crate::store::tests::make_writable(&images);
    s.save().unwrap();
    let back = image::open(images.join(format!("{}.png", sn.id)))
        .unwrap()
        .to_rgba8();
    assert_eq!(back.into_raw(), rgba);
    let _ = std::fs::remove_dir_all(&dir);
}

/// #120: run `picture_snippets_in_one_data_dir` in a process of its own, with
/// CLIPCRAFT_DATA_DIR set to a fresh temporary folder (setting it here would race the other
/// tests).
#[test]
fn picture_snippets_survive_export_import_and_backups() {
    let dir =
        std::env::temp_dir().join(format!("clipcraft-snippet-pictures-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "importer::tests::picture_snippets_in_one_data_dir",
            "--ignored",
            "--test-threads=1",
        ])
        .env("CLIPCRAFT_DATA_DIR", &dir)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success() && text.contains("1 passed"),
        "{text}\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Run by `picture_snippets_survive_export_import_and_backups`, with CLIPCRAFT_DATA_DIR set.
#[test]
#[ignore = "run by picture_snippets_survive_export_import_and_backups with CLIPCRAFT_DATA_DIR set"]
fn picture_snippets_in_one_data_dir() {
    let dir = std::path::PathBuf::from(
        std::env::var_os("CLIPCRAFT_DATA_DIR")
            .expect("run by picture_snippets_survive_export_import_and_backups"),
    );
    assert_eq!(
        Store::default_dir().as_deref(),
        Some(dir.as_path()),
        "the store uses the temporary folder"
    );
    // A store on that folder (with secrets in memory: no system vault is touched).
    let open = |sub: &str| {
        let d = if sub.is_empty() {
            dir.clone()
        } else {
            dir.join(sub)
        };
        std::fs::create_dir_all(d.join("images")).unwrap(); // as Store::load does
        Store::empty(Some(d))
    };
    // Pictures are written (and deleted) by a save, so each look at the folder saves first.
    let files = |s: &mut Store| {
        s.save().unwrap();
        std::fs::read_dir(s.data_dir.as_ref().unwrap().join("images"))
            .unwrap()
            .count()
    };
    let pixels = |s: &mut Store, id: u64| {
        s.save().unwrap();
        image::open(s.image_path(id).unwrap()).unwrap().to_rgba8()
    };
    let picture_of = |f: &Folder| {
        f.snippets
            .iter()
            .find(|sn| sn.image.is_some())
            .unwrap()
            .clone()
    };
    let write = |name: &str, bytes: &[u8]| {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    };

    // A folder with a picture snippet (3 × 2, every pixel different, some see-through) and a
    // text snippet with a shortcut; and some history and a secret's name besides.
    let mut a = Store::empty(Store::default_dir());
    std::fs::create_dir_all(dir.join("images")).unwrap();
    let rgba: Vec<u8> = (0..3 * 2 * 4).map(|i| (i * 37 % 256) as u8).collect();
    assert!(a.add_image(3, 2, rgba.clone(), 7));
    let fid = a.new_id();
    a.folders.push(Folder {
        id: fid,
        name: "Pictures".into(),
        enabled: true,
        hotkey: "CmdOrCtrl+Alt+P".into(),
        ..Default::default()
    });
    let pic = a.add_snippet_from_clip(a.clips[0].id, Some(fid)).unwrap();
    let text = a.add_text_snippet(Some(fid), "Hello", "Hello there");
    a.snippet_mut(text).unwrap().hotkey = "CmdOrCtrl+Alt+H".into();
    a.add_text("some history".into());
    a.secrets.push(crate::secrets::SecretMeta {
        id: 99,
        name: "Wi-Fi".into(),
        created: 1,
        last_used: 0,
        uses: 0,
        fp: None,
        fp_mac: None,
    });
    let original = pixels(&mut a, pic);
    assert_eq!(original.as_raw(), &rgba);

    // Export, delete the folder (its picture file goes too), import: the picture comes back
    // under the snippet's new id, pixel for pixel.
    let export = write("pictures.json", &export_json(&a, &a.folders).unwrap());
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&export).unwrap()).unwrap();
    assert!(
        json[0]["snippets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s[PNG_KEY].is_string()),
        "the export carries the picture"
    );
    a.remove_snippet(pic);
    a.remove_snippet(text);
    a.folders.retain(|f| f.id != fid);
    let before = files(&mut a);
    let r = merge_folders(&mut a, read_snippets_file(&export).unwrap(), None);
    assert_eq!(
        (r.new_folders, r.snippets, r.skipped, r.cleared_shortcuts),
        (1, 2, 0, 0)
    );
    assert_eq!(r.refused_shortcuts, 0);
    assert!(!r.offered.is_empty(), "its shortcuts are offered");
    assert!(
        a.folders.last().unwrap().hotkey.is_empty(),
        "but not set before a yes"
    );
    assert_eq!(turn_on_shortcuts(&mut a, &r.offered), r.offered.len());
    let back = picture_of(a.folders.last().unwrap());
    assert_ne!(back.id, pic, "a fresh id");
    assert_eq!(back.image, Some((3, 2)));
    a.save().unwrap();
    assert!(
        a.image_path(back.id).unwrap().exists(),
        "images/<new id>.png is written"
    );
    assert_eq!(pixels(&mut a, back.id), original, "the same pixels");
    assert_eq!(
        a.image(back.id).unwrap().2,
        rgba,
        "and the same picture in memory"
    );
    assert_eq!(files(&mut a), before + 1);
    assert_eq!(
        a.folders.last().unwrap().hotkey,
        "CmdOrCtrl+Alt+P",
        "the shortcuts come along"
    );

    // Export → import twice more: nothing doubles, no picture file is left behind.
    let snippets = |s: &Store| s.folders.iter().map(|f| f.snippets.len()).sum::<usize>();
    let (folders_now, snippets_now, files_now) = (a.folders.len(), snippets(&a), files(&mut a));
    for _ in 0..2 {
        let again = write("again.json", &export_json(&a, &a.folders).unwrap());
        let r = merge_folders(&mut a, read_snippets_file(&again).unwrap(), None);
        assert_eq!((r.new_folders, r.snippets, r.cleared_shortcuts), (0, 0, 0));
        assert_eq!(
            (a.folders.len(), snippets(&a), files(&mut a)),
            (folders_now, snippets_now, files_now)
        );
    }

    // An export made before #120 (a plain list of folders, no picture data) still imports:
    // the picture snippet comes with its size only, as it always did.
    let mut old_folder = a.folders.last().unwrap().clone();
    old_folder.name = "Old pictures".into();
    let old = write(
        "old.json",
        &serde_json::to_vec_pretty(&[old_folder]).unwrap(),
    );
    let read = read_snippets_file(&old).unwrap();
    assert!(read.pictures.is_empty());
    let r = merge_folders(&mut a, read, None);
    assert_eq!((r.new_folders, r.snippets), (1, 2));
    assert_eq!(picture_of(a.folders.last().unwrap()).image, Some((3, 2)));
    assert_eq!(files(&mut a), files_now, "no picture to write");

    // A full backup: its snippets (and folders) come in, with their pictures, and nothing
    // else: no history, settings or secret names.
    let backup = write("backup.json", backup_json(&a).as_bytes());
    let mut c = open("restored");
    c.settings.max_history = 123;
    let r = merge_folders(&mut c, read_snippets_file(&backup).unwrap(), None);
    assert_eq!((r.new_folders, r.snippets), (a.folders.len(), snippets(&a)));
    assert!(
        c.clips.is_empty() && c.secrets.is_empty() && c.settings.max_history == 123,
        "snippets only"
    );
    let restored = picture_of(c.folders.iter().find(|f| f.name == "Pictures").unwrap());
    assert_eq!(pixels(&mut c, restored.id), original);
    assert_eq!(files(&mut c), 1, "the one picture that had its data");
    // The backup again, with the folder's name in other capitals: no duplicates.
    c.folders
        .iter_mut()
        .for_each(|f| f.name = f.name.to_uppercase());
    let r = merge_folders(&mut c, read_snippets_file(&backup).unwrap(), None);
    assert_eq!((r.new_folders, r.snippets), (0, 0));
    assert_eq!(files(&mut c), 1);
    // And into the store it came from: all already there.
    let r = merge_folders(&mut a, read_snippets_file(&backup).unwrap(), None);
    assert_eq!((r.new_folders, r.snippets), (0, 0));

    // A backup without snippets, or any other JSON object, says so.
    let empty = write("not-a-backup.json", br#"{"app":"ClipCraft","history":[]}"#);
    assert_eq!(
        read_snippets_file(&empty).unwrap_err().to_string(),
        "No folders or snippets were found in that file."
    );
}

/// An imported picture larger than `MAX_PICTURE_PIXELS` is dropped from its header alone, so
/// a small file can't make an import decode (and keep in memory) a huge picture.
#[test]
fn oversized_imported_pictures_are_dropped() {
    let png = |w: u32, h: u32| {
        let mut out = Vec::new();
        image::RgbaImage::new(1, 1)
            .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        // Give the 1 × 1 picture a larger size in its header (IHDR, after the 8-byte
        // signature and the chunk's length), with that chunk's checksum fixed to match.
        out[16..20].copy_from_slice(&w.to_be_bytes());
        out[20..24].copy_from_slice(&h.to_be_bytes());
        let crc = out[12..29].iter().fold(!0u32, |mut c, &b| {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    (c >> 1) ^ 0xEDB8_8320
                } else {
                    c >> 1
                };
            }
            c
        });
        out[29..33].copy_from_slice(&(!crc).to_be_bytes());
        out
    };
    assert!(
        decode_picture(&png(1, 1)).is_some(),
        "an ordinary picture is read"
    );
    assert!(decode_picture(b"not a png").is_none());
    let huge = png(20_000, 20_000);
    assert_eq!(
        image::ImageReader::with_format(std::io::Cursor::new(&huge), image::ImageFormat::Png)
            .into_dimensions()
            .unwrap(),
        (20_000, 20_000)
    );
    assert!(
        decode_picture(&huge).is_none(),
        "400 million pixels is too many"
    );

    let mut store = Store::empty(None);
    let mut sn = Snippet {
        id: store.new_id(),
        image: Some((20_000, 20_000)),
        ..Default::default()
    };
    save_picture(&mut store, &mut sn, Some(huge));
    assert!(
        store.images.is_empty(),
        "nothing kept for the oversized picture"
    );
    assert_eq!(
        sn.image,
        Some((20_000, 20_000)),
        "the snippet comes in as from an older file"
    );
}

fn nested_store() -> Store {
    let mut a = Store::empty(None);
    let work = a.new_id();
    crate::folder_tree::add_folder(
        &mut a.folders,
        Folder {
            id: work,
            name: "Work".into(),
            enabled: true,
            ..Default::default()
        },
        None,
    );
    let replies = a.new_id();
    crate::folder_tree::add_folder(
        &mut a.folders,
        Folder {
            id: replies,
            name: "Replies".into(),
            enabled: true,
            hotkey: "CmdOrCtrl+Alt+R".into(),
            collapsed: true,
            ..Default::default()
        },
        Some(work),
    );
    a.add_text_snippet(Some(work), "Standup", "yesterday, today");
    a.add_text_snippet(Some(replies), "Thanks", "Thank you!");
    let loose = a.ensure_loose();
    a.add_text_snippet(Some(loose), "Link", "https://example.com");
    a
}

fn path_of(s: &Store, title: &str) -> String {
    let (f, _) = s
        .folders
        .iter()
        .flat_map(|f| f.snippets.iter().map(move |sn| (f, sn)))
        .find(|(_, sn)| sn.title == title)
        .unwrap();
    crate::folder_tree::pick_label(&s.folders, f.id)
}

/// #229: an export of a tree, imported into a fresh store, puts every sub-folder back in
/// its folder and the snippets that were in no folder in "No folder"; importing it again
/// adds nothing.
#[test]
fn a_nested_export_imports_with_its_tree_and_never_duplicates() {
    let a = nested_store();
    let bytes = export_json(&a, &a.folders).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("\"parent\"") && text.contains("\"loose\""));
    let mut b = Store::empty(None);
    let r = merge_folders(&mut b, parse_snippets(&text).unwrap(), None);
    assert_eq!((r.new_folders, r.snippets, r.skipped), (2, 3, 0));
    assert_eq!(path_of(&b, "Standup"), "Work");
    assert_eq!(path_of(&b, "Thanks"), "Work › Replies");
    assert_eq!(path_of(&b, "Link"), "No folder");
    assert!(b.folders[0].loose, "No folder is first");
    // The folded state is the person's own, not the file's; the shortcut waits for a yes.
    assert!(b.folders.iter().all(|f| !f.collapsed));
    assert!(b.folders.iter().all(|f| f.hotkey.is_empty()));
    assert_eq!(r.offered.len(), 1);
    // Again: nothing new, nothing doubled.
    let before = crate::folder_tree::snippet_count(&b.folders);
    let n = b.folders.len();
    let r = merge_folders(&mut b, parse_snippets(&text).unwrap(), None);
    assert_eq!((r.new_folders, r.snippets, r.skipped), (0, 0, 3));
    assert_eq!(crate::folder_tree::snippet_count(&b.folders), before);
    assert_eq!(b.folders.len(), n);
}

/// #360: the mark that keeps a folder away from AI tools goes along in the person's own
/// export and backup and comes back with the folder; a file without it brings shared
/// folders, and the export of a store that uses no mark has no trace of it.
#[test]
fn the_mark_of_a_folder_kept_from_ai_tools_survives_export_and_backup() {
    let mut a = nested_store();
    let plain = String::from_utf8(export_json(&a, &a.folders).unwrap()).unwrap();
    assert!(!plain.contains("share_with_ai"));
    a.folders
        .iter_mut()
        .find(|f| f.name == "Work")
        .unwrap()
        .share_with_ai = false;
    let text = String::from_utf8(export_json(&a, &a.folders).unwrap()).unwrap();
    assert_eq!(text.matches("share_with_ai").count(), 1);
    for file in [text, backup_json(&a)] {
        let mut b = Store::empty(None);
        merge_folders(&mut b, parse_snippets(&file).unwrap(), None);
        let work = b.folders.iter().find(|f| f.name == "Work").unwrap();
        assert!(!work.share_with_ai);
        assert!(crate::folder_tree::kept_from_ai(&b.folders, work.id));
        // The sub-folder is kept through it.
        let sub = b.folders.iter().find(|f| f.name == "Replies").unwrap();
        assert!(crate::folder_tree::kept_from_ai(&b.folders, sub.id));
    }
    let mut c = Store::empty(None);
    merge_folders(&mut c, parse_snippets(&plain).unwrap(), None);
    assert!(c.folders.iter().all(|f| f.share_with_ai));
}

/// A backup carries the tree too, and a tree with a parent that isn't in the file still
/// imports every snippet.
#[test]
fn a_backup_carries_the_tree_and_a_broken_tree_loses_nothing() {
    let a = nested_store();
    let mut b = Store::empty(None);
    merge_folders(&mut b, parse_snippets(&backup_json(&a)).unwrap(), None);
    assert_eq!(path_of(&b, "Thanks"), "Work › Replies");
    let broken = r#"[
          {"id": 5, "name": "Orphan", "enabled": true, "parent": 99, "snippets": [
            {"id": 1, "title": "Kept", "content": "still here"}]},
          {"id": 6, "name": "Loop", "enabled": true, "parent": 6, "snippets": [
            {"id": 2, "title": "Also kept", "content": "me too"}]}
        ]"#;
    let mut c = Store::empty(None);
    let r = merge_folders(&mut c, parse_snippets(broken).unwrap(), None);
    assert_eq!((r.new_folders, r.snippets), (2, 2));
    assert_eq!(path_of(&c, "Kept"), "Orphan");
    assert_eq!(path_of(&c, "Also kept"), "Loop");
}

/// Importing from a folder's own pop-over still puts everything in that folder, a sub-folder
/// too; a flat file merges into the top-level folder of the same name.
#[test]
fn importing_into_a_folder_stays_flat_and_flat_files_match_top_level_names() {
    let a = nested_store();
    let text = String::from_utf8(export_json(&a, &a.folders).unwrap()).unwrap();
    let mut b = Store::empty(None);
    let dest = b.new_id();
    b.folders.push(Folder {
        id: dest,
        name: "Inbox".into(),
        enabled: true,
        ..Default::default()
    });
    let r = merge_folders(&mut b, parse_snippets(&text).unwrap(), Some(dest));
    assert_eq!((r.new_folders, r.snippets), (0, 3));
    assert_eq!(b.folders.len(), 1);
    assert_eq!(b.folders[0].snippets.len(), 3);
    // Clipy-style flat file: "Work" matches the top-level Work, not the sub-folder.
    let mut c = nested_store();
    let n = c.folders.len();
    let flat = "<folders><folder><title>work</title><snippets><snippet><title>New one</title><content>x</content></snippet></snippets></folder></folders>";
    let r = merge_folders(&mut c, parse_snippets(flat).unwrap(), None);
    assert_eq!((r.new_folders, r.snippets), (0, 1));
    assert_eq!(c.folders.len(), n);
    assert_eq!(path_of(&c, "New one"), "Work");
}
