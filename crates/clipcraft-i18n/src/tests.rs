use super::*;

/// French counts 0 as singular ("0 ligne"); the others, like English, do not.
#[test]
fn counts_follow_each_languages_plural_rule() {
    set_language(Language::French);
    assert_eq!(tn(0, "{} line", "{} lines"), "0 ligne");
    assert_eq!(tn(1, "{} line", "{} lines"), "1 ligne");
    assert_eq!(tn(2, "{} line", "{} lines"), "2 lignes");
    for lang in [
        Language::English,
        Language::Spanish,
        Language::German,
        Language::Italian,
        Language::Dutch,
    ] {
        set_language(lang);
        let zero = tn(0, "{} line", "{} lines");
        assert!(zero.starts_with("0 ") && zero != tn(1, "{} line", "{} lines"));
    }
    set_language(Language::English);
}

#[test]
fn a_locale_names_its_country() {
    assert_eq!(country_of_locale("pt-BR").as_deref(), Some("BR"));
    assert_eq!(country_of_locale("pt_BR.UTF-8").as_deref(), Some("BR"));
    assert_eq!(country_of_locale("en-US").as_deref(), Some("US"));
    assert_eq!(country_of_locale("de_DE@euro").as_deref(), Some("DE"));
    assert_eq!(country_of_locale("zh-Hant-TW").as_deref(), Some("TW"));
    assert_eq!(country_of_locale("pt"), None);
    assert_eq!(country_of_locale("C"), None);
    assert_eq!(country_of_locale(""), None);
}

/// The settings file stores the variant's name: files written before the other languages
/// existed must keep loading.
#[test]
fn language_names_in_settings_files_still_load() {
    for (name, lang) in [
        ("System", Language::System),
        ("English", Language::English),
        ("Portuguese", Language::Portuguese),
        ("Spanish", Language::Spanish),
        ("German", Language::German),
        ("French", Language::French),
        ("Italian", Language::Italian),
        ("Dutch", Language::Dutch),
    ] {
        let json = format!("\"{name}\"");
        assert_eq!(serde_json::from_str::<Language>(&json).unwrap(), lang);
        assert_eq!(serde_json::to_string(&lang).unwrap(), json);
    }
}

/// "Match system": the first part of the locale decides, whatever the region or encoding.
#[test]
fn system_locales_map_to_languages() {
    for (locale, want) in [
        ("pt-BR", Some(Language::Portuguese)),
        ("pt_PT", Some(Language::Portuguese)),
        ("es-MX", Some(Language::Spanish)),
        ("es", Some(Language::Spanish)),
        ("de-AT", Some(Language::German)),
        ("de_DE.UTF-8", Some(Language::German)),
        ("fr-CA", Some(Language::French)),
        ("FR_fr", Some(Language::French)),
        ("it-CH", Some(Language::Italian)),
        ("it_IT.UTF-8", Some(Language::Italian)),
        ("nl-BE", Some(Language::Dutch)),
        ("nl_NL.UTF-8", Some(Language::Dutch)),
        ("en-GB", Some(Language::English)),
        // Not a prefix match: Filipino is not Finnish, nor "est" Spanish.
        ("fil-PH", None),
        ("est", None),
        ("ja-JP", None),
        ("", None),
    ] {
        assert_eq!(Language::of_locale(locale), want, "{locale}");
    }
}

/// The picker shows each language in its own words, and every code is unique.
#[test]
fn languages_have_their_own_names_and_codes() {
    assert_eq!(Language::Spanish.label(), "Español");
    assert_eq!(Language::German.label(), "Deutsch");
    assert_eq!(Language::French.label(), "Français");
    assert_eq!(Language::Italian.label(), "Italiano");
    assert_eq!(Language::Dutch.label(), "Nederlands");
    let mut codes: Vec<&str> = Language::CHOICES.iter().map(|l| l.code()).collect();
    let n = codes.len();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), n);
    assert_eq!(Language::from_code("de"), Some(Language::German));
    assert_eq!(Language::from_code("xx"), None);
}

/// #278: the English names are there for the search, and are not the native ones.
#[test]
fn every_language_has_an_english_name() {
    for l in Language::CONCRETE {
        assert!(!l.english_name().is_empty(), "{l:?}");
    }
    assert_eq!(Language::German.english_name(), "German");
    assert_eq!(Language::Portuguese.english_name(), "Portuguese (Brazil)");
}

#[test]
fn folding_drops_case_and_accents() {
    assert_eq!(fold("Português (Brasil)"), "portugues (brasil)");
    assert_eq!(fold("ÉCOLE"), "ecole");
    assert_eq!(fold("Ñandú"), "nandu");
    assert_eq!(fold("Straße"), "strasse");
    assert_eq!(fold("Łódź"), "lodz");
    // A letter and its mark apart (the decomposed spelling) fold the same as one piece.
    assert_eq!(fold("e\u{301}"), fold("é"));
    // Other scripts stay as they are.
    assert_eq!(fold("日本語"), "日本語");
}

#[test]
fn the_picker_lists_languages_alphabetically_after_match_system() {
    set_language(Language::English);
    let order = Language::picker_order();
    assert_eq!(order[0], Language::System);
    let names: Vec<&str> = order[1..].iter().map(|l| l.label()).collect();
    assert_eq!(
        names,
        [
            "Deutsch",
            "English",
            "Español",
            "Français",
            "Italiano",
            "Nederlands",
            "Português (Brasil)"
        ]
    );
    // Every language is there once, and the order does not depend on the interface language.
    assert_eq!(order.len(), Language::CHOICES.len());
    set_language(Language::German);
    assert_eq!(Language::picker_order(), order);
    set_language(Language::English);
}

/// The order is a rule, not a list: accents and case do not move a name.
#[test]
fn the_picker_order_ignores_case_and_accents() {
    let mut names = ["Éire", "eesti", "Zulu", "Ábaco", "abc", "Ñandú"];
    names.sort_by_cached_key(|n| (fold(n), (*n).to_string()));
    assert_eq!(names, ["Ábaco", "abc", "eesti", "Éire", "Ñandú", "Zulu"]);
}

#[test]
fn the_picker_search_finds_a_language_by_any_of_its_names_and_its_code() {
    set_language(Language::English);
    for q in [
        "ger",
        "german",
        "deutsch",
        "deu",
        "DEUT",
        "  German ",
        "Déutsch",
    ] {
        assert_eq!(Language::picker_matches(q), [Language::German], "{q:?}");
    }
    for q in [
        "portugues",
        "Português",
        "portuguese",
        "pt",
        "pt-br",
        "brasil",
        "brazil",
    ] {
        assert_eq!(Language::picker_matches(q), [Language::Portuguese], "{q:?}");
    }
    assert_eq!(Language::picker_matches("espanol"), [Language::Spanish]);
    assert_eq!(Language::picker_matches("spanish"), [Language::Spanish]);
    assert_eq!(Language::picker_matches("fr"), [Language::French]);
    assert_eq!(Language::picker_matches("Francais"), [Language::French]);
    assert_eq!(Language::picker_matches("italiano"), [Language::Italian]);
    assert_eq!(Language::picker_matches("it"), [Language::Italian]);
    assert_eq!(Language::picker_matches("dutch"), [Language::Dutch]);
    assert_eq!(Language::picker_matches("nederlands"), [Language::Dutch]);
    assert_eq!(Language::picker_matches("nl"), [Language::Dutch]);
    // A short query matches anywhere in a name: "de" is in "Deutsch" and "Nederlands".
    assert_eq!(
        Language::picker_matches("de"),
        [Language::German, Language::Dutch]
    );
    assert_eq!(Language::picker_matches("sys"), [Language::System]);
    // Matches keep the list's order; blank text matches everything.
    assert_eq!(
        Language::picker_matches("an"),
        [
            Language::German,
            Language::Spanish,
            Language::French,
            Language::Italian,
            Language::Dutch
        ]
    );
    assert_eq!(Language::picker_matches(""), Language::picker_order());
    assert_eq!(Language::picker_matches("   "), Language::picker_order());
    assert!(Language::picker_matches("klingon").is_empty());
}

/// #414: no language puts a space before "…" or "..." ("Regel hinzufügen …"): the rest of
/// every file closes the word up, and a label that wraps must not strand the mark.
#[test]
fn no_translation_has_a_space_before_an_ellipsis() {
    let spaced = |s: &str| {
        ["…", "..."].iter().any(|dots| {
            s.match_indices(dots)
                .any(|(i, _)| s[..i].chars().next_back().is_some_and(char::is_whitespace))
        })
    };
    for lang in Language::TRANSLATED {
        for (key, value) in entries_of(*lang) {
            assert!(!spaced(&value), "{lang:?}: {key:?} -> {value:?}");
        }
    }
}

/// Whether `value` addresses the person formally (#419). German uses *du* (GLOSSARY.md), so
/// any "Ihr", "Ihre", "Ihnen" and so on is a mistake, and so is "Sie" right after a word in
/// the same clause: a verb-first imperative ("Klicken Sie"), "was Sie", "wenn Sie". Plain
/// "Sie" at the start of a sentence or clause is how German writes "they" and "it" (the
/// feminine or plural noun of the sentence before) and stays allowed; so does a lower-case
/// "sie". The rule is by shape, not by meaning, so it cannot tell a "Sie" that means "you" at
/// the start of a sentence from one that means "they": that case is left to review.
fn has_formal_address(value: &str) -> bool {
    const POSSESSIVE: [&str; 7] = ["Ihr", "Ihre", "Ihren", "Ihrem", "Ihrer", "Ihres", "Ihnen"];
    let words: Vec<&str> = value.split_whitespace().collect();
    let bare = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
    words.iter().enumerate().any(|(i, word)| {
        let b = bare(word);
        if POSSESSIVE.contains(&b.as_str()) {
            return true;
        }
        // The previous word closing a sentence or clause ("…: Sie öffnet") makes "Sie" the
        // start of a new one.
        let after_a_break =
            i == 0 || words[i - 1].ends_with(['.', ':', ';', '!', '?', '(', '“', '«']);
        b == "Sie" && !after_a_break
    })
}

/// #419: no German string uses the formal address, and nothing slips in again.
#[test]
fn german_addresses_the_person_with_du() {
    // Strings that keep a capitalised Ihr-form or "Sie" on purpose, by English key, with the
    // reason. Anything else that matches is a mistake.
    const ALLOWED: [&str; 1] = [
        // "Ihre Werte" starts a sentence and means "their values" (the secrets named just
        // before), not "your values".
        "The backup lists secrets this computer doesn't have: {}. Their values are never in a backup, so add them again in Secrets.",
    ];
    let mut bad = Vec::new();
    for (key, value) in entries_of(Language::German) {
        if has_formal_address(&value) && !ALLOWED.contains(&key.as_str()) {
            bad.push(format!("{key:?} -> {value:?}"));
        }
    }
    assert!(
        bad.is_empty(),
        "formal German address, use du:\n{}",
        bad.join("\n")
    );
}

#[test]
fn the_formal_address_check_catches_ihr_forms_and_imperatives() {
    for formal in [
        "Ihre Regeln",
        "Klicken Sie auf Speichern.",
        "Nichts, was Sie hier eingeben, wird gespeichert.",
        "Ein Snippet, das Sie einfügen oder kopieren.",
        "Das gehört Ihnen.",
    ] {
        assert!(has_formal_address(formal), "{formal}");
    }
    for informal in [
        "Deine Regeln",
        "Klicke auf Speichern.",
        "Die Leiste gehört zum Fenster: Sie öffnet sich nie.",
        "Sie werden nie auf die Festplatte geschrieben.",
        "Nichts wird gesichert. Sie bleiben verborgen.",
    ] {
        assert!(!has_formal_address(informal), "{informal}");
    }
}
