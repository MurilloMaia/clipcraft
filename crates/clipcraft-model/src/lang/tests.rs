use super::*;

/// A clip or snippet stores its language by the variant's name, and the list offers every one
/// once, each with its own tag.
#[test]
fn every_language_is_listed_once_and_stored_by_name() {
    let mut tags = std::collections::BTreeSet::new();
    for (i, l) in Lang::ALL.into_iter().enumerate() {
        assert!(!Lang::ALL[..i].contains(&l), "{l:?} twice");
        assert!(tags.insert(l.tag()), "{} twice", l.tag());
        assert_eq!(serde_json::to_string(&l).unwrap(), format!("\"{l:?}\""));
    }
    assert_eq!(serde_json::to_string(&Lang::CSharp).unwrap(), r#""CSharp""#);
}

/// XML is a language of its own, written and read by name, with the HTML comment form.
#[test]
fn xml_is_saved_by_name_and_has_its_own_tag() {
    assert_eq!(serde_json::to_string(&Lang::Xml).unwrap(), r#""Xml""#);
    assert_eq!(serde_json::from_str::<Lang>(r#""Xml""#).unwrap(), Lang::Xml);
    assert_ne!(Lang::Xml.tag(), Lang::Html.tag());
    assert_eq!(Lang::Xml.block_comment(), Lang::Html.block_comment());
}

/// The three places a language is stored (a history item, a snippet, the settings) keep
/// loading when they name a language this build lacks: the item, the snippet and the other
/// settings are all there, shown as plain text. `Xml` round-trips.
#[test]
fn items_snippets_and_settings_with_an_unknown_language_still_load() {
    let clip = |lang: &str| {
        format!(r#"{{"id":1,"data":{{"Text":"t"}},"hash":1,"created":1,"lang":"{lang}"}}"#)
    };
    let c: crate::Clip = serde_json::from_str(&clip("Klingon")).unwrap();
    assert_eq!((c.text(), c.lang), (Some("t"), None));
    let c: crate::Clip = serde_json::from_str(&clip("Xml")).unwrap();
    assert_eq!(c.lang, Some(Lang::Xml));
    let back: crate::Clip = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(back.lang, Some(Lang::Xml));

    let snippet =
        |lang: &str| format!(r#"{{"id":2,"title":"T","content":"c","uses":4,"lang":"{lang}"}}"#);
    let s: crate::Snippet = serde_json::from_str(&snippet("Klingon")).unwrap();
    assert_eq!((s.content.as_str(), s.uses, s.lang), ("c", 4, None));
    let s: crate::Snippet = serde_json::from_str(&snippet("Xml")).unwrap();
    assert_eq!(s.lang, Some(Lang::Xml));

    let settings =
        |lang: &str| format!(r#"{{"code_indent":3,"code_default_lang":"{lang}"}}"#).into_bytes();
    let st = crate::Settings::from_file(&settings("Klingon")).unwrap();
    assert_eq!((st.code_indent, st.code_default_lang), (3, None));
    let st = crate::Settings::from_file(&settings("Xml")).unwrap();
    assert_eq!(st.code_default_lang, Some(Lang::Xml));
}

#[derive(Deserialize)]
struct Holder {
    #[serde(default, deserialize_with = "lenient_lang")]
    lang: Option<Lang>,
}

/// A name this build does not know reads as plain text; known names, null and a missing field
/// read as they always did.
#[test]
fn an_unknown_language_name_reads_as_plain_text() {
    let read = |j: &str| serde_json::from_str::<Holder>(j).unwrap().lang;
    assert_eq!(read(r#"{"lang":"Xml"}"#), Some(Lang::Xml));
    assert_eq!(read(r#"{"lang":"Rust"}"#), Some(Lang::Rust));
    assert_eq!(read(r#"{"lang":"Klingon"}"#), None);
    assert_eq!(read(r#"{"lang":42}"#), None);
    assert_eq!(read(r#"{"lang":null}"#), None);
    assert_eq!(read("{}"), None);
}
