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
        Language::Swedish,
        Language::Polish,
        Language::Ukrainian,
        Language::Russian,
    ] {
        set_language(lang);
        let zero = tn(0, "{} line", "{} lines");
        assert!(zero.starts_with("0 ") && zero != tn(1, "{} line", "{} lines"));
    }
    // Turkish puts the noun in the singular after any number.
    set_language(Language::Turkish);
    let noun = |n| {
        tn(n, "{} line", "{} lines")
            .split_once(' ')
            .map(|(_, w)| w.to_owned())
    };
    assert!(noun(1).is_some() && noun(0) == noun(1) && noun(2) == noun(1) && noun(5) == noun(1));
    set_language(Language::English);
}

/// #264: the rule of each language, in CLDR's terms. Every language but Polish has no "few";
/// only French counts 0 as the singular.
#[test]
fn plural_rules_are_the_languages_own() {
    for lang in Language::CONCRETE {
        let rule = lang.plural();
        for n in 0..300 {
            let want = match rule {
                Plural::OneOther => n == 1,
                Plural::ZeroOne => n <= 1,
                Plural::OneFewMany => n == 1,
                Plural::OneFewManyEast => n % 10 == 1 && n % 100 != 11,
            };
            assert_eq!(rule.form(n) == Form::One, want, "{lang:?} {n}");
            if !rule.has_few() {
                assert_ne!(rule.form(n), Form::Few, "{lang:?} {n}");
            }
        }
    }
    assert_eq!(Language::French.plural(), Plural::ZeroOne);
    assert_eq!(Language::Polish.plural(), Plural::OneFewMany);
    assert_eq!(Language::Ukrainian.plural(), Plural::OneFewManyEast);
    assert_eq!(Language::Russian.plural(), Plural::OneFewManyEast);
    for lang in Language::CONCRETE {
        if ![
            Language::French,
            Language::Polish,
            Language::Ukrainian,
            Language::Russian,
        ]
        .contains(lang)
        {
            assert_eq!(lang.plural(), Plural::OneOther, "{lang:?}");
        }
    }
}

/// `tn` still picks the singular or the plural text as it did before there was a third form:
/// the same strings for every language that has two.
#[test]
fn counts_in_two_form_languages_pick_one_or_the_other_text() {
    for lang in Language::CONCRETE {
        if lang.plural().has_few() {
            continue;
        }
        set_language(*lang);
        for n in 0..120 {
            let singular = n == 1 || (n == 0 && *lang == Language::French);
            let want = tf(if singular { "{} line" } else { "{} lines" }, &[&n]);
            assert_eq!(tn(n, "{} line", "{} lines"), want, "{lang:?} {n}");
        }
    }
    set_language(Language::English);
}

/// #264: Polish has one (1), few (2 to 4, 22 to 24 ... but not 12 to 14) and many (0, 5 to 21,
/// 25 to 31 ...), as CLDR defines it for whole numbers.
#[test]
fn polish_counts_take_one_few_or_many() {
    use Form::{Few, Many, One};
    let rule = Language::Polish.plural();
    for (n, want) in [
        (0, Many),
        (1, One),
        (2, Few),
        (3, Few),
        (4, Few),
        (5, Many),
        (11, Many),
        (12, Many),
        (13, Many),
        (14, Many),
        (15, Many),
        (21, Many),
        (22, Few),
        (24, Few),
        (25, Many),
        (31, Many),
        (32, Few),
        (100, Many),
        (101, Many),
        (102, Few),
        (112, Many),
        (1002, Few),
    ] {
        assert_eq!(rule.form(n), want, "{n}");
    }
    // The three texts of a count are three different ones in the file, and the text follows
    // the form: the words after the number are the same within a form.
    set_language(Language::Polish);
    let noun = |n| {
        let s = tn(n, "{} line", "{} lines");
        s.strip_prefix(&format!("{n} "))
            .map(str::to_owned)
            .unwrap_or(s)
    };
    let (one, few, many) = (noun(1), noun(2), noun(5));
    assert!(
        one != few && few != many && one != many,
        "{one} {few} {many}"
    );
    for n in [2, 3, 4, 22, 23, 24, 102] {
        assert_eq!(noun(n), few, "{n}");
    }
    for n in [0, 5, 11, 12, 13, 14, 21, 25, 100, 112] {
        assert_eq!(noun(n), many, "{n}");
    }
    assert_eq!(noun(1), one);
    // With no few entry in the file, the many text stands in (a text no file has: English).
    assert_eq!(tn(3, "{} nothing", "{} nothings"), "3 nothings");
    set_language(Language::English);
}

/// #265: Ukrainian and Russian have one (1, 21, 31, 101 ... but not 11, 111), few (2 to 4,
/// 22 to 24 ... but not 12 to 14) and many (0, 5 to 20, 25 to 30 ...), as CLDR defines it for
/// whole numbers. Unlike Polish, 21 and 101 take the form of 1.
#[test]
fn ukrainian_and_russian_counts_take_one_few_or_many() {
    use Form::{Few, Many, One};
    for lang in [Language::Ukrainian, Language::Russian] {
        let rule = lang.plural();
        for (n, want) in [
            (0, Many),
            (1, One),
            (2, Few),
            (3, Few),
            (4, Few),
            (5, Many),
            (10, Many),
            (11, Many),
            (12, Many),
            (13, Many),
            (14, Many),
            (15, Many),
            (20, Many),
            (21, One),
            (22, Few),
            (24, Few),
            (25, Many),
            (31, One),
            (100, Many),
            (101, One),
            (102, Few),
            (111, Many),
            (112, Many),
            (121, One),
            (1002, Few),
            (1011, Many),
        ] {
            assert_eq!(rule.form(n), want, "{lang:?} {n}");
        }
        assert!(rule.has_few());
    }
    // Polish keeps its own boundaries: 21 and 101 are many there.
    assert_eq!(Language::Polish.plural().form(21), Many);
    assert_eq!(Language::Polish.plural().form(101), Many);
    // The text follows the form: 1, 21 and 101 the same words, 2 and 24 the same words, 5 and
    // 11 the same words, and the three are different (the number is the first word).
    for lang in [Language::Ukrainian, Language::Russian] {
        set_language(lang);
        let noun = |n| {
            let s = tn(n, "{} line", "{} lines");
            s.strip_prefix(&format!("{n} "))
                .map(str::to_owned)
                .unwrap_or(s)
        };
        let (one, few, many) = (noun(1), noun(2), noun(5));
        assert!(
            one != few && few != many && one != many,
            "{lang:?}: {one} {few} {many}"
        );
        for n in [21, 31, 101] {
            assert_eq!(noun(n), one, "{lang:?} {n}");
        }
        for n in [3, 4, 22, 24, 102] {
            assert_eq!(noun(n), few, "{lang:?} {n}");
        }
        for n in [0, 11, 12, 14, 20, 25, 100, 111] {
            assert_eq!(noun(n), many, "{lang:?} {n}");
        }
    }
    set_language(Language::English);
}

/// #265: comparing without case works for Cyrillic: `fold` lower-cases it, as the language
/// picker and the shortcuts search need, and leaves the letters themselves alone (й, ё, ї and
/// ґ stay, they are letters of their own and not an accent on и, е, і or г).
#[test]
fn fold_lowers_cyrillic_and_keeps_its_letters() {
    assert_eq!(fold("Українська"), "українська");
    assert_eq!(fold("РУССКИЙ"), "русский");
    assert_eq!(fold("Їжак Ґанок Ёлка Йод"), "їжак ґанок ёлка йод");
    assert_ne!(fold("Йод"), fold("Иод"));
    // Typed in either case, a word is found; the two languages' shared letters match.
    assert!(fold("Типи вмісту").contains(&fold("ТИПИ")));
    assert!(fold("Типы содержимого").contains(&fold("СОДЕРЖ")));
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
        ("Polish", Language::Polish),
        ("Turkish", Language::Turkish),
        ("Swedish", Language::Swedish),
        ("Ukrainian", Language::Ukrainian),
        ("Russian", Language::Russian),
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
        ("pl-PL", Some(Language::Polish)),
        ("pl_PL.UTF-8", Some(Language::Polish)),
        ("tr-TR", Some(Language::Turkish)),
        ("tr_TR.UTF-8", Some(Language::Turkish)),
        ("sv-SE", Some(Language::Swedish)),
        ("sv_FI.UTF-8", Some(Language::Swedish)),
        ("uk-UA", Some(Language::Ukrainian)),
        ("uk_UA.UTF-8", Some(Language::Ukrainian)),
        ("ru-RU", Some(Language::Russian)),
        ("ru_RU.UTF-8", Some(Language::Russian)),
        ("ru_UA", Some(Language::Russian)),
        ("en-GB", Some(Language::English)),
        // Not a prefix match: Filipino is not Finnish, nor "est" Spanish.
        ("fil-PH", None),
        ("est", None),
        ("ja-JP", Some(Language::Japanese)),
        ("ja_JP.UTF-8", Some(Language::Japanese)),
        // Simplified Chinese, and not the Traditional script (#266).
        ("zh-CN", Some(Language::ChineseSimplified)),
        ("zh-Hans", Some(Language::ChineseSimplified)),
        ("zh_SG.UTF-8", Some(Language::ChineseSimplified)),
        ("zh-Hans-HK", Some(Language::ChineseSimplified)),
        ("zh-TW", None),
        ("zh_HK.UTF-8", None),
        ("zh-Hant", None),
        ("zh-Hant-MO", None),
        ("ko-KR", None),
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
    assert_eq!(Language::Polish.label(), "Polski");
    assert_eq!(Language::Turkish.label(), "Türkçe");
    assert_eq!(Language::Swedish.label(), "Svenska");
    assert_eq!(Language::Ukrainian.label(), "Українська");
    assert_eq!(Language::Russian.label(), "Русский");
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
            "Polski",
            "Português (Brasil)",
            "Svenska",
            "Türkçe",
            "Русский",
            "Українська",
            "日本語",
            "简体中文"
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
    assert_eq!(Language::picker_matches("polski"), [Language::Polish]);
    // "pl" is also in "Chinese (Simplified)"; the code's own language comes first, so Enter
    // picks it.
    assert_eq!(
        Language::picker_matches("pl"),
        [Language::Polish, Language::ChineseSimplified]
    );
    assert_eq!(Language::picker_matches("turkish"), [Language::Turkish]);
    // "Türkçe" is found by its plain spelling and by its code.
    assert_eq!(Language::picker_matches("turkce"), [Language::Turkish]);
    assert_eq!(Language::picker_matches("tr"), [Language::Turkish]);
    assert_eq!(Language::picker_matches("svenska"), [Language::Swedish]);
    assert_eq!(Language::picker_matches("swedish"), [Language::Swedish]);
    assert_eq!(Language::picker_matches("sv"), [Language::Swedish]);
    assert_eq!(Language::picker_matches("japanese"), [Language::Japanese]);
    assert_eq!(Language::picker_matches("ja"), [Language::Japanese]);
    assert_eq!(Language::picker_matches("日本"), [Language::Japanese]);
    assert_eq!(
        Language::picker_matches("chinese"),
        [Language::ChineseSimplified]
    );
    assert_eq!(
        Language::picker_matches("zh-hans"),
        [Language::ChineseSimplified]
    );
    assert_eq!(
        Language::picker_matches("中文"),
        [Language::ChineseSimplified]
    );
    // Cyrillic names are found by what is typed in either case and by the English name and code.
    assert_eq!(Language::picker_matches("русский"), [Language::Russian]);
    assert_eq!(Language::picker_matches("РУССК"), [Language::Russian]);
    assert_eq!(Language::picker_matches("russian"), [Language::Russian]);
    assert_eq!(Language::picker_matches("ru"), [Language::Russian]);
    assert_eq!(
        Language::picker_matches("українська"),
        [Language::Ukrainian]
    );
    assert_eq!(Language::picker_matches("УКРАЇН"), [Language::Ukrainian]);
    assert_eq!(Language::picker_matches("ukrainian"), [Language::Ukrainian]);
    assert_eq!(Language::picker_matches("uk"), [Language::Ukrainian]);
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
            Language::Dutch,
            Language::Russian,
            Language::Ukrainian,
            Language::Japanese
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

/// The sentence that explains the full reset names the word the reset dialog checks: the
/// translation of "RESET" (`onboarding.rs` compares the typed text with it). Spanish and
/// Portuguese once said "RESET" while the dialog wanted RESTABLECER and RESTAURAR.
#[test]
fn the_reset_sentence_names_the_word_the_dialog_checks() {
    const SENTENCE: &str = "To erase everything, you type RESET. It can't be undone.";
    for lang in Language::TRANSLATED {
        let entries: std::collections::HashMap<String, String> =
            entries_of(*lang).into_iter().collect();
        let (Some(word), Some(sentence)) = (entries.get("RESET"), entries.get(SENTENCE)) else {
            continue;
        };
        assert!(
            sentence.contains(word.as_str()),
            "{lang:?}: the dialog checks {word:?}, but the sentence says {sentence:?}"
        );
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
