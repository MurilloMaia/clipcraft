use super::*;

#[test]
fn import_message_counts_in_both_languages() {
    use clipcraft_i18n::{Language, set_language};
    set_language(Language::English);
    assert_eq!(added_message(1, 1), "Added 1 folder with 1 snippet.");
    assert_eq!(added_message(2, 5), "Added 2 folders with 5 snippets.");
    set_language(Language::Portuguese);
    assert_eq!(added_message(1, 3), "1 pasta e 3 snippets adicionados.");
    set_language(Language::English);
}
