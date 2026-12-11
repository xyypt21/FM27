# `players.rs`

球员读取、能力校验和 CA 写入。把一个球员对象地址变成 `Player`：RTTI 类名、姓名、UID、年龄、CA、PA；写回时沿用读取时记下的地址和偏移。本文件是本仓库自己的逻辑，不是上游副本；上游私有代码的副本在 [upstream.rs](crate::upstream)。

## `Player`

```rust,ignore
pub(crate) struct Player {
    pub(crate) name: String,
    pub(crate) uid: u32,
    pub(crate) address: u64,
    pub(crate) kind: Option<u64>,
    pub(crate) age: u16,
    pub(crate) current_ability: u16,
    pub(crate) potential_ability: u16,
}
```

只保留这个工具要显示的字段。位置、合同、挂牌状态等都不读，避免为用不到的数据承担失败风险。除 `kind` 外字段都不是 `Option`：这些信息只要有一项读不出，这名球员就无法可靠显示，`read_player` 直接返回 `Err`。

`address` 是球员对象地址，只在当前进程内有效；`write_player_ability` 用它写回 CA。`kind` 是人员区块偏移：`Some(0)` 是普通球员，`Some(0xF8)` 是球员兼教练。灰人没有能力字段，`read_player` 直接跳过，所以 `Player.kind` 实际总是 `Some`。`age` 的单位是十分之一年，例如 `230` 表示 23.0 岁。Rust 只返回这个整数，`23.0` 这样的显示文本由 Python 命令行自己格式化。

`Player` 同时是读取和桥共用的球员类型，`human::human_team_players` 直接返回它，不再另建一套字段相同的输出结构。它实现了 `serde::Serialize` 和 `serde::Deserialize`：桥的 `players` 直接序列化它，`write_ca` 的 `player` 直接反序列化成它；`kind` 在 JSON 里是数字，`null` 会得到 `None`。

## `read_player`

```rust,ignore
pub(crate) fn read_player(session: &Session, object: u64) -> Result<Option<Player>, String>
```

类名不对、类名读不出、任一字段读不出，都返回 `Err`。灰人返回 `Ok(None)`，由调用方跳过。`read_u16` / `read_u32` / `read_u64` 已经带地址信息，直接 `?` 向上传，不再为每个字段包一层错误文本。

## 按类名取偏移

```rust,ignore
const PLAYER_CLASS: &str = "db::ACTUAL_PLAYER";
const PLAYER_COACH_CLASS: &str = "db::ACTUAL_PLAYER_AND_NON_PLAYER";
const VIRTUAL_PLAYER_CLASS: &str = "db::VIRTUAL_PLAYER";

pub(crate) fn player_shift(session: &Session, object: u64) -> Result<Option<u64>, String>
```

`player_shift` 先读 RTTI 类名，再直接返回人员区块偏移：

- `db::ACTUAL_PLAYER`：普通球员，返回 `Some(0)`；
- `db::ACTUAL_PLAYER_AND_NON_PLAYER`：球员兼教练，返回 `Some(0xF8)`；
- `db::VIRTUAL_PLAYER`：虚拟球员（灰人），返回 `None`；没有真实能力字段。

`read_player` 遇到 `None` 直接返回 `Ok(None)`，所以灰人不会读字段；读出的 `shift` 放进 `Player.kind`，写入时直接复用，不再重新读 RTTI 类名。

类名读不出、或其他类，`player_shift` 返回 `Err`，错误文本带上对象地址和实际类名。名单里出现非球员对象说明名单和读取逻辑不匹配，应当让工具报错，而不是悄悄少人。

类和 layout 一样绑定当前 build，版本变化时要一起核对。`shift` 来自 layout 的 `person_block_shifts = [0x0, 0xF8]`，不是写死的猜测。

## `at`

```rust,ignore
let at = |offset: u64| object + p.at(offset, shift);
```

`PlayerLayout::at` 由上游提供，规则是：只有人员区块及之后的字段才加 `shift`，之前的字段不动。

CA 位于人员区块之前，偏移是 `PlayerLayout::current_ability`，所以对普通球员和球员兼教练是同一个位置；统一给所有字段加 `0xF8` 会把 CA/PA 读错。`at` 按字段位置决定是否加偏移，正是为了避免这一点。

## 姓名

```rust,ignore
let first_name = read_name_entry(process, read_u64(process, at(p.first_name))?)
    .ok_or_else(|| format!("player object {object:#x}: could not read the first name"))?;
let last_name = read_name_entry(process, read_u64(process, at(p.last_name))?)
    .ok_or_else(|| format!("player object {object:#x}: could not read the last name"))?;
```

指针读取失败时直接沿用 `read_u64` 的地址错误；`read_name_entry` 返回 `None` 才补一条读不出名字的错误。两个名字读完后，在返回 `Player` 时用空格连接成 `name`。

## 生日和年龄

```rust,ignore
let date_of_birth = FmDate::from_raw(birth_day, birth_year)
    .ok_or_else(|| format!("player object {object:#x}: the date of birth is empty"))?;
let today = session
    .game_date()
    .ok_or("the in-game date was not found")?;
let age = age_in_tenths(date_of_birth, today)
    .map_err(|error| format!("player {uid}: {error}"))?;
validate_abilities(current_ability, potential_ability)
    .map_err(|error| format!("player {uid}: {error}"))?;
```

`FmDate::from_raw` 返回 `Option`，游戏没设置日期时按错误处理。出生日期不会出现在 `Player` 里，只在这里参与年龄计算。年龄计算、CA/PA 校验和定宽内存读写的细节见 [ability.rs](crate::ability)。

## `write_player_ability`

```rust,ignore
pub(crate) fn write_player_ability(session: &Session, player: &Player, new_ca: u16) -> Result<(), String>
```

用 `Player` 里读到的地址和人员区块偏移定位字段：`player.address` 是对象地址，`player.kind` 是偏移，`None` 表示灰人。写入按顺序做四步：

1. 确认会话有写权限，`new_ca` 在 `1..=200`；
2. 用 `player.kind` 选择人员区块偏移，`None` 表示灰人；
3. 读 PA，`new_ca` 不能高于 PA；
4. 写入后回读，必须等于 `new_ca`。

任一步失败都返回 `Err`，不写入或不做第二次尝试。PA 检查是最后一道保险：即使 Python 的增长规则算错，也不会把 CA 写到 PA 以上。PA 仍在写入前重新读取，不用 `player.potential_ability`，避免预览后 PA 变化。

桥的地址由 Python 保存，写入前 Python 会比较游戏日期和存档计数，跨月或读档会要求重新预览。写入本身不校验 UID、旧 CA，也不再重新读 RTTI 类名；预览和写入在同一次 CLI 流程里，间隔很短。

CA 位于人员区块之前，`p.at` 不会给它加 `shift`，所以普通球员和球员兼教练的 CA 地址规则相同。桥在写入前一定会用 `connect_writable` 建立读写会话，这里实际不会遇到只读会话；`can_write` 检查仍然保留，防止调用顺序被改坏。

## 必要性

上游公开了 `PlayerLayout::at`、`read_name_entry`、`FmDate::from_raw` 这些零件，也公开了 `read_players` / `read_player_details`。但前者要扫完整球员表，后者要先有 `PlayerSummary`；工具只需要球队名单里的单个对象。

这里只做上游没有提供的部分：用 RTTI 类名确认对象类型并选偏移，再按字段定位和读取。类名不对或字段读不出都返回 `Err`。上游如果以后提供不需要全表的公开单球员读取，可以删掉本文件的字段读取，保留 `Player` 作为输出类型。
