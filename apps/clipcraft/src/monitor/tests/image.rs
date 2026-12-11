use super::super::*;
use crate::store::ConfidentialAction;

fn picture(px: u8) -> arboard::ImageData<'static> {
    arboard::ImageData {
        width: 2,
        height: 1,
        bytes: std::borrow::Cow::Owned(vec![px; 8]),
    }
}

/// Security review (L8): a picture its app marked confidential is not written to
/// `images/` unless "Confidential copies" saves them like anything else.
#[test]
fn a_confidential_picture_is_not_saved() {
    let dir = crate::store::tests::test_dir("confidential-picture");
    let mut s = Store::load_from(Some(dir.clone()));
    s.vault = crate::secrets::Vault::memory(Default::default());
    let marks = crate::platform::Marks {
        confidential: true,
        ..Default::default()
    };
    for action in [ConfidentialAction::Temporary, ConfidentialAction::Ignore] {
        s.settings.confidential = action;
        assert!(!note_image_copy(
            &mut s,
            picture(1),
            101,
            &marks,
            None,
            None,
            false
        ));
        assert!(!s.last_copy.saved);
    }
    s.save().unwrap();
    assert!(s.clips.iter().all(|c| !c.is_image()));
    let images = std::fs::read_dir(dir.join("images")).unwrap().count();
    assert_eq!(images, 0, "nothing written to images/");

    // Saved like anything else when asked to, and an unmarked picture always.
    s.settings.confidential = ConfidentialAction::Record;
    assert!(note_image_copy(
        &mut s,
        picture(2),
        102,
        &marks,
        None,
        None,
        false
    ));
    s.settings.confidential = ConfidentialAction::Temporary;
    let plain = crate::platform::Marks::default();
    assert!(note_image_copy(
        &mut s,
        picture(3),
        103,
        &plain,
        None,
        None,
        false
    ));
    assert_eq!(s.clips.iter().filter(|c| c.is_image()).count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}
