use super::super::*;
use std::time::Instant;

fn inputs() -> Inputs {
    Inputs {
        paused: false,
        save_images: true,
        save_files: true,
        keep_formatting: true,
        last_seen: 7,
    }
}

/// A gate that has completed a read at `generation`, `t0` being that moment.
fn read_at(generation: Option<u64>, t0: Instant) -> Gate {
    let mut g = Gate::default();
    g.record(generation, inputs(), t0, true);
    g
}

#[test]
fn an_unchanged_counter_skips_the_read() {
    let t0 = Instant::now();
    let g = read_at(Some(41), t0);
    assert!(g.can_skip(Some(41), &inputs(), t0 + Duration::from_millis(500)));
}

#[test]
fn a_changed_counter_reads_again_in_either_direction() {
    let t0 = Instant::now();
    let g = read_at(Some(41), t0);
    let later = t0 + Duration::from_millis(500);
    assert!(!g.can_skip(Some(42), &inputs(), later));
    // A counter that wrapped to a lower number is a change as well.
    assert!(!g.can_skip(Some(0), &inputs(), later));
    let g = read_at(Some(u64::from(u32::MAX)), t0);
    assert!(!g.can_skip(Some(0), &inputs(), later));
}

#[test]
fn nothing_is_skipped_before_a_read_or_without_a_counter() {
    let t0 = Instant::now();
    assert!(!Gate::default().can_skip(Some(1), &inputs(), t0));
    // Linux: no counter, so every pass reads, as before.
    let g = read_at(None, t0);
    assert!(!g.can_skip(None, &inputs(), t0));
    let g = read_at(Some(1), t0);
    assert!(!g.can_skip(None, &inputs(), t0));
}

#[test]
fn a_failed_read_is_tried_again_with_the_same_counter() {
    let t0 = Instant::now();
    let mut g = read_at(Some(5), t0);
    g.record(Some(6), inputs(), t0, false);
    assert!(!g.can_skip(Some(6), &inputs(), t0));
}

#[test]
fn a_change_in_what_the_pass_depends_on_reads_again() {
    let t0 = Instant::now();
    let g = read_at(Some(5), t0);
    let same = inputs();
    for changed in [
        Inputs {
            paused: true,
            ..same
        },
        Inputs {
            save_images: false,
            ..same
        },
        Inputs {
            save_files: false,
            ..same
        },
        Inputs {
            keep_formatting: false,
            ..same
        },
        // "Clear history", an expired secret and the like reset the seen hash.
        Inputs {
            last_seen: 0,
            ..same
        },
    ] {
        assert!(!g.can_skip(Some(5), &changed, t0), "{changed:?}");
    }
}

#[test]
fn the_counter_is_trusted_only_for_a_while() {
    let t0 = Instant::now();
    let g = read_at(Some(5), t0);
    assert!(g.can_skip(
        Some(5),
        &inputs(),
        t0 + COUNTER_TRUST - Duration::from_secs(1)
    ));
    assert!(!g.can_skip(Some(5), &inputs(), t0 + COUNTER_TRUST));
}

/// A watcher loop against a clipboard that changes: every copy is read, however many idle
/// passes lie between, and idle passes after a read cost none.
#[test]
fn every_copy_is_read_and_idle_passes_are_not() {
    let t0 = Instant::now();
    let mut gate = Gate::default();
    let mut reads = 0;
    let mut seen = Vec::new();
    // (counter, what is on the clipboard); the counter repeats while nothing is copied.
    let script = [
        (10, "a"),
        (10, "a"),
        (10, "a"),
        (11, "b"),
        (11, "b"),
        (12, "c"),
        (0, "d"),
    ];
    for (i, (counter, content)) in script.into_iter().enumerate() {
        let now = t0 + Duration::from_millis(500 * i as u64);
        if gate.can_skip(Some(counter), &inputs(), now) {
            continue;
        }
        reads += 1;
        if seen.last() != Some(&content) {
            seen.push(content);
        }
        gate.record(Some(counter), inputs(), now, true);
    }
    assert_eq!(seen, ["a", "b", "c", "d"]);
    assert_eq!(reads, 4);
}
