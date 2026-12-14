//! FM27 的游戏读写层。
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`session`] | [`Game`]：连接进程、读取状态、展开名单、写回 CA |
//! | `ability` | CA/PA 和年龄校验，年龄计算 |
//! | `club` | 定位主控俱乐部、球队列表和关联球队 |
//! | `human` | 合并球队、展开名单、检测重复 |
//! | `players` | 单个球员对象的读取和 CA 写入 |
//! | `memory` | 定宽内存读写 |
//! | `upstream` | 上游 `fmlibre-core` 私有代码的副本 |
//!
//! 这一层只读内存和写 CA，不计算增长规则，也不判断月份。规则在
//! [`fm27_core`]，HTTP 和页面在后续的 `fm27-app`。

mod ability;
mod club;
mod human;
mod memory;
mod players;
mod session;
mod upstream;

pub use session::{Game, WriteResult};

#[cfg(test)]
mod tests;
