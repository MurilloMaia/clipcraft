#[test]
fn picker_list_fits_the_window() {
    assert_eq!(super::picker_list_height(900.0), 340.0);
    assert_eq!(super::picker_list_height(480.0), 230.0);
    assert_eq!(super::picker_list_height(300.0), 120.0);
}
