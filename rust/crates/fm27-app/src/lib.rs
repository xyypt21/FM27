//! 纯 Rust 进程：页面、HTTP 和游戏监视。
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`report`] | 组合规则层，算出状态、增长计划、阵容、Buy 和 Sell |
//! | [`state`] | 页面快照、配置、日志和 `fm27.json` 路径 |
//! | [`page`] | 把快照和配置填进内嵌的 `page.html` |
//! | [`http`] | `GET /`、`GET /api/state`、`POST /api/config` |
//! | [`watch`] | 后台连接游戏并刷新快照；M4 再加入月份写入 |
//!
//! 页面和 Pico CSS 在编译时嵌入，不依赖工作目录；`fm27.json` 放在可执行文件旁边。

pub mod http;
pub mod page;
pub mod report;
pub mod state;
pub mod watch;
