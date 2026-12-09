# fm27-month-ca

持续监视 Football Manager 27 的游戏日期，每次月份推进时给人类经理执教球队的年轻球员增加 CA。

在仓库根目录运行：

```text
cargo run -p fm27-month-ca
```

默认写死每 10 秒检查一次：

```text
watching from 2026-07
2026-08: month advanced; added up to 1 CA to 53 players
save loaded; baseline reset to 2026-06
```

带 `--preview` 时只读一次名单、打印会改哪些球员、加到多少，不写入，然后退出。`--preview` 可以放在参数的任意位置：

```text
cargo run -p fm27-month-ca -- --preview
cargo run -p fm27-month-ca -- --delta=2 --growth-age=23 --ninety-age=21 --eighty-age=19 --seventy-age=17 --preview
```

不带 `--preview` 时进入持续监视，每 10 秒检查一次，月份推进才写入。

## 参数

```text
fm27-month-ca [--preview] [--delta=N] [--growth-age=N] [--ninety-age=N] [--eighty-age=N] [--seventy-age=N]
```

- `--preview`：只算出会改哪些球员、改到多少，打印表格后退出，不写入游戏内存；可放在任意参数位置；
- 轮询间隔固定为 10 秒，不能改；
- `--delta=N`：每推进一个月的 CA 增量，默认 `1`，必须是 `1..=200` 的整数；
- `--growth-age=N`、`--ninety-age=N`、`--eighty-age=N`、`--seventy-age=N`：四个年龄档位，默认 `24 22 20 18`；每个年龄必须在 `1..=100` 内，并且依次不小于下一个档位；
- 每个选项都可以用 `=` 连接值，如 `--delta=2`，也可以用空格，如 `--delta 2`。

不传参数时等价于：

```text
cargo run -p fm27-month-ca
```

等价于显式传入默认值：

```text
cargo run -p fm27-month-ca -- --delta=1 --growth-age=24 --ninety-age=22 --eighty-age=20 --seventy-age=18
```

示例：

```text
cargo run -p fm27-month-ca -- --delta=2 --growth-age=23 --ninety-age=21 --eighty-age=19 --seventy-age=17
cargo run -p fm27-month-ca -- --preview
cargo run -p fm27-month-ca -- --delta=2 --preview
```

## 月份规则

- 第一次成功读到日期时，只记录当前月份，不修改球员；
- 月份向前推进一个月时，调用 `boost_human_team_abilities`，增量是 `delta` 的值；
- 月份没变时什么也不做；
- 日期倒退，或一次前进超过一个月，工具直接报错退出，不会修改球员；
- 加 CA 失败时工具直接报错退出，不重试，避免同一月份里已经加过的球员被重复加一次；
- CA 仍然受年龄档位和 PA 比例限制，已经到上限的球员不会被调低。

## 读档检测

工具把游戏日期和游戏自己的存档计数一起读取。存档计数只要发生变化，就判定为读了存档或游戏重启，只重置月份基线，不补加 CA。

打开读写会话准备加 CA 时，会再读一次日期和存档计数；如果和刚才的观察不一致（例如中间读了档），这次不加 CA，下一轮重新建立基线。

如果存档计数读不到，就无法识别读档；日期倒退时会直接报错，不会补加。

读档后从新存档的当前月份重新开始，等到月份再次推进时才加 CA。

日期倒退或一次跳过一个月，通常是读档没有被存档计数识别到，或者游戏日期异常；这时工具会报错退出，重新启动后会以当前月份作为新基线。

## 实现说明

轮询使用只读会话，只有真正需要写 CA 时才用读写会话打开游戏，所以等待月份变化时不会一直持有写权限。

每次检查都重新连接游戏，不缓存对象地址，因此游戏重启或读档后不需要额外刷新。

## 限制

- 只在 Windows 上构建；游戏必须先加载存档。
- 工具自身不保存状态，关闭后重新启动会以当前月份作为新基线，不会补加关闭期间错过的月份。
- 只改游戏内存，不会碰存档文件；游戏重新读档或重算能力时，改动可能被覆盖。
- 读不到存档计数时无法识别读档；日期倒退会被当作错误，工具退出。
