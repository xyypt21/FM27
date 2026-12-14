# 代码检查清单

按依赖顺序从规则层读到页面层，每个文件只看它依赖的代码。勾选框可以直接在 PR 或本地阅读时使用。

路径都相对仓库根目录。

## 0. 准备

- [x] `git status` 干净，或在已知分支上
- [x] `cargo fmt --all -- --check`
- [x] `cargo clippy --workspace --all-targets -- -D warnings`
- [x] `cargo test --workspace`
- [x] 先读 `src/lib.rs` 的模块分层说明

只想看本次改动时，先看 diff：

```powershell
git log --oneline main..rust-only
git diff main...rust-only --stat
```

## 1. 规则层

### `src/model/`

- [ ] `Player.age_tenths` 是十分之一年，`format::age_text` 只做整除和小数位
- [ ] `Player.address` / `kind` 是公开字段，只有游戏层读写
- [ ] `Status` 只有 `date` 和 `loads` 两个公开字段，日期直接用上游 `FmDate`，显示走 `format::date_text`
- [ ] `Player.loan` 只用 `"in"` / `"out"` / `None`，没有第三种值
- [ ] `Player::new` 在构造时校验年龄 `1.0..=100.0`、CA/PA `1..=200` 和 CA ≤ PA；越界测试直接写结构体字面量
- [ ] `Player` 的年龄和能力是非负 `u16`，`Status` 的日期是 `Option<FmDate>`
- [ ] `src/model/` 的字段全部公开，直接构造和读取；`Player` 保留 `new`、`check`、`forecast`、`rated` 等行为方法
- [ ] 增长公式在 `Player::forecast` / `Player::rated` 里，`growth::forecast` / `growth::rate` 只是兼容入口
- [ ] `LineupRow`、`BuyRow`、`SellRow` 和 `Report` 只保存数据，计算在 `lineup.rs` / `report.rs`

### `src/format.rs`

- [ ] 只放不依赖游戏状态的纯格式化：`date_text(FmDate)` 和 `age_text(u16)`
- [ ] 输出和迁移前一致：日期 `YYYY-MM-DD`，年龄一位小数

### `src/rules/config.rs`

- [ ] 默认值：`delta = 1`，年龄 `(24, 22, 20, 18)`，阵型总和 11
- [ ] `POSITIONS` 顺序固定为 15 个位置，输出顺序不随输入变化
- [ ] `Formation::from_pairs` 拒绝未知位置、重复位置、负数和总和不是 11
- [ ] `Config::from_json` 在 `formation` 缺失或 `null` 时用默认阵型
- [ ] 年龄必须满足 `seventy <= eighty <= ninety <= growth`
- [ ] `Config::load` 在文件缺失或内容损坏时回退默认值
- [ ] `Config::save` 输出缩进 2 空格，末尾有换行

### `src/rules/growth.rs`

- [ ] 年龄边界严格小于：`< 70`、`< 80`、`< 90`、`< growth`，`>= growth` 不修改
- [ ] 月份公式是 `(growth_age * 10 - age) * 12 / 10`
- [ ] EPA 最多向前看 3 年（36 个月）
- [ ] `ceiling = min(PA * 百分比, EPA)`
- [ ] `expected_ca` 不超过 `ceiling`，且不低于当前 CA
- [ ] `plan` 只保留 `new_ca > current_ability` 的条目，且不越过 `ceiling`

### `src/rules/lineup.rs`

- [ ] 空位数量：GK 固定 2，其余 `2 * 人数 + 2`，人数为 0 的位置跳过
- [ ] 候选排除租出球员
- [ ] 排序：ECA 降序 → EPA 降序 → 姓名升序
- [ ] 每个位置先取前 `空位数 - 1` 个，最后 1 格给剩余球员里 EPA 最高的外卡
- [ ] 候选不足时空位不补空行
- [ ] Buy 阈值：EPA 升序后取 `len * 20 / 100` 处的值
- [ ] 只累计 `EPA < 阈值` 的行，分数为 `阈值 - EPA`，0 分位置不显示
- [ ] Sell 条件：不在阵容表，且 `age >= growth_age`，或 `age >= ninety_age` 且 `EPA < Buy 阈值`
- [ ] Sell 跳过租出球员，按年龄降序、同年龄按姓名

### `src/rules/monitor.rs`

- [ ] `is_loaded` 要求年、月、存档计数都存在
- [ ] 月份差 `0` / `1` 正常，大于 `1` 返回 `Jump`，小于 `0` 返回 `Back`
- [ ] `load_changed` 只在两次都已读档且 `loads` 不同时返回 `true`

## 2. 游戏层

### `src/game/session.rs`

- [ ] `connect` 只读，`connect_writable` 才申请写权限
- [ ] `status` 把日期格式化成 `YYYY-MM-DD`，存档计数转换失败时按 `None`
- [ ] `players` 每名球员按 UID 只出现一次
- [ ] `write_ca` 单条失败不影响其他条目，顺序和输入一致

### `src/game/human.rs`、`src/game/club.rs`

- [ ] 只沿游戏自己的指针定位俱乐部、球队和球员，不扫描总表
- [ ] 训练经理 → 主控俱乐部 → 球队列表 → 关联球队的链路完整
- [ ] 重复球队或球员会被检测到并报错

### `src/game/players.rs`、`src/game/ability.rs`

- [ ] CA、PA、单次增量都在 `1..=200`，且 CA 不高于 PA
- [ ] 年龄在 `1.0..=100.0`，不足一年按 365 天折算
- [ ] 写入前复查 UID 和旧 CA，写入后再回读确认

### `src/game/memory.rs`、`src/game/upstream.rs`

- [ ] 定宽读写的长度和地址检查完整
- [ ] `upstream.rs` 只有上游代码，没有混入本地规则

## 3. 应用层

### `src/main.rs`

- [ ] 单实例锁在绑定端口之前获取，第二个实例直接退出
- [ ] 配置文件固定在 exe 同目录的 `fm27.json`
- [ ] 端口只绑定 `127.0.0.1:8765`

### `src/app/watch.rs`、`src/app/controller.rs`

- [ ] 每 10 秒轮询一次
- [ ] 状态机顺序：等待 → 建立基线 → 换档 → 月份
- [ ] 跳月或日期倒退时清空基线，下一轮重建
- [ ] 只有正好前进一个月才写入
- [ ] 写入失败记录 `watch error` 后以非零码退出
- [ ] 连接或读取失败只记录一次，下一轮自动重试

### `src/app/report.rs`、`src/web/state.rs`

- [ ] 组合顺序是 `rate` → `build` → `buy` → `sell` → `plan`
- [ ] `/api/state` 字段和 `golden.json` 快照一致
- [ ] 日志最多保留 200 行
- [ ] 快照和配置的读写都使用同一把锁

### `src/web/page.rs`、`src/web/http.rs`

- [ ] `$name` 占位符只替换已知名字，值先做 HTML 转义
- [ ] `GET /`、`GET /api/state`、`POST /api/config` 与其他方法返回正确状态码
- [ ] 配置保存失败会返回用于页面显示的 `error` 字段
- [ ] 监听地址和端口没有对外暴露

## 4. 页面与测试

### `assets/page.html`

- [ ] 表单字段和 `/api/config` 的键一致
- [ ] 修改后自动保存，预览自动刷新
- [ ] 预览按年龄从小到大排序
- [ ] 页面没有外部资源，离线可用

### 测试

- [ ] `tests/rules.rs` 覆盖年龄边界、Buy/Sell、阵型和配置
- [ ] `tests/golden.rs` 逐字段对比旧实现结果
- [ ] `tests/controller.rs` 覆盖等待、基线、换档、跳月和倒退
- [ ] `tests/http.rs` 覆盖三个路由和错误请求
- [ ] `tests/page.rs` 覆盖转义和空快照
- [ ] `tests/snapshot.rs` 覆盖 `/api/state` 快照

## 5. 构建与发布

- [ ] 根 `Cargo.toml` 的二进制名是 `fm27`
- [ ] 根 `Cargo.toml` 的 release profile 是 `opt-level = 3`、LTO、单 codegen unit、`panic = "abort"`、`strip`
- [ ] `.github/workflows/ci.yml` 跑 fmt、clippy 和测试
- [ ] `.github/workflows/release.yml` 先检查标签与 `Cargo.toml` 版本一致
- [ ] release 检查 `dist/fm27.exe` 不超过 2 MiB
- [ ] 发布 job 等待 CI 通过，然后创建草稿 Release

## 6. 快速复查

时间有限时，优先看这 8 项：

1. `growth.rs` 的年龄边界和月份公式
2. `lineup.rs` 的 Buy 阈值、Sell 条件和外卡
3. `config.rs` 的校验与默认值
4. `controller.rs` 的状态机顺序
5. `watch.rs` 的写入失败处理
6. `players.rs` 的 CA 写入范围
7. `http.rs` 是否只监听本机
8. `page.html` 和 `/api/config` 的字段对应

## 7. 结论

记录发现的问题和建议：

| 位置 | 级别 | 说明 | 状态 |
| ---- | ---- | ---- | ---- |
|      |      |      |      |
