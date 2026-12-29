//! The tours themselves (docs/specs/tours.md §7.3, §7.4): each tour's steps, what they point
//! at, what they wait for, their setup and Show me, and their words for each system and state.
//!
//! The types are `tours.rs`, the overlay that shows a step is `tour_ui.rs`, and a practice tour
//! runs in practice mode (`practice.rs`), so every setup and Show me here acts on the practice
//! store. The welcome tour (T4), batch A (T7: popup, history, search, pins, temporary), batch B
//! (T8: secrets, snippets, delete, detail, pictures) and batch C (T9: the Real tours, privacy to
//! menu) made the first catalogue; revision 3 added `files`, `ai-tools` and `backups`. One tour per
//! flow of §2. The Real tours run on the person's
//! own app, and the settings ones end with the put-back card (§4.5).
//!
//! Every visible word goes through `t` or `tf` at the call, so `i18n_check` sees it (§7.1).

mod data_care;
mod everyday;
mod keeping;
mod put_back;
mod settings;
mod shared;
mod welcome;

#[cfg(not(feature = "app-store"))]
pub use data_care::UPDATES;
pub use data_care::{BACKUPS, HEALTH, IMPORT_EXPORT, RESET, START_FRESH};
pub use everyday::{HISTORY, PINS, POPUP, SEARCH, TEMPORARY};
pub use keeping::{DELETE, DETAIL, FILES, PICTURES, SECRETS, SNIPPETS};
pub use put_back::put_back_fields;
#[cfg(any(not(feature = "app-store"), test))]
pub use settings::AI_TOOLS;
pub use settings::{APPEARANCE, MENU, ORDER, POPUP_OPTIONS, PRIVACY, SHORTCUTS, TRAY, TYPES};
pub use welcome::WELCOME;

use crate::tours::{Tour, TourId};

#[cfg(test)]
pub(crate) mod tests;

/// Every tour of the catalogue, in the §2.1 rank.
pub static TOURS: [&Tour; if cfg!(feature = "app-store") { 25 } else { 27 }] = [
    &WELCOME,
    &POPUP,
    &HISTORY,
    &SEARCH,
    &PINS,
    &TEMPORARY,
    &SECRETS,
    &SNIPPETS,
    &DELETE,
    &DETAIL,
    &PICTURES,
    &FILES,
    &PRIVACY,
    #[cfg(not(feature = "app-store"))]
    &AI_TOOLS,
    &APPEARANCE,
    &SHORTCUTS,
    &TRAY,
    &IMPORT_EXPORT,
    &BACKUPS,
    &POPUP_OPTIONS,
    #[cfg(not(feature = "app-store"))]
    &UPDATES,
    &HEALTH,
    &RESET,
    &START_FRESH,
    &TYPES,
    &ORDER,
    &MENU,
];

/// Every tour the app can offer or open, in the §2.1 rank: the catalogue's and, in tests, the
/// ones a test added (`tests::add_test_tour`), which stand in for a catalogue tour of the
/// same key.
pub fn tours() -> Vec<&'static Tour> {
    #[allow(unused_mut, reason = "tests add their own tours")]
    let mut all: Vec<&'static Tour> = Vec::new();
    #[cfg(test)]
    tests::EXTRA.with(|e| all.extend(e.borrow().iter().copied()));
    for t in TOURS {
        if !all.iter().any(|a| a.id == t.id) {
            all.push(t);
        }
    }
    let rank = |t: &&Tour| TourId::ALL.iter().position(|id| *id == t.id);
    all.sort_by_key(rank);
    all
}

/// The tour `id`, if the catalogue has it (yet: T7–T9 add most of them).
pub fn find(id: TourId) -> Option<&'static Tour> {
    tours().into_iter().find(|t| t.id == id)
}
