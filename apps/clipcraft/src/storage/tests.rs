use super::*;
use crate::store::Store;

const DAY: u64 = 86_400;

/// A store with old and new text, old and new pictures, and a pinned, a hidden and a
/// secret-like item of every kind among them.
fn store() -> (Store, u64) {
    let now = 1_800_000_000;
    let mut s = Store::empty(None);
    s.settings.max_history = 1000;
    s.settings.save_images = true;
    for i in 0..6u64 {
        s.add_text(format!("note number {i} {}", "x".repeat(i as usize * 100)));
    }
    for i in 0..4usize {
        s.add_image(8 + i, 8, vec![i as u8; (8 + i) * 8 * 4], 900 + i as u64);
    }
    // Spread over time: oldest first in id order.
    let ids: Vec<u64> = s.clips.iter().rev().map(|c| c.id).collect();
    for (n, id) in ids.iter().enumerate() {
        let c = s.clips.iter_mut().find(|c| c.id == *id).unwrap();
        c.created = now - (ids.len() - n) as u64 * 10 * DAY;
    }
    (s, now)
}

fn rule(kind: Kind, limit: Limit) -> Rule {
    Rule { kind, limit }
}

#[test]
fn a_plan_has_only_plain_items_of_the_kind() {
    let (mut s, now) = store();
    // Pin the oldest text and the oldest picture; hide one text.
    let oldest_text = s
        .clips
        .iter()
        .rev()
        .find(|c| c.text().is_some())
        .unwrap()
        .id;
    let oldest_pic = s.clips.iter().rev().find(|c| c.is_image()).unwrap().id;
    let hidden = s
        .clips
        .iter()
        .rev()
        .filter(|c| c.text().is_some())
        .nth(1)
        .unwrap()
        .id;
    for c in &mut s.clips {
        if c.id == oldest_text || c.id == oldest_pic {
            c.pinned = true;
        }
        if c.id == hidden {
            c.sensitive = Some(crate::store::Sensitive::Manual);
        }
    }
    let all_old = Limit::OlderThanDays(1);
    let text = s.cleanup_plan(rule(Kind::Text, all_old), now);
    assert_eq!(
        text.ids.len(),
        4,
        "six texts, less one pinned and one hidden"
    );
    assert!(!text.ids.contains(&oldest_text) && !text.ids.contains(&hidden));
    assert!(
        text.ids
            .iter()
            .all(|id| s.clips.iter().any(|c| c.id == *id && c.text().is_some()))
    );
    let pics = s.cleanup_plan(rule(Kind::Pictures, all_old), now);
    assert_eq!(pics.ids.len(), 3, "four pictures, less the pinned one");
    assert!(!pics.ids.contains(&oldest_pic));
    assert!(text.oldest <= text.newest && pics.bytes > 0 && pics.undoable);
}

#[test]
fn the_age_and_the_size_pick_what_they_say() {
    let (s, now) = store();
    // Items are 10 days apart, ten of them: the oldest is 100 days old.
    let by_age = |d| s.cleanup_plan(rule(Kind::Text, Limit::OlderThanDays(d)), now);
    assert_eq!(by_age(0).ids.len(), 0, "0 days is off, never everything");
    assert!(by_age(10_000).ids.is_empty());
    assert!(by_age(75).ids.len() < by_age(5).ids.len());
    // Texts 0..5 are 20 + 100 * i bytes: over 250 bytes are those with i >= 3.
    let big = s.cleanup_plan(rule(Kind::Text, Limit::LargerThan(250)), now);
    assert_eq!(big.ids.len(), 3);
    assert!(big.bytes > 3 * 250);
    // Nothing of the other kind is ever in it.
    assert!(
        big.ids
            .iter()
            .all(|id| s.clips.iter().any(|c| c.id == *id && c.text().is_some()))
    );
}

/// What the preview says is what is removed, and what stays is exactly the rest.
#[test]
fn the_preview_is_what_is_applied() {
    for (kind, limit) in [
        (Kind::Text, Limit::OlderThanDays(35)),
        (Kind::Text, Limit::LargerThan(150)),
        (Kind::Pictures, Limit::OlderThanDays(5)),
        (Kind::Pictures, Limit::LargerThan(1)),
    ] {
        let (mut s, now) = store();
        let before: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
        let plan = s.cleanup_plan(rule(kind, limit), now);
        assert!(!plan.ids.is_empty(), "{kind:?} {limit:?}");
        assert_eq!(s.cleanup_plan(rule(kind, limit), now), plan, "stable");
        let n = s.apply_cleanup(&plan.ids);
        assert_eq!(n, plan.ids.len());
        let after: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
        let gone: Vec<u64> = before
            .iter()
            .copied()
            .filter(|i| !after.contains(i))
            .collect();
        assert_eq!(gone, plan.ids, "{kind:?} {limit:?}: exactly the plan went");
        assert_eq!(s.pending_scrub(), crate::db::Scrub::Vacuum);
        assert!(
            s.cleanup_plan(rule(kind, limit), now).ids.is_empty(),
            "nothing is left for the same rule"
        );
    }
}

/// Whatever ids it is handed, a clean-up never removes a pinned, hidden or unknown item.
#[test]
fn pinned_items_are_never_removed() {
    let (mut s, now) = store();
    let everything: Vec<u64> = s.clips.iter().map(|c| c.id).collect();
    let pinned = s.clips[2].id;
    let hidden = s.clips[3].id;
    for c in &mut s.clips {
        if c.id == pinned {
            c.pinned = true;
        }
        if c.id == hidden {
            c.sensitive = Some(crate::store::Sensitive::Manual);
        }
    }
    // The plan was made before the pin: applying it later still keeps the pinned item.
    let n = s.apply_cleanup(&everything);
    assert_eq!(n, everything.len() - 2);
    assert!(s.clips.iter().any(|c| c.id == pinned));
    assert!(s.clips.iter().any(|c| c.id == hidden));
    assert_eq!(s.apply_cleanup(&[999_999]), 0);
    let again = s.cleanup_plan(rule(Kind::Text, Limit::OlderThanDays(1)), now);
    assert!(!again.ids.contains(&pinned) && !again.ids.contains(&hidden));
}

#[test]
fn a_big_removal_of_pictures_is_not_undoable() {
    let (mut s, now) = store();
    let before = s.cleanup_plan(rule(Kind::Pictures, Limit::OlderThanDays(1)), now);
    assert!(before.undoable);
    let c = s.clips.iter_mut().find(|c| c.is_image()).unwrap();
    c.data = ClipData::Image {
        width: 10_000,
        height: 10_000,
    };
    let big = s.cleanup_plan(rule(Kind::Pictures, Limit::OlderThanDays(1)), now);
    assert!(!big.undoable, "400 MB decoded is more than an Undo keeps");
}

#[test]
fn sizes_are_measured_from_the_files() {
    let dir = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-tmp"))
        .join(format!("sizes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("images")).unwrap();
    std::fs::create_dir_all(dir.join("snippets/work")).unwrap();
    std::fs::write(dir.join("history.db"), vec![0; 1000]).unwrap();
    std::fs::write(dir.join("history.db-wal"), vec![0; 500]).unwrap();
    std::fs::write(dir.join("images/1.png"), vec![0; 300]).unwrap();
    std::fs::write(dir.join("images/2.png"), vec![0; 200]).unwrap();
    std::fs::write(dir.join("snippets/work/a.md"), vec![0; 40]).unwrap();
    let m = measure(&dir, 400);
    assert_eq!(
        m,
        Sizes {
            database: 1500,
            index: 400,
            pictures: 500,
            picture_files: 2,
            snippets: 40
        }
    );
    assert_eq!(measure(&dir.join("nothing"), 0), Sizes::default());
    let _ = std::fs::remove_dir_all(&dir);
}
