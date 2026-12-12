use super::super::*;

/// A clipboard whose copy changes while the formatting is being read.
struct Fake {
    gen_now: Option<u64>,
    /// The counter a copy leaves when it lands during the read.
    lands: Option<u64>,
    rich: Option<Rich>,
}

impl Board for Fake {
    fn generation(&self) -> Option<u64> {
        self.gen_now
    }
    fn read_rich(&mut self) -> Option<Rich> {
        if let Some(g) = self.lands.take() {
            self.gen_now = Some(g);
        }
        self.rich.clone()
    }
}

fn rich() -> Option<Rich> {
    Rich::new(Some("<b>old</b>".into()), None)
}

/// Formatting read after another copy landed is not stored with the text read before it.
#[test]
fn formatting_is_dropped_when_the_clipboard_moved() {
    let mut b = Fake {
        gen_now: Some(7),
        lands: Some(8),
        rich: rich(),
    };
    assert_eq!(read_if_unchanged(&mut b, Some(7)), None);
}

/// The same copy keeps its formatting; a system with no counter cannot tell, and keeps it.
#[test]
fn formatting_is_kept_when_the_clipboard_did_not_move() {
    let mut b = Fake {
        gen_now: Some(7),
        lands: None,
        rich: rich(),
    };
    assert_eq!(read_if_unchanged(&mut b, Some(7)), rich());
    let mut b = Fake {
        gen_now: None,
        lands: None,
        rich: rich(),
    };
    assert_eq!(read_if_unchanged(&mut b, None), rich());
}
