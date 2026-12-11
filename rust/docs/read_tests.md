# `read_tests.rs`

读取与写入公共逻辑的测试，对应 `session.rs`、`ability.rs`、`players.rs` 和 `human.rs`。这些测试只使用纯函数，不连接游戏，主要覆盖重复检测、年龄计算和 CA/PA 校验。

## 辅助函数

```rust
fn date(year: u16, month: u8, day: u8) -> FmDate
```

构造上游的 `FmDate`，用于年龄计算测试。

## 重复检测

`duplicate` 的三个用例：

- `rejects_an_empty_list`：空列表返回 `the list is empty`；
- `describes_a_repeated_value_in_hexadecimal`：重复值用十六进制写进错误文本；
- `accepts_unique_values`：全部唯一时返回 `Ok(())`。

俱乐部地址、球队地址和球员 UID 都依赖这套检测，所以错误文本也固定下来。

## 年龄计算

### `counts_fractional_years_to_one_decimal`

检查整岁和不足一年的部分：

- 生日当天正好 23.0 岁；
- 半年前出生是 23.4 岁；
- 差一天满 23 岁时是 22.9 岁，不会错误进位。

### `truncates_to_one_decimal`

检查小数部分按 365 天折算并截断，不四舍五入：

- 1 天和 36 天都还是 `.0`；
- 37 天开始进入 `.1`。

### `uses_365_days_per_year`

跨多年时仍按每年 365 天累计，闰年不额外加一天。

### `accepts_ages_from_one_to_one_hundred`

检查年龄边界：

- 1.0 岁通过；
- 0.9 岁报错；
- 100.0 岁通过；
- 101.0 岁报错；
- 出生日期晚于游戏日期报错。

### `clamps_february_29_in_non_leap_years`

2 月 29 日出生的人在非闰年按 2 月 28 日计算生日，不会构造不存在的日期。

## 能力校验

`accepts_abilities_from_one_to_two_hundred` 检查 `validate_abilities`：

- CA 和 PA 都必须在 `1..=200`；
- `0` 和 `201` 都报错；
- CA 高于 PA 时报错。

这些测试覆盖 `players.rs` 的两条纯逻辑，实际读取和写入仍需要游戏验证。
