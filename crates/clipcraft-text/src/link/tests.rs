use super::*;

#[test]
fn a_link_is_one_web_address_and_nothing_else() {
    let p = parse("  https://github.com/MurilloMaia/clipcraft?tab=readme#top \n").unwrap();
    assert_eq!(
        p.url,
        "https://github.com/MurilloMaia/clipcraft?tab=readme#top"
    );
    assert_eq!(p.host, "github.com");
    assert_eq!(p.rest, "/MurilloMaia/clipcraft?tab=readme#top");
    assert_eq!(
        parse("http://localhost:8080").unwrap().host,
        "localhost:8080"
    );
    assert_eq!(parse("https://example.com?x=1").unwrap().rest, "?x=1");
    for not in [
        "",
        "https://",
        "http:// ",
        "ftp://example.com",
        "example.com",
        "see https://example.com",
        "https://example.com and more",
        "https://exa mple.com",
        "https:///path",
        "https://example.com/\u{7}",
        "javascript:alert(1)",
    ] {
        assert!(parse(not).is_none(), "{not:?}");
    }
}

/// A user name or password in front of the host: no actions (the item stays a hidden one).
#[test]
fn an_address_with_a_password_is_not_offered_the_actions() {
    for url in [
        "https://me:hunter2@example.com/",
        "https://token@example.com/x",
        "http://user:pw@host",
    ] {
        assert!(parse(url).is_none(), "{url}");
        assert!(!offers_actions(url, false), "{url}");
        assert_eq!(clean(url), url, "{url} is left as it is");
        assert!(markdown(url).is_none());
    }
    // An @ later on is just part of the path or query.
    assert!(parse("https://example.com/@me?mail=a@b.c").is_some());
    // A hidden item never gets them, link or not.
    assert!(!offers_actions("https://example.com", true));
    assert!(offers_actions("https://example.com", false));
}

#[test]
fn utm_and_the_known_click_ids_are_removed() {
    assert_eq!(
        clean("https://example.com/post?utm_source=x&utm_medium=y&utm_campaign=z"),
        "https://example.com/post"
    );
    assert_eq!(
        clean("https://example.com/?id=7&fbclid=abc&sort=new&gclid=def"),
        "https://example.com/?id=7&sort=new"
    );
    for name in [
        "utm_source",
        "UTM_Term",
        "utm_anything_new",
        "fbclid",
        "gclid",
        "gclsrc",
        "dclid",
        "msclkid",
        "twclid",
        "ttclid",
        "yclid",
        "mc_cid",
        "mc_eid",
        "igshid",
        "_hsenc",
        "mkt_tok",
        "FBCLID",
    ] {
        assert!(is_tracking(name), "{name}");
        assert_eq!(
            clean(&format!("https://e.com/p?keep=1&{name}=v")),
            "https://e.com/p?keep=1",
            "{name}"
        );
    }
}

#[test]
fn other_parameters_keep_their_order_encoding_and_fragment() {
    let url = "https://example.com/search?q=caf%C3%A9+au+lait&page=2&lang=pt-BR#results";
    assert_eq!(clean(url), url);
    assert_eq!(
        clean("https://example.com/s?b=2&utm_source=a&a=1%202&c#frag?x=1"),
        "https://example.com/s?b=2&a=1%202&c#frag?x=1"
    );
    // Names are matched whole: near misses stay.
    for keep in [
        "fbclidx=1",
        "xfbclid=1",
        "utm=1",
        "utmsource=1",
        "ref=home",
        "id=3",
        "q=utm_source",
        "q=gclid%3Dabc",
    ] {
        let url = format!("https://example.com/?{keep}");
        assert_eq!(clean(&url), url, "{keep}");
    }
    // A parameter with no value, or an encoded name, is read as it is written.
    assert_eq!(
        clean("https://example.com/?fbclid&a=1"),
        "https://example.com/?a=1"
    );
    assert_eq!(
        clean("https://example.com/?%75tm_source=x&a=1"),
        "https://example.com/?%75tm_source=x&a=1",
        "an encoded name is not decoded"
    );
}

#[test]
fn nothing_left_drops_the_question_mark_and_keeps_the_fragment() {
    assert_eq!(
        clean("https://example.com/a?utm_source=x&fbclid=y"),
        "https://example.com/a"
    );
    assert_eq!(
        clean("https://example.com/a?utm_source=x#section-2"),
        "https://example.com/a#section-2"
    );
    assert_eq!(clean("https://example.com?gclid=1"), "https://example.com");
    assert_eq!(clean("https://example.com/?"), "https://example.com/?");
    assert_eq!(
        clean("https://example.com/a#x?utm_source=1"),
        "https://example.com/a#x?utm_source=1"
    );
}

#[test]
fn odd_and_malformed_text_comes_back_untouched() {
    for text in [
        "",
        "not a link utm_source=x",
        "example.com/?utm_source=x",
        "ftp://example.com/?utm_source=x",
        "https://",
        "https://exa mple.com/?utm_source=x",
        "  two words ?utm_source=x ",
    ] {
        assert_eq!(clean(text), text, "{text:?}");
    }
    // The spaces around a real link are not copied.
    assert_eq!(
        clean("  https://example.com/?utm_source=x\n"),
        "https://example.com/"
    );
    assert_eq!(
        clean("\thttps://example.com/?a=1\n"),
        "https://example.com/?a=1"
    );
    // No path, an IP address, a port, an encoded path.
    assert_eq!(
        clean("http://127.0.0.1:3000/?utm_medium=x"),
        "http://127.0.0.1:3000/"
    );
    assert_eq!(
        clean("https://example.com/a%20b/%E2%9C%93?utm_id=1"),
        "https://example.com/a%20b/%E2%9C%93"
    );
    // Cleaning twice changes nothing more.
    let once = clean("https://e.com/?a=1&utm_source=x&b=2&fbclid=3");
    assert_eq!(clean(&once), once);
}

#[test]
fn the_row_shows_the_host_and_the_start_of_the_path() {
    let parts = |t: &str| row_parts(t).unwrap();
    assert_eq!(
        parts("https://github.com/MurilloMaia/clipcraft"),
        ("github.com".into(), "/MurilloMaia/clipcraft".into())
    );
    assert_eq!(
        parts("https://github.com/"),
        ("github.com".into(), String::new())
    );
    assert_eq!(
        parts("https://github.com"),
        ("github.com".into(), String::new())
    );
    // A query or fragment is cut and says so.
    assert_eq!(
        parts("https://example.com/a/b?x=1&utm_source=2"),
        ("example.com".into(), "/a/b…".into())
    );
    assert_eq!(
        parts("https://example.com?x=1"),
        ("example.com".into(), "…".into())
    );
    let long = format!("https://example.com/{}", "a".repeat(100));
    let (_, path) = parts(&long);
    assert_eq!(path.chars().count(), 61);
    assert!(path.ends_with('…'));
    assert!(row_parts("just words").is_none());
    assert!(row_parts("https://me:pw@example.com/").is_none());
}

#[test]
fn markdown_links_use_the_host_and_keep_the_address_safe() {
    assert_eq!(
        markdown("https://github.com/MurilloMaia/clipcraft").unwrap(),
        "[github.com](https://github.com/MurilloMaia/clipcraft)"
    );
    assert_eq!(
        markdown(" https://en.wikipedia.org/wiki/Rust_(programming_language) ").unwrap(),
        "[en.wikipedia.org](https://en.wikipedia.org/wiki/Rust_%28programming_language%29)"
    );
    assert_eq!(
        markdown("http://[::1]:8080/x").unwrap(),
        "[::1:8080](http://[::1]:8080/x)"
    );
    assert!(markdown("not a link").is_none());
}
