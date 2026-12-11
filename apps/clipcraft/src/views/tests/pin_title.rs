use super::super::*;

/// #228: a pin with a title is read, listed and spoken by its title, also while its text is
/// hidden; without a title, or unpinned, nothing changes.
#[test]
fn a_pinned_titles_is_what_the_row_and_a_screen_reader_say() {
    let mut s = Store::empty(None);
    s.add_text("first line\nsecond line".into());
    let st = s.settings.clone();
    let names = std::collections::HashMap::new();
    let id = s.clips[0].id;
    let plain = row_text(&s.clips[0], &st, false, &names);
    assert_eq!(plain.title, "first line…");
    s.clips[0].set_pinned(true);
    s.rename_clip(id, "Greeting");
    let c = s.clips[0].clone();
    let r = row_text(&c, &st, false, &names);
    assert_eq!(
        (r.title.as_str(), r.tail.as_str()),
        ("Greeting", " · first line")
    );
    assert_eq!(list_title(&c, &st, false, &names), "Greeting");
    assert_eq!(spoken_title(&c, &st, false, &names), "Greeting");
    // Hidden text: the title is still what it is called, and the text stays hidden.
    let mut hidden = c.clone();
    hidden.sensitive = Some(crate::store::Sensitive::Manual);
    let r = row_text(&hidden, &st, false, &names);
    assert_eq!((r.title.as_str(), r.tail.as_str()), ("Greeting", ""));
    assert_eq!(spoken_title(&hidden, &st, false, &names), "Greeting");
    // Unpinned: the text again.
    let mut loose = c;
    loose.set_pinned(false);
    assert_eq!(spoken_title(&loose, &st, false, &names), "first line…");
}
