# `read.rs`

读取 2、4、8 字节整数，并把底层读取错误统一转成带地址的 `String`。

## 为什么需要

库函数对外返回 `Result<_, String>`，而上游的 `Process::read_u16` / `read_u32` / `read_u64`
返回 `fmlibre_mem::Error`。每个调用点都写一遍 `map_err` 会很重复，错误格式也容易不一致。

`read_u16` 还多做一步：上游没有 `read_u16`，只提供 `read_bytes`，所以这里读 2 字节后按小端
拼成 `u16`。

## 接口

```rust
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String>
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String>
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String>
```

三个函数都只做一件事：成功返回对应宽度的整数，失败返回：

```text
could not read 0x<地址>: <上游错误>
```

宽度不能互换：用 `read_u64` 读 UID 会把后面的字段也读进来，用 `read_u32` 读指针会截断。

## 使用位置

```text
human.rs    俱乐部 UID、训练经理和地址链
players.rs  vtable、UID、生日、CA/PA、姓名指针
squad.rs    俱乐部 UID 回读、球队的 club 指针
```

`upstream.rs` 是上游逐字副本，仍直接调用 `Process` 的方法，不改成这里的函数。
