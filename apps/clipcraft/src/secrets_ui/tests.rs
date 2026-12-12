use crate::app::{ShelfApp, Tab};
use crate::snippets_ui::tests::screen::*;
use crate::sync::LockExt;
use eframe::egui;

fn draw(app: &mut ShelfApp, ui: &mut egui::Ui, ctx: &egui::Context) {
    app.secrets_tab(ui, ctx);
    app.secret_dialog_ui(ctx);
}

/// #247: ⌘F puts the focus in "Find by name" and selects its text.
#[test]
fn find_focuses_and_selects_the_search_box() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Secrets);
    app.secrets.search = "bank".into();
    let id = super::secret_search_id();
    frame(&ctx, &mut app, 1.0, vec![], draw);
    ctx.memory_mut(|m| m.surrender_focus(id));
    frame(&ctx, &mut app, 1.1, vec![], draw);
    assert!(!ctx.memory(|m| m.has_focus(id)));
    frame(
        &ctx,
        &mut app,
        1.2,
        vec![find_press(egui::Modifiers::NONE)],
        draw,
    );
    assert!(all_selected(&ctx, id, "bank"));
}

/// Every sample secret value, from the in-memory vault.
fn values(app: &ShelfApp) -> Vec<String> {
    let s = app.store.lock_or_recover();
    s.secrets
        .iter()
        .map(|m| s.vault.get(m.id).unwrap())
        .collect()
}

/// Show reveals the value for 10 s, with its countdown; then it is masked again on its own.
#[test]
fn a_shown_secret_is_masked_again_after_ten_seconds() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Secrets);
    let id = app
        .secrets
        .selected
        .or_else(|| app.store.lock_or_recover().secrets.first().map(|m| m.id))
        .unwrap();
    let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
    assert!(has(&nodes, crate::i18n::t("Secret value, hidden")));
    frame(
        &ctx,
        &mut app,
        2.0,
        vec![click(named(&nodes, crate::i18n::t("Show")))],
        draw,
    );
    assert_eq!(
        app.secrets.revealed.as_ref().map(|(x, _)| *x),
        Some(id),
        "Show reveals it"
    );
    let nodes = frame(&ctx, &mut app, 7.0, vec![], draw);
    assert!(app.secrets.revealed.is_some(), "still shown after 5 s");
    assert!(has(&nodes, crate::i18n::t("Secret value, shown")));
    assert!(
        has(&nodes, &crate::i18n::tf("Hidden again in {} s", &[&5])),
        "the countdown says when"
    );
    frame(&ctx, &mut app, 12.1, vec![], draw);
    assert!(app.secrets.revealed.is_none(), "masked again after 10 s");
    // Hide masks it at once.
    let nodes = frame(&ctx, &mut app, 13.0, vec![], draw);
    frame(
        &ctx,
        &mut app,
        13.5,
        vec![click(named(&nodes, crate::i18n::t("Show")))],
        draw,
    );
    let nodes = frame(&ctx, &mut app, 14.0, vec![], draw);
    frame(
        &ctx,
        &mut app,
        14.5,
        vec![click(named(&nodes, crate::i18n::t("Hide")))],
        draw,
    );
    assert!(app.secrets.revealed.is_none());
}

/// "Change value…" (#61): asks "Replace the value…?" before it writes, Cancel goes back to
/// the field, and the confirm writes the new value to the (in-memory) vault, keeping the name.
#[test]
fn change_value_asks_then_writes_the_vault() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Secrets);
    let id = app.store.lock_or_recover().secrets[0].id;
    app.secrets.selected = Some(id);
    let (name, old) = {
        let s = app.store.lock_or_recover();
        (s.secrets[0].name.clone(), s.vault.get(id).unwrap())
    };
    let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
    frame(
        &ctx,
        &mut app,
        1.1,
        vec![click(named(&nodes, crate::i18n::t("Change value…")))],
        draw,
    );
    assert_eq!(
        app.secrets.dialog.as_ref().and_then(|d| d.change),
        Some(id),
        "the dialog opens for this secret"
    );
    app.secrets.dialog.as_mut().unwrap().value = "new-pass-2".into();
    let nodes = frame(&ctx, &mut app, 1.2, vec![], draw);
    frame(
        &ctx,
        &mut app,
        1.3,
        vec![click(named(&nodes, crate::i18n::t("Save new value")))],
        draw,
    );
    assert!(
        app.secrets.dialog.as_ref().is_some_and(|d| d.confirm),
        "it asks before overwriting"
    );
    assert_eq!(
        app.store.lock_or_recover().vault.get(id).unwrap(),
        old,
        "nothing written yet"
    );
    // Cancel goes back to the field.
    let nodes = frame(&ctx, &mut app, 1.4, vec![], draw);
    assert!(has(&nodes, crate::i18n::t("This can't be undone.")));
    frame(
        &ctx,
        &mut app,
        1.5,
        vec![click(named(&nodes, crate::i18n::t("Cancel")))],
        draw,
    );
    assert!(
        app.secrets
            .dialog
            .as_ref()
            .is_some_and(|d| !d.confirm && d.value == "new-pass-2"),
        "Cancel keeps what was typed"
    );
    // Save, then Replace value.
    let nodes = frame(&ctx, &mut app, 1.6, vec![], draw);
    frame(
        &ctx,
        &mut app,
        1.7,
        vec![click(named(&nodes, crate::i18n::t("Save new value")))],
        draw,
    );
    let nodes = frame(&ctx, &mut app, 1.8, vec![], draw);
    frame(
        &ctx,
        &mut app,
        1.9,
        vec![click(named(&nodes, crate::i18n::t("Replace value")))],
        draw,
    );
    assert!(app.secrets.dialog.is_none(), "the dialog closes");
    let s = app.store.lock_or_recover();
    assert_eq!(s.vault.get(id).unwrap(), "new-pass-2");
    assert_eq!(s.secrets.iter().find(|m| m.id == id).unwrap().name, name);
}

/// Deleting a secret asks in place first (`03-03`); its confirm deletes it from the vault.
#[test]
fn delete_secret_asks_in_place_first() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Secrets);
    let id = app.store.lock_or_recover().secrets[0].id;
    app.secrets.selected = Some(id);
    let label = crate::i18n::t("Delete secret");
    let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
    frame(&ctx, &mut app, 1.1, vec![click(named(&nodes, label))], draw);
    let nodes = frame(&ctx, &mut app, 1.2, vec![], draw);
    assert_eq!(app.secrets.confirm_delete, Some(id), "the first click asks");
    assert!(
        app.store.lock_or_recover().vault.get(id).is_ok(),
        "and deletes nothing"
    );
    assert!(has(
        &nodes,
        crate::i18n::t("Delete this secret? You can't undo this.")
    ));
    let buttons = all_named(&nodes, label);
    assert_eq!(buttons.len(), 2);
    frame(&ctx, &mut app, 1.3, vec![click(buttons[1].0)], draw);
    let s = app.store.lock_or_recover();
    assert!(!s.secrets.iter().any(|m| m.id == id));
    assert!(s.vault.get(id).is_err(), "gone from the vault too");
}

/// Rows are read by the secret's name, as list items; no value ever reaches the tree, not
/// even while one is shown on screen.
#[test]
fn rows_are_named_and_no_value_reaches_a_screen_reader() {
    let ctx = crate::theme::tests::a11y_check::context();
    let mut app = app(&ctx, Tab::Secrets);
    let names: Vec<String> = app
        .store
        .lock_or_recover()
        .secrets
        .iter()
        .map(|m| m.name.clone())
        .collect();
    let nodes = frame(&ctx, &mut app, 1.0, vec![], draw);
    for name in &names {
        let rows: Vec<_> = all_named(&nodes, name)
            .into_iter()
            .filter(|(_, n)| n.role() == egui::accesskit::Role::ListItem)
            .collect();
        assert_eq!(rows.len(), 1, "one row named {name:?}");
    }
    frame(
        &ctx,
        &mut app,
        1.1,
        vec![click(named(&nodes, crate::i18n::t("Show")))],
        draw,
    );
    assert!(app.secrets.revealed.is_some());
    let nodes = frame(&ctx, &mut app, 1.2, vec![], draw);
    let said = spoken(&nodes);
    for v in values(&app) {
        assert!(
            !said.contains(&v),
            "a secret value reached the accessibility tree: {said}"
        );
    }
}

#[test]
fn last_used_is_short() {
    use super::last_used_short;
    assert_eq!(last_used_short(0, 1000), "never");
    assert_eq!(last_used_short(990, 1000), "now");
    assert_eq!(last_used_short(1000 - 600, 1000), "10 min");
    assert_eq!(last_used_short(1_000_000 - 2 * 86_400, 1_000_000), "2 d");
}
