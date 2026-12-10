//! `lib.rs` 私有逻辑的测试。

use super::duplicate;

#[test]
fn rejects_an_empty_list() {
    let values: Vec<u32> = Vec::new();
    assert_eq!(duplicate(&values), Err("the list is empty".to_owned()));
}

#[test]
fn describes_addresses_in_hexadecimal() {
    assert_eq!(
        duplicate(&[0x10_u64, 0x20, 0x10]),
        Err("0x10 appears more than once".to_owned())
    );
}

#[test]
fn describes_uids_in_decimal() {
    assert_eq!(
        duplicate(&[7_u32, 8, 7]),
        Err("7 appears more than once".to_owned())
    );
}

#[test]
fn accepts_unique_values() {
    assert_eq!(duplicate(&[1_u32, 2, 3]), Ok(()));
}
