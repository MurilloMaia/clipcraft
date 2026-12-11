use super::never_available;

/// #360: the list says only how many folders are kept away, and nothing when none is.
#[test]
fn never_available_counts_the_folders_kept_away_and_names_none() {
    let none = never_available(0, &[], 0);
    assert!(none.iter().all(|l| !l.contains("folder")));
    let one = never_available(1, &[], 0);
    let three = never_available(3, &[], 0);
    assert_eq!(one.len(), none.len() + 1);
    assert!(one.last().unwrap().starts_with("1 snippet folder "));
    assert!(three.last().unwrap().starts_with("3 snippet folders "));
}

/// #360: the catalogue rules that are on are named, the person's own only counted, and the
/// folders count stays last.
#[test]
fn never_available_names_catalogue_rules_and_counts_the_persons_own() {
    let l = never_available(1, &["CPF".to_string(), "IBAN".to_string()], 2);
    assert!(l.iter().any(|x| x.ends_with(": CPF, IBAN")));
    assert!(
        l.iter()
            .any(|x| x == "text that matches 2 of the person's own rules")
    );
    assert!(l.last().unwrap().starts_with("1 snippet folder "));
    let none = never_available(0, &[], 0);
    assert!(none.iter().all(|x| !x.contains("rule")));
    assert!(
        none.iter()
            .any(|x| x == "copies from the apps in Exclusions")
    );
}
