#[test]
fn reads_the_linux_desktops_animation_settings() {
    assert_eq!(super::super::gnome_animations_reduce("false\n"), Some(true));
    assert_eq!(super::super::gnome_animations_reduce("true\n"), Some(false));
    assert_eq!(super::super::gnome_animations_reduce(""), None);
    let kde = "[General]\nAnimationDurationFactor=1\n[KDE]\nLookAndFeelPackage=x\nAnimationDurationFactor=0\n";
    assert_eq!(super::super::kde_animations_reduce(kde), Some(true));
    assert_eq!(
        super::super::kde_animations_reduce("[KDE]\nAnimationDurationFactor=0.5"),
        Some(false)
    );
    assert_eq!(
        super::super::kde_animations_reduce("[General]\nAnimationDurationFactor=0"),
        None
    );
}

/// It answers without panicking wherever the tests run (the answer depends on the machine).
#[test]
fn asking_the_system_is_safe() {
    let _ = super::super::system_reduces_motion();
}
