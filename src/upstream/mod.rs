//! 上游留在 crate 内部、这里必须重写的实现。
//!
//! 这些代码与上游 `fmlibre-core` 的私有实现同名或功能重合：上游标成 `pub(crate)`，
//! 下游调不到，只能按公开的 layout 和 RTTI 重写需要的那一小部分。
//!
//! 只放“与上游私有实现对应”的代码；俱乐部指针链、球队名单整理这类本仓库自己的组合
//! 逻辑留在上一级。差异、维护检查和去留见 `mod.md`。

pub(crate) mod players;
pub(crate) mod pointer_list;
