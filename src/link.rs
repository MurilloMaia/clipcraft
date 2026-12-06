//! Links (#222): an item that is one web address can be opened, copied without its tracking
//! parameters, or copied as a Markdown link, and its row shows the host.
//!
//! Everything here is plain text work. Nothing reaches the network: no favicon, no page title,
//! not even to draw a row. The one action that does reach it, opening the address in the
//! browser, is `ShelfApp::use_link` and happens only when the person asks for it by key or
//! button, never on Enter.

/// A web address as written: `https://` or `http://`, one word, a host, and no user name or
/// password in front of the host (an address that carries one gets none of the link actions).
#[derive(Debug, PartialEq, Eq)]
pub struct Parsed<'a> {
    /// The text without the spaces around it.
    pub url: &'a str,
    /// The host as written (`github.com`, `localhost:8080`, `[::1]`), without the port's
    /// removal: what the person would call the site.
    pub host: &'a str,
    /// From the first `/`, `?` or `#` after the host (empty when there is none).
    pub rest: &'a str,
}

/// Read `text` as one link, or None when it is not one: another scheme, text around it, no host,
/// control characters, or a user name / password before the host.
pub fn parse(text: &str) -> Option<Parsed<'_>> {
    let url = text.trim();
    let after = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    if after.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let end = after.find(['/', '?', '#']).unwrap_or(after.len());
    let (authority, rest) = after.split_at(end);
    // `user:password@host`: never offered the actions (and the item is hidden elsewhere).
    if authority.contains('@') || authority.is_empty() {
        return None;
    }
    Some(Parsed {
        url,
        host: authority,
        rest,
    })
}

/// The path part of an address as the row shows it: from the first `/`, up to the query or
/// fragment. "…" at the end when something was cut off (the rest of the path, or the query
/// or fragment). Empty for an address with no path.
pub fn row_path(p: &Parsed<'_>, max_chars: usize) -> String {
    let path_end = p.rest.find(['?', '#']).unwrap_or(p.rest.len());
    let (path, more) = p.rest.split_at(path_end);
    let path = if path == "/" { "" } else { path };
    let mut out: String = path.chars().take(max_chars).collect();
    if path.chars().count() > max_chars || !more.is_empty() {
        out.push('…');
    }
    out
}

/// What a row shows for a link, as (host, path): "github.com" and "/MurilloMaia/clipcraft/…".
pub fn row_parts(text: &str) -> Option<(String, String)> {
    let p = parse(text)?;
    Some((p.host.to_string(), row_path(&p, 60)))
}

/// Parameter names that only say where a click came from (analytics, ads, newsletters,
/// share buttons), in lower case. `utm_` followed by anything is covered by `is_tracking`.
/// A parameter is removed only when its whole name is here: `fbclid` goes, `fbclidx` stays.
const TRACKING: &[&str] = &[
    // Ads
    "gclid",
    "gclsrc",
    "gbraid",
    "wbraid",
    "dclid",
    "fbclid",
    "msclkid",
    "twclid",
    "ttclid",
    "li_fat_id",
    "yclid",
    "epik",
    "irclickid",
    "sclid",
    // Email and marketing tools
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "vero_id",
    "oly_enc_id",
    "oly_anon_id",
    "__s",
    // Share buttons and analytics
    "igshid",
    "igsh",
    "_ga",
    "_gl",
    "ref_src",
    "ref_url",
];

/// Is the parameter `name` one of the tracking ones?
pub fn is_tracking(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("utm_") || TRACKING.contains(&n.as_str())
}

/// The address without its tracking parameters (`utm_*`, `fbclid`, `gclid` and the others in
/// `TRACKING`). Everything else stays exactly as written: the other parameters and their
/// order, the percent-encoding, the path and the fragment. Text that is not a link, or has
/// nothing to remove, comes back as it was (the spaces around a link are not kept: a link is
/// copied without them).
pub fn clean(text: &str) -> String {
    let Some(p) = parse(text) else {
        return text.to_string();
    };
    let url = p.url;
    let (before_fragment, fragment) = match url.find('#') {
        Some(i) => (&url[..i], &url[i..]),
        None => (url, ""),
    };
    let Some(q) = before_fragment.find('?') else {
        return url.to_string();
    };
    let (base, query) = (&before_fragment[..q], &before_fragment[q + 1..]);
    let kept: Vec<&str> = query
        .split('&')
        .filter(|param| {
            let name = param.split('=').next().unwrap_or("");
            !is_tracking(name)
        })
        .collect();
    if kept.len() == query.split('&').count() {
        return url.to_string();
    }
    // `?` with nothing left behind it is dropped; empty pieces ("a&&b") were already there.
    let kept: Vec<&str> = kept.into_iter().filter(|s| !s.is_empty()).collect();
    if kept.is_empty() {
        format!("{base}{fragment}")
    } else {
        format!("{base}?{}{fragment}", kept.join("&"))
    }
}

/// `[host](address)`: the address is written as it is, except that `(` and `)` (and `<` `>`)
/// are percent-encoded so they can't end the link early. None when the text is not a link.
pub fn markdown(text: &str) -> Option<String> {
    let p = parse(text)?;
    let mut dest = String::with_capacity(p.url.len());
    for c in p.url.chars() {
        match c {
            '(' => dest.push_str("%28"),
            ')' => dest.push_str("%29"),
            '<' => dest.push_str("%3C"),
            '>' => dest.push_str("%3E"),
            _ => dest.push(c),
        }
    }
    let label: String = p.host.chars().filter(|c| !matches!(c, '[' | ']')).collect();
    let label = if label.is_empty() { p.host } else { &label };
    Some(format!("[{label}]({dest})"))
}

/// Can the actions be offered for this text? A link, not hidden, with no password in it.
pub fn offers_actions(text: &str, hidden: bool) -> bool {
    !hidden && parse(text).is_some()
}

#[cfg(test)]
mod tests {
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
}
