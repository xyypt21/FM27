//! 俱乐部对象。
//!
//! 人类经理控制哪些俱乐部、以及关联球队所属的俱乐部由 [`crate::human`] 处理；这里只提供
//! [`Club`]。球队本身的读取在 [`crate::teams`]。

/// 俱乐部：游戏里的组织对象，对应 `db::CLUB`。
///
/// 俱乐部没有球员列表；球员挂在它下面的球队上，见 [`crate::teams::Team`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Club {
    /// 俱乐部对象地址；只在本次进程内有效。
    pub address: u64,
}
