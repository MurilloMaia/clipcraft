use super::*;

fn entry(key: &'static str, name: &str, tags: &[(&'static str, &str)]) -> CatalogEntry {
    CatalogEntry {
        key,
        name: name.into(),
        description: format!("{name} description"),
        example_match: "",
        example_miss: "",
        added: false,
        tags: tags
            .iter()
            .map(|(id, n)| TagInfo {
                id,
                name: (*n).into(),
            })
            .collect(),
        does: String::new(),
        broad: false,
    }
}

fn sample() -> Vec<CatalogEntry> {
    vec![
        entry("cpf", "CPF", &[("brazil", "Brazil"), ("tax_id", "Tax ID")]),
        entry(
            "cnh",
            "CNH",
            &[("brazil", "Brasil"), ("documents", "Documentos")],
        ),
        entry(
            "ssn",
            "Social Security number",
            &[("united_states", "United States"), ("tax_id", "Tax ID")],
        ),
        entry(
            "email",
            "Email address",
            &[("global", "Global"), ("broad", "Broad")],
        ),
    ]
}

/// Choosing tags narrows the list: an entry must have all of them.
#[test]
fn a_chosen_tag_narrows_and_two_narrow_more() {
    let all = sample();
    let keys = |shown: Vec<usize>| -> Vec<&str> { shown.into_iter().map(|i| all[i].key).collect() };
    assert_eq!(
        keys(visible(&all, &[], &[]).0),
        ["cpf", "cnh", "ssn", "email"]
    );
    assert_eq!(keys(visible(&all, &[], &["tax_id"]).0), ["cpf", "ssn"]);
    assert_eq!(keys(visible(&all, &[], &["tax_id", "brazil"]).0), ["cpf"]);
    assert!(visible(&all, &[], &["brazil", "global"]).0.is_empty());
    assert_eq!(keys(visible(&all, &[], &["broad"]).0), ["email"]);
}

/// The search matches the name, the description and the tag names, with no case or accents,
/// and every word has to be found.
#[test]
fn search_matches_names_descriptions_and_tags_and_needs_every_word() {
    let all = sample();
    let find = |q: &str, tags: &[&str]| -> Vec<&str> {
        visible(&all, &words(q), tags)
            .0
            .into_iter()
            .map(|i| all[i].key)
            .collect()
    };
    assert_eq!(find("cpf", &[]), ["cpf"]);
    assert_eq!(
        find("TAX brazil", &[]),
        ["cpf"],
        "words in the tags, in any order"
    );
    assert_eq!(find("tax", &[]), ["cpf", "ssn"]);
    assert_eq!(find("documentos", &[]), ["cnh"]);
    assert_eq!(find("DOCUMENTOS", &[]), ["cnh"]);
    assert_eq!(find("description", &[]).len(), 4, "the description too");
    assert!(find("tax nothing", &[]).is_empty());
    assert_eq!(find("e-mail", &[]).len(), 0);
    assert_eq!(find("broad", &[]), ["email"], "Broad is searchable");
}

/// Matches the chosen tags hide are counted, so the list can say so.
#[test]
fn matches_hidden_by_the_chosen_tags_are_counted() {
    let all = sample();
    let (shown, hidden) = visible(&all, &words("tax"), &["brazil"]);
    assert_eq!((shown.len(), hidden), (1, 1));
    let (shown, hidden) = visible(&all, &words("zzz"), &["brazil"]);
    assert_eq!((shown.len(), hidden), (0, 0));
}

#[test]
fn the_selection_moves_a_row_or_a_page_and_stops_at_the_ends() {
    let keys: Vec<String> = (0..8).map(|i| format!("k{i}")).collect();
    assert_eq!(step(&keys, None, 1).as_deref(), Some("k0"));
    assert_eq!(step(&keys, None, -1).as_deref(), Some("k7"));
    assert_eq!(step(&keys, Some("k0"), -1).as_deref(), Some("k0"));
    assert_eq!(step(&keys, Some("k3"), 1).as_deref(), Some("k4"));
    assert_eq!(step(&keys, Some("k3"), 5).as_deref(), Some("k7"));
    assert_eq!(step(&keys, Some("k7"), 1).as_deref(), Some("k7"));
    assert_eq!(step(&keys, Some("gone"), 1).as_deref(), Some("k0"));
    assert_eq!(step(&[], Some("k1"), 1), None);
}

#[test]
fn an_excerpt_marks_the_match_and_cuts_the_context() {
    let text =
        "Invoice for 529.982.247-25, call +55 11 91234-5678 and then some more words after it";
    let start = text.find("529").unwrap();
    let x = excerpt(text, start, start + 14, 3);
    assert_eq!(x.found, "529.982.247-25");
    assert_eq!(x.before, "Invoice for ");
    assert!(x.after.starts_with(", call ") && x.after.ends_with('…'));
    assert_eq!(x.more, 2);
    let far = format!("{}X{}", "a".repeat(100), "b".repeat(100));
    let x = excerpt(&far, 100, 101, 1);
    assert!(x.before.starts_with('…') && x.before.chars().count() == 25);
    assert_eq!(x.more, 0);
    // A match cut at a character, never a panic on a wrong range.
    let _ = excerpt("é", 1, 2, 1);
}

/// Nothing tried in the dialog stays once it is closed: the text lives in the page's state,
/// which the dialog owns.
#[test]
fn the_tried_text_lives_only_in_the_dialogs_state() {
    let mut state = super::super::rules_list::State::default();
    state.open_try("a text that is nobody's");
    assert!(state.dialog_open());
    state.close_dialog();
    assert!(!state.dialog_open(), "the dialog and its text are gone");
}
