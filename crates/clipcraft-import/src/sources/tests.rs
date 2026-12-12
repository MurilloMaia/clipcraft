use super::*;

fn texts(p: &Parsed) -> Vec<&str> {
    p.history.iter().map(|h| h.text.as_str()).collect()
}

/// Clipy's export, as `CPYSnippetsEditorWindowController` writes it (AEXML, indented).
const CLIPY: &str = r#"<?xml version="1.0" encoding="utf-8" standalone="no"?>
<folders>
    <folder>
        <title>Work</title>
        <snippets>
            <snippet>
                <title>Greeting</title>
                <content>Hello &amp; welcome</content>
            </snippet>
        </snippets>
    </folder>
    <folder>
        <title>Home</title>
        <snippets/>
    </folder>
</folders>"#;

#[test]
fn clipys_export_comes_through_the_generic_importer() {
    let p = Clipy.parse_text(CLIPY).unwrap();
    assert_eq!(p.folders.folders.len(), 2);
    assert_eq!(p.folders.folders[0].name, "Work");
    assert_eq!(p.folders.folders[0].snippets[0].title, "Greeting");
    assert_eq!(p.folders.folders[0].snippets[0].content, "Hello & welcome");
    assert!(p.history.is_empty());
    assert!(matches!(
        Clipy.parse_text("not xml"),
        Err(ImportError::NotFormat("Clipy"))
    ));
    assert!(matches!(
        Clipy.parse_text("<other/>"),
        Err(ImportError::NotFormat("Clipy"))
    ));
}

#[test]
fn text_lines_become_history_in_file_order() {
    let p = TextLines
        .parse_text("\u{feff}first\n\n  second  \r\nthird")
        .unwrap();
    assert_eq!(texts(&p), ["first", "second", "third"]);
    assert!(matches!(
        TextLines.parse_text(" \n\n"),
        Err(ImportError::Nothing)
    ));
    let long = "x".repeat(MAX_TEXT_BYTES + 1);
    let p = TextLines.parse_text(&format!("ok\n{long}")).unwrap();
    assert_eq!((p.history.len(), p.unusable), (1, 1));
}

#[test]
fn csv_with_a_header_gives_snippets_in_folders() {
    let text = "Folder;Title;Content\nWork;Sign-off;\"Best,\nMe\"\nWork;Hi;Hello\n;Loose;Text\n";
    let p = Csv.parse_text(text).unwrap();
    let f = &p.folders.folders;
    assert_eq!(f.len(), 2);
    assert_eq!(f[0].name, "Work");
    assert_eq!(f[0].snippets[0].content, "Best,\nMe");
    assert_eq!(f[0].snippets.len(), 2);
    assert_eq!(f[1].name, "Imported");
    // Names of columns in any case, and a name column with a body column.
    let p = Csv.parse_text("NAME,BODY\na,b\n").unwrap();
    assert_eq!(p.folders.folders[0].snippets[0].title, "a");
    assert_eq!(p.folders.folders[0].snippets[0].content, "b");
}

#[test]
fn csv_without_a_header() {
    let p = Csv.parse_text("one\ntwo\n\"three, four\"\n").unwrap();
    assert_eq!(texts(&p), ["one", "two", "three, four"]);
    let p = Csv.parse_text("addr\t12 Main St\nmail\ta@b.c\n").unwrap();
    assert_eq!(p.folders.folders[0].snippets[1].title, "mail");
    assert_eq!(p.folders.folders[0].snippets[1].content, "a@b.c");
    assert!(matches!(Csv.parse_text(""), Err(ImportError::Nothing)));
    // A quote that never closes doesn't loop or panic.
    let p = Csv.parse_text("a,\"b\nc").unwrap();
    assert_eq!(p.folders.folders[0].snippets[0].content, "b\nc");
}

#[test]
fn json_in_its_shapes() {
    let p = Json.parse_text(r#"["a", "b", 3, "  "]"#).unwrap();
    assert_eq!(texts(&p), ["a", "b"]);
    assert_eq!(p.unusable, 1, "the number");

    let p = Json
        .parse_text(r#"[{"title":"Sig","content":"Thanks","folder":"Mail"},{"text":"clip","copied":"2026-11-24 20:37","pinned":true,"title":"Mine"}]"#)
        .unwrap();
    assert_eq!(p.folders.folders[0].name, "Mail");
    assert_eq!(p.folders.folders[0].snippets[0].title, "Sig");
    assert_eq!(p.history.len(), 1);
    assert!(p.history[0].pinned && p.history[0].copied.is_some());
    assert_eq!(p.history[0].title.as_deref(), Some("Mine"));

    // ClipCraft's "Export history": [copied, text, pinned] with a title only on a pin.
    let p = Json
        .parse_text(r#"[["2026-11-24 20:37","old",false],["2026-11-24 20:38","pin",true,"Name"]]"#)
        .unwrap();
    assert_eq!(texts(&p), ["old", "pin"]);
    assert_eq!(p.history[1].title.as_deref(), Some("Name"));
    assert!(p.history[1].pinned);

    // Milliseconds, seconds and RFC 3339.
    assert_eq!(
        when(&serde_json::json!(1_700_000_000_000u64)),
        Some(1_700_000_000)
    );
    assert_eq!(when(&serde_json::json!(1_700_000_000)), Some(1_700_000_000));
    assert_eq!(
        when(&serde_json::json!("2023-11-14T22:13:20Z")),
        Some(1_700_000_000)
    );
    assert_eq!(when(&serde_json::json!("nope")), None);

    assert!(Json.parse_text("{").is_err());
    assert!(matches!(Json.parse_text("[]"), Err(ImportError::Nothing)));
    assert!(Json.parse_text("42").is_err());
}

fn unique_dir(name: &str) -> std::path::PathBuf {
    let d = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A database built by hand with Maccy 2's Core Data tables, as its SwiftData store makes them.
fn maccy_fixture(path: &Path) {
    let c = rusqlite::Connection::open(path).unwrap();
    c.execute_batch(
        "CREATE TABLE ZHISTORYITEM (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, \
                ZNUMBEROFCOPIES INTEGER, ZFIRSTCOPIEDAT TIMESTAMP, ZLASTCOPIEDAT TIMESTAMP, \
                ZAPPLICATION VARCHAR, ZPIN VARCHAR, ZTITLE VARCHAR);
             CREATE TABLE ZHISTORYITEMCONTENT (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER, \
                ZITEM INTEGER, ZTYPE VARCHAR, ZVALUE BLOB);
             INSERT INTO ZHISTORYITEM VALUES (1,1,1,3,785000000.0,786000000.0,'com.apple.Terminal','b','alpha');
             INSERT INTO ZHISTORYITEM VALUES (2,1,1,1,787000000.0,787000000.0,NULL,NULL,'beta');
             INSERT INTO ZHISTORYITEM VALUES (3,1,1,1,788000000.0,788000000.0,NULL,NULL,'(image)');
             INSERT INTO ZHISTORYITEM VALUES (4,1,1,1,NULL,NULL,NULL,NULL,'none');
             INSERT INTO ZHISTORYITEMCONTENT VALUES (1,2,1,1,'public.utf8-plain-text',CAST('alpha text' AS BLOB));
             INSERT INTO ZHISTORYITEMCONTENT VALUES (2,2,1,1,'public.html',CAST('<b>alpha</b>' AS BLOB));
             INSERT INTO ZHISTORYITEMCONTENT VALUES (3,2,1,2,'public.utf8-plain-text',CAST('beta text' AS BLOB));
             INSERT INTO ZHISTORYITEMCONTENT VALUES (4,2,1,3,'public.png',x'89504e47');
             INSERT INTO ZHISTORYITEMCONTENT VALUES (5,2,1,4,'public.utf8-plain-text',x'fffe');",
    )
    .unwrap();
}

#[test]
fn maccys_database_is_read_from_a_copy() {
    let dir = unique_dir("maccy");
    let db = dir.join("Storage.sqlite");
    maccy_fixture(&db);
    let before = std::fs::read(&db).unwrap();
    assert_eq!(found_id("Storage.sqlite", &before), Some("maccy"));
    let p = Maccy.parse_file(&db, &PlainHost).unwrap();
    // Newest first: beta (787000000), then alpha (786000000); the picture and the item
    // whose text isn't UTF-8 are counted, not imported.
    assert_eq!(texts(&p), ["beta text", "alpha text"]);
    assert_eq!(p.unusable, 2);
    let alpha = &p.history[1];
    assert!(alpha.pinned);
    assert_eq!((alpha.pin_order, alpha.title.as_deref()), (1, None));
    assert_eq!(p.history[0].pin_order, 0);
    assert_eq!(alpha.copied, Some(786_000_000 + 978_307_200));
    assert_eq!(alpha.first_copied, Some(785_000_000 + 978_307_200));
    assert_eq!(alpha.copies, 3);
    assert!(!p.history[0].pinned);
    assert_eq!(
        std::fs::read(&db).unwrap(),
        before,
        "the original is untouched"
    );
    // The copies go to a folder of this test alone, so another test's copy can't be mistaken
    // for it; once the read is over, nothing is left in that folder.
    let tmp = dir.join("copies");
    std::fs::create_dir_all(&tmp).unwrap();
    let again = parse_maccy_db_in(&db, &PlainHost, &tmp).unwrap();
    assert_eq!(texts(&again), ["beta text", "alpha text"]);
    assert_eq!(
        std::fs::read_dir(&tmp).unwrap().count(),
        0,
        "the copy is removed"
    );
    // Not a database, and a database that isn't Maccy's.
    let junk = dir.join("junk.sqlite");
    std::fs::write(&junk, b"this is not sqlite").unwrap();
    assert!(matches!(
        Maccy.parse_file(&junk, &PlainHost),
        Err(ImportError::NotFormat("Maccy"))
    ));
    let other = dir.join("other.sqlite");
    rusqlite::Connection::open(&other)
        .unwrap()
        .execute_batch("CREATE TABLE t (x);")
        .unwrap();
    assert_eq!(
        found_id("other.sqlite", &std::fs::read(&other).unwrap()),
        None,
        "a SQLite file with another schema is not recognised"
    );
    assert!(matches!(
        Maccy.parse_file(&other, &PlainHost),
        Err(ImportError::NotFormat("Maccy"))
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The id of the source `detect` picks; `None` for not recognised and for a backup.
fn found_id(name: &str, bytes: &[u8]) -> Option<&'static str> {
    match detect(name, bytes).found {
        Detected::Source(s) => Some(s.id()),
        _ => None,
    }
}

fn also_ids(name: &str, bytes: &[u8]) -> Vec<&'static str> {
    detect(name, bytes).also.iter().map(|s| s.id()).collect()
}

/// Each rule of `detect`, in its order, and the ties (#342).
#[test]
fn detection_follows_the_rules_in_order() {
    // 2. JSON: a backup goes to Restore, other JSON to the JSON source, by content not name.
    let backup = br#"{"app":"ClipCraft","version":"0.8.2","settings":{"max_history":9}}"#;
    assert!(matches!(detect("x.txt", backup).found, Detected::Backup));
    assert_eq!(found_id("export.txt", br#"["a","b"]"#), Some("json"));
    assert_eq!(
        found_id("no-extension", br#"{"title":"t","text":"x"}"#),
        Some("json")
    );
    // A JSON file named .csv is still JSON.
    assert_eq!(found_id("a.csv", br#"[{"text":"x"}]"#), Some("json"));
    // A bare number is text, not JSON.
    assert_eq!(found_id("n.json", b"42"), Some("text"));
    // 3. Clipy's XML, whatever the name; other XML is not recognised.
    assert_eq!(found_id("snippets.txt", CLIPY.as_bytes()), Some("clipy"));
    assert!(also_ids("snippets.xml", CLIPY.as_bytes()).is_empty());
    assert!(matches!(
        detect("a.xml", b"<other/>").found,
        Detected::Unrecognized
    ));
    assert!(matches!(
        detect("a.xml", b"<folders><folder></folders>").found,
        Detected::Unrecognized
    ));
    // 4. CSV by extension and content; text lines could read it too.
    let csv = b"title,text\nHi,Hello\n";
    assert_eq!(found_id("a.csv", csv), Some("csv"));
    assert_eq!(also_ids("a.csv", csv), ["text"]);
    assert_eq!(found_id("a.tsv", b"title\ttext\nHi\tHello\n"), Some("csv"));
    // 5. Other text is text lines; with columns, CSV is offered, never chosen silently.
    assert_eq!(found_id("a.txt", b"one\ntwo\n"), Some("text"));
    assert!(also_ids("a.txt", b"one\ntwo\n").is_empty());
    assert_eq!(found_id("a.txt", csv), Some("text"));
    assert_eq!(also_ids("a.txt", csv), ["csv"]);
    assert_eq!(found_id("notes", b"hello"), Some("text"));
    assert_eq!(found_id("a.csv", b"just one line\nanother\n"), Some("csv"));
    // 6. Not recognised: binary, not UTF-8, empty, another SQLite schema.
    for (name, bytes) in [
        ("a.bin", &b"\xff\xfe\x00\x01"[..]),
        ("a.txt", &b""[..]),
        ("a.txt", &b"  \n "[..]),
        ("a.txt", &b"ab\0cd"[..]),
        ("a.sqlite", &b"SQLite format 3\0 and nothing else"[..]),
        ("a.png", &b"\x89PNG\r\n\x1a\n"[..]),
    ] {
        assert!(
            matches!(detect(name, bytes).found, Detected::Unrecognized),
            "{name}"
        );
    }
    // 1. SQLite with Maccy's tables, and only then.
    let mut db = b"SQLite format 3\0".to_vec();
    db.extend_from_slice(b"CREATE TABLE ZHISTORYITEM (a); CREATE TABLE ZHISTORYITEMCONTENT (b);");
    assert_eq!(found_id("whatever", &db), Some("maccy"));
    db.truncate(16);
    db.extend_from_slice(b"CREATE TABLE ZHISTORYITEM (a);");
    assert_eq!(found_id("Storage.sqlite", &db), None);
    db.truncate(16);
    db.extend_from_slice(b"CREATE TABLE ZHISTORYITEMCONTENT (b);");
    assert_eq!(
        found_id("Storage.sqlite", &db),
        None,
        "the content table alone is not Maccy"
    );
    // Maccy's table names in a text, JSON or CSV file never make it Maccy (SQLite first).
    let words = b"ZHISTORYITEM ZHISTORYITEMCONTENT\nsecond line\n";
    assert_eq!(found_id("Storage.sqlite", words), Some("text"));
    assert_eq!(
        found_id("a.json", br#"["ZHISTORYITEM","ZHISTORYITEMCONTENT"]"#),
        Some("json")
    );
    // Text that starts with `<` but is not markup is text lines.
    assert_eq!(found_id("a.txt", b"<3 thanks\nsee you\n"), Some("text"));
    assert!(matches!(
        detect("a.txt", b"<?xml version=\"1.0\"?><a/>").found,
        Detected::Unrecognized
    ));
    // A byte order mark does not hide the format.
    assert_eq!(found_id("a.txt", b"\xef\xbb\xbf[\"x\"]"), Some("json"));
}

#[test]
fn detection_never_panics() {
    for bytes in [
        &b""[..],
        b"\xef\xbb",
        b"[",
        b"<",
        b"SQLite format 3",
        &[0xff; 70_000],
    ] {
        let _ = detect("x", bytes);
        let _ = detect("", bytes);
    }
}

#[test]
fn nothing_panics_on_odd_input() {
    for text in [
        "",
        "\0",
        "[",
        "{\"snippets\":5}",
        "[[1]]",
        "[{}]",
        "<folders><folder></folders>",
        "\"\"\"\"",
        ",,,\n,,,",
        "[[null,null]]",
        "{\"history\":[{}]}",
        &"[".repeat(500),
        &"<folder>".repeat(500),
    ] {
        let _ = parse_any(text);
    }
}

#[test]
fn the_list_is_complete() {
    for s in SOURCES {
        assert!(!s.name().is_empty() && !s.brings().is_empty() && !s.how().is_empty());
        assert!(!s.extensions().is_empty());
        assert_eq!(source(s.id()).unwrap().id(), s.id());
    }
    let mut ids: Vec<_> = SOURCES.iter().map(|s| s.id()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), SOURCES.len());
}
