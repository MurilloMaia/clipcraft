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
fn row_path(p: &Parsed<'_>, max_chars: usize) -> String {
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
fn is_tracking(name: &str) -> bool {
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
mod tests;
