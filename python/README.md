# FM27 Python 网页端

Python 端负责增长规则、月份监视和写入调度。Rust 只负责读取名单和写回 CA。

```text
Python 网页端
  ├─ growth.py       年龄档、EPA/ECA、rate 和计划
  ├─ lineup.py       按 ECA 排的阵容表、Buy 顺序和 Sell 候选
  ├─ monitor.py      月份和读档判断
  │  subprocess + 一行 JSON
  ▼
rust/target/debug/fm27-bridge.exe
  │
  ▼
游戏内存
```

## 先构建桥

在 `rust/` 目录：

```text
cargo build
```

打包后的 exe 只用内嵌的 `fm27-bridge.exe`，不查找程序同目录；从源码运行时使用仓库的 `rust/target/debug/fm27-bridge.exe`。

## 启动

在 `python/` 目录下运行：

```text
python -m fm27.main
```

`fm27/main.py` 会先启动服务，再用默认浏览器打开 `http://127.0.0.1:8765`；打包后的 exe 双击同样走这里。只想启动服务、不打开浏览器：

```text
python -m fm27
python -m fm27.web
```

网页端是唯一的入口：后台每 10 秒检查一次月份，月份前进时自动写入；页面显示当前日期、存档计数、Buy 补强顺序、Sell 出售候选、增长预览、阵容表和日志。预览列出按当前参数会增长（尚未达到上限）的球员，包括位置和能力，只读，不写入。阵容表把全部球员按 ECA 排进各位置的候选空位，只显示 ECA 和 EPA，也只读。按 `Ctrl+C` 停止。

同一时间只能有一个桥进程，限制在 Rust 端。第二个实例的第一条命令会收到 `another fm27 process is already using the bridge`，先停掉前一个即可。网页端的端口也不允许复用；重复双击 exe 时，第二个窗口会因端口被占用启动失败并停在控制台，浏览器仍打开第一个实例的页面。

需要 Python 3.10 以上；只使用标准库，不需要安装第三方包。

## 打包 exe

在 `python/` 目录运行：

```text
powershell -ExecutionPolicy Bypass -File build.ps1
```

脚本先执行 `cargo build --release`，再用 PyInstaller 把 `fm27/main.py` 和 `fm27-bridge.exe` 打成一个文件，输出 `python/dist/fm27.exe`；最后用 pdoc 把 API 文档重新生成到 `python/docs/`。双击即可运行，目标机器不需要安装 Python 或 Rust。

为控制体积，构建时做了两件事：Rust 桥的 release 档开启 LTO、`opt-level = "z"`、`panic = "abort"` 和 `strip`；PyInstaller 用 `--optimize 2`，并排除运行时不用的标准库模块（`hashlib`、`decimal`、`bz2`、`lzma`、`compression.zstd`、`unittest`、`doctest`、`pydoc`、`tkinter`、`sqlite3`、`xml`）。`unicodedata` 和 `ssl` 不能排除：`socket.getfqdn()` 和 `http.client` 在启动时就会用到它们。

exe 保留控制台窗口：日志同时显示在终端和网页里，关闭窗口或按 `Ctrl+C` 停止。构建时需要 PyInstaller 和 pdoc：

```text
pip install pyinstaller pdoc
```

## 增长规则

规则在 `python/fm27/growth.py`，细节见该文件的模块 docstring。网页端 `Settings` 区域可以修改 `CA / month`、四个年龄和阵型人数，改动后自动保存；`Preview` 区域每 10 秒刷新一次，按年龄从小到大列出按当前参数会增长的球员、位置和写入后的 CA。`Lineup` 区域按 ECA 列出每个位置的候选，并显示 ECA 和 EPA。

每个球员的年龄档上限先按年龄取 PA 的比例，再和预期 PA（EPA）取小：

```text
剩余月数   = min(到 growth_age 的月数, 36)
EPA        = min(PA, CA + Delta * 剩余月数)
年龄档上限 = 年龄档比例 * PA
上限       = min(年龄档上限, EPA)
```

剩余时间超过 3 年时只按 3 年算，因为更远的 PA 在短时间内兑现不了。到达 `growth_age` 时没有剩余时间，EPA 等于当前 CA。预览里的 `Ceiling` 是实际生效的上限，`EPA` 是按当前速度能走到的终点。

`ECA` 表示一年后的预期 CA：剩余至少 12 个月时取 `CA + 12 * Delta`，不足一年时按实际剩余月数计算，再用 `Ceiling` 封顶。它只用于展示，不影响写入。

## 阵容表

阵型是位置到人数的映射，所有人数相加必须等于 11；默认是 3 DC、1 DL、1 DR、2 MC、1 AML、1 AMR、1 ST、1 GK。位置顺序直接沿用默认阵型，页面表单按这个顺序排列；`fm27.json` 里缺少的位置按 0 处理。每个位置最多列出 `2 * 人数 + 2` 个候选，门将固定 2 个；人数为 0 的位置不显示。

候选来自全部球员，包括不再增长的球员，但去掉租出的球员，按 ECA 从高到低排列，同 ECA 再按 EPA 从高到低。每个位置留最后一个空位给 EPA 外卡：先用 ECA 填前面的空位，再选该位置剩余球员里 EPA 最高的一个，已经选过的不重复，所以低 ECA、高 EPA 的球员也能出现。同一球员可以同时出现在多个位置，只要他能踢这个位置。候选不足时不补空行，不借用其他位置的球员。

`Buy` 从阵容表计算补强顺序。阈值取全部阵容行 EPA 最低的约 20%：把 EPA 从小到大排列，取第 `len(rows) * 20 // 100` 个值。每个位置把 EPA 小于阈值的行按 `阈值 - EPA` 累加，分数从高到低排列；同分保持阵容表里的位置顺序，分数为 0 的位置不显示。没有阵容行时不显示阈值和位置。

`Sell` 列出可以考虑出售的球员：不在阵容表里，并且年龄达到 `growth_age`，或者年龄达到 `ninety_age` 且 EPA 低于 Buy 阈值；租出的球员不列出。按年龄从大到小排列，同年龄按姓名排列。因为没有阵容行时 Buy 没有阈值，第二种条件不会生效。

`Player.loan` 由 Rust 在读取时判断：有租借合同时，租借球队在主控俱乐部管理的球队里是 `"in"`，否则是 `"out"`；没有租借合同时为 `None`。B 队球员没有租借合同，不会被当成租出。

默认参数：

```text
Delta       1
Growth age  24
90% age     22
80% age     20
70% age     18
```

年龄显示为一位小数，例如 `24.5`；桥返回的原始值是十分之一年。`delta` 必须在 `1..=200`，四个年龄必须在 `1..=100`，并满足 `seventy <= eighty <= ninety <= growth`。

## 配置文件

配置保存在 JSON 文件里：打包后是 exe 同目录的 `fm27.json`，源码运行是 `python/fm27.json`。

```json
{
  "delta": 1,
  "growth_age": 24,
  "ninety_age": 22,
  "eighty_age": 20,
  "seventy_age": 18,
  "formation": {
    "gk": 1,
    "dc": 3,
    "dl": 1,
    "dr": 1,
    "mc": 2,
    "aml": 1,
    "amr": 1,
    "st": 1
  }
}
```

网页端 `Settings` 里的输入框在停止输入 0.5 秒后自动保存，离开输入框或按回车时也会立即保存。首次启动会生成配置文件，并把完整路径写进日志。保存成功后下一轮月份检查就会使用新参数，不需要重启。文件不存在或内容不合法时使用默认值。

## 月份监视

轮询间隔写死 10 秒。

- 第一次读到日期时记录基线、读取球员并记录人数，不写；
- 存档计数变化时判定为读档，只重置基线并重新读取球员，不写；
- 月份没变时什么也不做；
- 月份前进正好一个月时重新计算计划并自动写入；
- 日期倒退或一次跳过一个月时记录错误、重置基线并继续监视；
- 写入失败会记录错误并继续监视。

写入失败的球员不会重试，避免同一月份重复加 CA。

## 写入安全

- 桥启动时自动以只读方式连接，只在写入 CA 时临时切换成读写会话，写完再切回只读；
- Rust 写入前复查球员 UID 和旧 CA，地址复用或读档后数据变化时拒绝写入；
- Rust 在写入时重新读取 PA，拒绝高于 PA 的新 CA；
- 写入后回读确认；
- 单条失败会写进日志，不会静默跳过。

## 代码结构

```text
python/
  build.ps1        打包单文件 exe
  fm27/
    protocol.py    一行 JSON 的请求编码和响应解码
    client.py      启动桥、发送请求和解析响应
    records.py     Status、Player、CaChange、WriteResult
    growth.py      年龄档和计划
    lineup.py      按 ECA 排的阵容表、Buy 顺序和 Sell 候选
    monitor.py     月份和读档比较
    bridge_session.py  桥会话：懒启动、读取、计划和写入
    controller.py  月份状态机：等待、重读和写入时机
    config.py      增长参数和阵型的读取、校验和保存
    page.py        页面快照、日志和渲染
    page.html      页面布局：把快照渲染成 HTML
    pico.css       基础样式：Pico CSS，自动浅色/深色
    web.py         本地网页端：HTTP、后台监视和组装
    main.py        启动网页端并打开浏览器
    __main__.py    python -m fm27 入口
  tests/          不需要游戏的单元测试
```

`client.py` 不包含 FM 读取逻辑；它只是 `rust/src/server.rs` 的客户端。`bridge_session.py` 管桥的生命周期和增长参数，`controller.py` 只决定什么时候读、什么时候写，增长规则只在 `growth.py` 里实现一份。`page.py` 只保存快照和渲染页面，`web.py` 只监听 `127.0.0.1` 并驱动轮询。

每名球员的上限、EPA 和 ECA 在 `Session.report()` 里通过 `growth.rate` 只算一次，`growth.plan`、阵容表和 Sell 都直接读 `Player` 上的字段，刷新预览时不会重复计算。`report()` 自己先读状态，未读档时直接返回空结果，不再单独调用 `status()`。

`Controller.tick()` 每轮只读一次状态和一次球员，返回一个 `Report`，页面直接用它刷新；月份前进时也用同一份计划写入，不再重复读球员。Buy 也在 `Report` 里算一次，Sell 和页面共用同一个阈值。

## 依赖顺序

模块之间的 `import` 关系是单向的：

```text
main.py
  └─ web.py
       ├─ controller.py
       │    ├─ bridge_session.py
       │    │    ├─ client.py ──► protocol.py
       │    │    ├─ growth.py ──► records.py
       │    │    ├─ lineup.py ──► config.py ──► growth.py ──► records.py
       │    │    └─ monitor.py ─► records.py
       │    └─ monitor.py ─► records.py
       ├─ page.py ──► config.py
       └─ records.py

__main__.py
  └─ web.py
```

`records.py` 不依赖本包的其他模块，是最底层的数据类。`protocol.py` 只做一行 JSON 的编解码，`client.py` 在此基础上管理桥进程。`growth.py` 和 `monitor.py` 只依赖 `records.py`。`config.py` 依赖 `growth.py` 的年龄档类型，保存增长参数和默认阵型，并校验 `delta`、年龄和阵型；`lineup.py` 依赖 `config.py` 的阵型定义和 `records.py`。`bridge_session.py` 组合 `client.py`、`growth.py`、`lineup.py` 和 `config.py`；`controller.py` 组合 `bridge_session.py` 和 `monitor.py`，负责月份状态机。`page.py` 读取 `page.html` 和 `pico.css`，只负责快照、日志和渲染。`web.py` 把控制器、页面和 HTTP 服务器组装起来。

## 推荐阅读顺序

1. `__init__.py`：包总览、模块职责和一次月份增长的数据流；
2. `records.py`：`Status`、`Player`、`CaChange` 和写入结果；
3. `protocol.py`：一行 JSON 的请求编码和响应解码；
4. `client.py`：桥进程的生命周期、JSON 收发和协议错误；
5. `growth.py`：年龄档、EPA/ECA、rate 和增长计划；
6. `lineup.py`：按 ECA 排的阵容表、Buy 顺序和 Sell 候选；
7. `monitor.py`：比较两次状态，判断月份前进或读档；
8. `bridge_session.py`：桥会话：懒启动、读取、计划和写入；
9. `controller.py`：月份状态机：等待、重读和写入时机；
10. `config.py`：增长参数和阵型的读取、校验和保存；
11. `page.py`：页面快照、日志和渲染；
12. `page.html`：页面布局：把快照渲染成 HTML；
13. `web.py`：HTTP 路由、后台监视和组装；
14. `__main__.py`：`python -m fm27` 的入口；
15. `main.py`：启动网页端并打开浏览器。

每个文件顶部的 docstring 就是这个模块的说明；类和函数的细节用 pdoc 查看。

## 查看 API 文档

文档直接写在源码里：模块顶部说明职责、流程和边界；类和函数用 Google 风格列出参数、返回值和异常。`build.ps1` 会把静态文档生成到 `python/docs/`，打开 `python/docs/index.html` 即可阅读。也可以手动生成或启动本地预览：

```text
pip install pdoc
python -m pdoc --docformat google --output-directory docs fm27
python -m pdoc --docformat google fm27
```

也可以用标准库的 `python -m pydoc fm27` 快速查看纯文本版本。`pdoc` 只是开发时的文档工具，运行时仍然只使用标准库。

## 测试

在 `python/` 目录：

```text
python -m ruff check .
python -m pytest
```

规则和测试路径固定在 `pyproject.toml` 里，换机器不需要再加参数。也可以用标准库的 `python -m unittest discover -s tests`。

这些测试只验证增长规则、月份比较、协议封装、字段转换、配置读写、网页快照和控制器状态机，不连接游戏。真正的读取和写入仍需要 FM27 正在运行。

## 常见错误

- `bridge not found`：先运行 `cargo build`；
- `the club at 0x0 is not a club`：游戏通常还停在主菜单或没有继续存档，读档并继续后重新运行命令；
- `the bridge is not running`：程序会输出错误并退出，重新启动即可。
