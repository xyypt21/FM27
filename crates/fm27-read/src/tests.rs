//! `lib.rs` 私有逻辑的测试。

use super::duplicate;

#[test]
fn rejects_an_empty_list() {
    assert_eq!(duplicate(&[]), Err("the list is empty".to_owned()));
}

#[test]
fn describes_a_repeated_value_in_hexadecimal() {
    assert_eq!(
        duplicate(&[0x10, 0x20, 0x10]),
        Err("0x10 appears more than once".to_owned())
    );
}

#[test]
fn accepts_unique_values() {
    assert_eq!(duplicate(&[1, 2, 3]), Ok(()));
}
