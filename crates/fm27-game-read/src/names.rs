//! 从游戏安装目录的中文语言库读取球员中文名。
//!
//! FM27 在对象里保存球员的英文名，界面显示时再用安装目录里的 `lang_db.dat` 翻译。
//! 这里只做同样的事：读取语言库，按姓名组成和国籍建索引，供 `players.rs` 在读取
//! 球员时查中文名。查不到时保留英文名，不修改游戏内存。

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use fmlibre_core::{Session, fold};
use ruzstd::decoding::StreamingDecoder;
use serde::{Deserialize, Serialize};

/// 语言库姓名条目使用的国籍编号，位于国籍对象 `+0x08`。
///
/// 上游 layout 里的 `nation.uid` 是图形包使用的大编号（例如德国 771），而语言库和
/// 存档使用一个较小的编号（例如德国 145）。这个字段不在上游 layout 中，是在实机
/// 对比中确认的；读不到时只是少一个过滤条件，名称仍会按唯一性匹配。
pub(crate) const NATION_ID: u64 = 0x08;

/// zstd 帧魔数。
const FRAME_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];
/// 姓名记录之间的分隔符。
const SEPARATOR: [u8; 4] = [0xFF; 4];
/// 单个姓名片段的最长字节数；超过即视为坏记录。
const MAX_TEXT: usize = 512;
/// 跨 zstd 帧保留的字节数，足够覆盖一条完整记录。
const CARRY: usize = 8192;

type Index = HashMap<Box<str>, Vec<Entry>>;

/// 一条译名：语言库国籍编号，以及指向 [`Names::texts`] 的编号。
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Entry {
    nation: u8,
    text: u32,
}

/// 从语言库读出的姓名索引。
///
/// 名、姓和常用名分别建表，避免为每条记录拼一个完整姓名键；译名统一放进
/// [`Names::texts`]，同一条记录只保存两个数字。
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Names {
    texts: Vec<Box<str>>,
    /// 只在建索引时用于去重，缓存里不保存。
    #[serde(skip)]
    text_ids: HashMap<Box<str>, u32>,
    given: Index,
    given_folded: Index,
    surname: Index,
    surname_folded: Index,
    common: Index,
    common_folded: Index,
    full: Index,
    full_folded: Index,
}

impl Names {
    /// 查球员的中文名。`first` 是名，`last` 是姓，`common` 是常用名。
    ///
    /// 先按完整键查，再按常用名查，最后分别查名和姓再组合。`east_asian` 决定组合
    /// 顺序：东亚姓名是“姓+名”，其余是“名·姓”。
    pub(crate) fn chinese(
        &self,
        first: Option<&str>,
        last: Option<&str>,
        common: Option<&str>,
        nation: Option<u8>,
        east_asian: bool,
    ) -> Option<String> {
        let (first, last, common) = (first.unwrap_or(""), last.unwrap_or(""), common.unwrap_or(""));
        if !first.is_empty() && !last.is_empty() && !common.is_empty() {
            let full = full_key(first, last, common);
            if let Some(name) = lookup(&self.full, &self.full_folded, &full, nation, &self.texts) {
                return Some(name);
            }
        }
        if !common.is_empty()
            && let Some(name) = lookup(&self.common, &self.common_folded, common, nation, &self.texts)
                .or_else(|| lookup(&self.given, &self.given_folded, common, nation, &self.texts))
        {
            return Some(name);
        }
        if !first.is_empty() && !last.is_empty() {
            let given = lookup(&self.given, &self.given_folded, first, nation, &self.texts);
            let surname = lookup(&self.surname, &self.surname_folded, last, nation, &self.texts);
            return match (given, surname) {
                (Some(given), Some(surname)) => {
                    Some(if east_asian { format!("{surname}{given}") } else { format!("{given}·{surname}") })
                }
                (Some(name), None) | (None, Some(name)) => Some(name),
                (None, None) => None,
            };
        }
        if !first.is_empty() {
            return lookup(&self.given, &self.given_folded, first, nation, &self.texts);
        }
        if !last.is_empty() {
            return lookup(&self.surname, &self.surname_folded, last, nation, &self.texts);
        }
        None
    }

    fn insert(&mut self, first: &str, last: &str, common: &str, nation: u8, zh: &str) {
        let entry = Entry { nation, text: self.text_id(zh) };
        match (first.is_empty(), last.is_empty(), common.is_empty()) {
            (false, true, true) => insert_token(&mut self.given, &mut self.given_folded, first, entry),
            (true, false, true) => insert_token(&mut self.surname, &mut self.surname_folded, last, entry),
            (true, true, false) => insert_token(&mut self.common, &mut self.common_folded, common, entry),
            _ => {
                let key = full_key(first, last, common);
                insert_token(&mut self.full, &mut self.full_folded, &key, entry);
            }
        }
    }

    /// 返回译名的编号；同一个中文名只保存一份。
    fn text_id(&mut self, zh: &str) -> u32 {
        if let Some(&id) = self.text_ids.get(zh) {
            return id;
        }
        let id = self.texts.len() as u32;
        let text: Box<str> = zh.into();
        self.texts.push(text.clone());
        self.text_ids.insert(text, id);
        id
    }

    /// 扫描一段解压后的语言库，加入其中所有姓名记录。
    fn parse(&mut self, bytes: &[u8]) {
        let mut from = 0;
        while let Some(position) = find(&bytes[from..], &SEPARATOR) {
            let at = from + position;
            if let Some((first, last, common, nation, zh)) = record(bytes, at) {
                self.insert(first, last, common, nation, zh);
            }
            from = at + SEPARATOR.len();
        }
    }
}

/// 读取当前会话对应游戏的中文语言库。第一次调用时解析，之后复用。
pub(crate) fn for_session(session: &Session) -> Option<&'static Names> {
    static INDEX: OnceLock<Option<Names>> = OnceLock::new();
    INDEX.get_or_init(|| load(&session.game.exe_path)).as_ref()
}

/// 缓存格式版本；改动 [`Names`] 的字段时递增，旧缓存会自动失效。
const CACHE_FORMAT: u32 = 1;

/// 语言库的身份：路径、大小和修改时间。任何一项变化都让缓存失效。
struct SourceId {
    path: String,
    len: u64,
    modified: u64,
}

/// 写入磁盘的缓存文件。
#[derive(Deserialize)]
struct CacheFile {
    format: u32,
    source_path: String,
    source_len: u64,
    source_modified: u64,
    names: Names,
}

/// 序列化时借用索引，避免为了写缓存复制整张表。
#[derive(Serialize)]
struct CacheRef<'a> {
    format: u32,
    source_path: &'a str,
    source_len: u64,
    source_modified: u64,
    names: &'a Names,
}

fn load(exe: &Path) -> Option<Names> {
    let path = lang_db_path(exe)?;
    let source = source_id(&path);
    if let Some(names) = read_cache(source.as_ref()) {
        return Some(names);
    }
    let raw = std::fs::read(&path).ok()?;
    let mut names = Names::default();
    if !decode_frames(&raw, |chunk| names.parse(chunk)) || names.given.is_empty() {
        return None;
    }
    write_cache(source.as_ref(), &names);
    Some(names)
}

/// 读取语言库的身份；元数据读不到时禁用缓存。
fn source_id(path: &Path) -> Option<SourceId> {
    let metadata = std::fs::metadata(path).ok()?;
    let modified = metadata.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(SourceId { path: path.to_string_lossy().into_owned(), len: metadata.len(), modified })
}

/// 缓存位置：和设置文件一起放在 `%APPDATA%\fm27-growth`。
fn cache_path() -> PathBuf {
    match std::env::var_os("APPDATA") {
        Some(dir) => PathBuf::from(dir).join("fm27-growth").join("names.bin"),
        None => PathBuf::from("fm27-names.bin"),
    }
}

/// 读取缓存；文件缺失、版本不符或语言库已变化时返回 `None`，退回重新解析。
fn read_cache(source: Option<&SourceId>) -> Option<Names> {
    let source = source?;
    let bytes = std::fs::read(cache_path()).ok()?;
    let cache: CacheFile = bincode::deserialize(&bytes).ok()?;
    (cache.format == CACHE_FORMAT
        && cache.source_path == source.path
        && cache.source_len == source.len
        && cache.source_modified == source.modified)
        .then_some(cache.names)
}

/// 写入缓存；任何失败都忽略，下一次启动会重新解析语言库。
fn write_cache(source: Option<&SourceId>, names: &Names) {
    let Some(source) = source else {
        return;
    };
    let path = cache_path();
    let cache = CacheRef {
        format: CACHE_FORMAT,
        source_path: &source.path,
        source_len: source.len,
        source_modified: source.modified,
        names,
    };
    let Ok(bytes) = bincode::serialize(&cache) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let temp = path.with_extension(format!("tmp{}", std::process::id()));
    if std::fs::write(&temp, bytes).is_ok() {
        let _ = std::fs::rename(&temp, &path);
    }
}

/// 并行解压各帧，把每帧和上一帧尾部拼起来交给 `on_chunk`。
///
/// 帧之间互相独立，可以按 CPU 核心数分批并行解压；解析仍按文件顺序进行，
/// 以便处理跨帧的姓名记录。批大小受限于核心数，避免同时保留太多解压帧。
fn decode_frames(raw: &[u8], mut on_chunk: impl FnMut(&[u8])) -> bool {
    let offsets = frame_offsets(raw);
    let batch = std::thread::available_parallelism().map(|count| count.get()).unwrap_or(1).clamp(1, 8);
    let mut pending: Vec<u8> = Vec::new();
    let mut next = 0usize;
    let mut frames = 0usize;
    for group in offsets.chunks(batch) {
        let decoded: Vec<Option<(Vec<u8>, usize)>> = std::thread::scope(|scope| {
            let handles: Vec<_> =
                group.iter().map(|&offset| scope.spawn(move || decode_frame(&raw[offset..]))).collect();
            handles.into_iter().map(|handle| handle.join().unwrap_or(None)).collect()
        });
        for (&offset, result) in group.iter().zip(decoded) {
            if offset < next {
                continue;
            }
            let Some((frame, consumed)) = result else {
                continue;
            };
            next = offset + consumed;
            frames += 1;

            let mut chunk = Vec::with_capacity(pending.len() + frame.len());
            chunk.extend_from_slice(&pending);
            chunk.extend_from_slice(&frame);
            on_chunk(&chunk);
            pending.clear();
            if chunk.len() > CARRY {
                pending.extend_from_slice(&chunk[chunk.len() - CARRY..]);
            }
        }
    }
    frames > 0
}

/// 解压从 `rest` 开始的一帧，返回解压内容和消耗的压缩字节数。
fn decode_frame(rest: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut decoder = StreamingDecoder::new(rest).ok()?;
    let mut frame = Vec::new();
    decoder.read_to_end(&mut frame).ok()?;
    let consumed = rest.len() - decoder.into_inner().len();
    Some((frame, consumed))
}

/// 找出文件里所有可能的 zstd 帧起点。
///
/// 压缩数据内部也可能出现帧魔数，所以这里只负责给出候选；真正是否成帧由
/// [`decode_frame`] 判断，重复或落在已接受帧内部的候选会在解析时跳过。
fn frame_offsets(raw: &[u8]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut from = 0usize;
    while let Some(position) = find(&raw[from..], &FRAME_MAGIC) {
        let at = from + position;
        offsets.push(at);
        from = at + FRAME_MAGIC.len();
    }
    offsets
}

/// 解析位于 `at` 的分隔符之后的那条姓名记录。
///
/// 记录布局是“中文名 + 名 + 姓 + 常用名（均为 `u32` 长度前缀），后面跟着
/// `分隔符 + 国籍 + 00 00`”，下一段文字紧接其后。分隔符后面的国籍属于刚刚结束的
/// 记录，所以这里读取记录**末尾**分隔符后的国籍。
fn record(bytes: &[u8], at: usize) -> Option<(&str, &str, &str, u8, &str)> {
    let mut cursor = at.checked_add(7)?;
    let zh = text(bytes, &mut cursor)?;
    let first = text(bytes, &mut cursor)?;
    let last = text(bytes, &mut cursor)?;
    let common = text(bytes, &mut cursor)?;
    if bytes.get(cursor..cursor.checked_add(4)?)? != SEPARATOR.as_slice() {
        return None;
    }
    if bytes.get(cursor + 5..cursor + 7)? != [0, 0].as_slice() {
        return None;
    }
    if !zh.chars().next().is_some_and(is_cjk) {
        return None;
    }
    Some((first, last, common, bytes[cursor + 4], zh))
}

/// 读一个 FM 字符串：`u32` 字节长度 + UTF-8 文本。
fn text<'a>(bytes: &'a [u8], cursor: &mut usize) -> Option<&'a str> {
    let start = *cursor;
    let length = u32::from_le_bytes(bytes.get(start..start + 4)?.try_into().ok()?) as usize;
    if length > MAX_TEXT {
        return None;
    }
    let begin = start + 4;
    let end = begin.checked_add(length)?;
    let value = std::str::from_utf8(bytes.get(begin..end)?).ok()?;
    *cursor = end;
    Some(value)
}

fn full_key(first: &str, last: &str, common: &str) -> String {
    let mut key = String::with_capacity(first.len() + last.len() + common.len() + 2);
    key.push_str(first);
    key.push('\0');
    key.push_str(last);
    key.push('\0');
    key.push_str(common);
    key
}

/// 向保留重音和去掉重音的两张表加入同一条译名。
///
/// 纯 ASCII 文本不需要 Unicode 归一化：它折叠后的结果和小写完全相同，所以只写
/// 保留重音的表。语言库里绝大多数是英文名，这样可以省掉大量 `fold` 调用。
fn insert_token(index: &mut Index, folded: &mut Index, token: &str, entry: Entry) {
    let spelling = token.to_lowercase();
    insert_one(index, spelling.clone(), entry);
    if token.is_ascii() {
        return;
    }
    let folded_key = fold(token);
    if folded_key != spelling {
        insert_one(folded, folded_key, entry);
    }
}

fn insert_one(index: &mut Index, key: String, entry: Entry) {
    let entries = index.entry(key.into_boxed_str()).or_default();
    if !entries.iter().any(|seen| seen.nation == entry.nation && seen.text == entry.text) {
        entries.push(entry);
    }
}

/// 查一个姓名片段：先找拼写完全一致的记录，再退回去掉重音的记录。
fn lookup(index: &Index, folded: &Index, token: &str, nation: Option<u8>, texts: &[Box<str>]) -> Option<String> {
    let spelling = token.to_lowercase();
    if let Some(entries) = index.get(spelling.as_str()) {
        return pick(entries, nation, texts);
    }
    // 折叠表里可能有纯 ASCII 的键，例如由 `Hörst` 折叠出的 `horst`，所以即使
    // 查询词本身没有重音，也要再查一次折叠表。
    let folded_key = fold(token);
    lookup_one(folded, &folded_key, nation, texts)
        .or_else(|| (folded_key != spelling).then(|| lookup_one(index, &folded_key, nation, texts)).flatten())
}

fn lookup_one(index: &Index, key: &str, nation: Option<u8>, texts: &[Box<str>]) -> Option<String> {
    pick(index.get(key)?, nation, texts)
}

/// 在同类记录里先按国籍筛选，再要求结果唯一。
fn pick(entries: &[Entry], nation: Option<u8>, texts: &[Box<str>]) -> Option<String> {
    if let Some(nation) = nation
        && let Some(name) =
            unique(entries.iter().filter(|entry| entry.nation == nation).map(|entry| &*texts[entry.text as usize]))
    {
        return Some(name.to_owned());
    }
    unique(entries.iter().map(|entry| &*texts[entry.text as usize])).map(str::to_owned)
}

/// 结果集合中只剩一个不同值时返回它。
fn unique<'a>(values: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut found: Option<&str> = None;
    for value in values {
        match found {
            None => found = Some(value),
            Some(previous) if previous == value => {}
            Some(_) => return None,
        }
    }
    found
}

fn find(haystack: &[u8], needle: &[u8; 4]) -> Option<usize> {
    memchr::memmem::find(haystack, needle)
}

fn is_cjk(character: char) -> bool {
    matches!(character as u32, 0x3400..=0x9FFF | 0xF900..=0xFAFF)
}

/// 国籍名称是否属于使用“姓+名”顺序的东亚国家/地区。
pub(crate) fn is_east_asian_nation(name: &str) -> bool {
    const EAST_ASIAN: &[&str] = &[
        "中国",
        "中华人民共和国",
        "香港",
        "中国香港",
        "澳门",
        "中国澳门",
        "台湾",
        "中国台湾",
        "日本",
        "韩国",
        "大韩民国",
        "朝鲜",
        "朝鲜民主主义人民共和国",
        "China",
        "Japan",
        "South Korea",
        "North Korea",
        "Taiwan",
        "Hong Kong",
        "Macau",
        "Macao",
    ];
    EAST_ASIAN.iter().any(|known| name.contains(known))
}

fn install_root(exe: &Path) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os("FM27_GAME_ROOT") {
        let root = PathBuf::from(root);
        if database_dir(&root).is_dir() {
            return Some(root);
        }
    }
    for ancestor in exe.ancestors() {
        if database_dir(ancestor).is_dir() {
            return Some(ancestor.to_path_buf());
        }
    }
    None
}

fn database_dir(root: &Path) -> PathBuf {
    root.join("shared/data/database/db")
}

/// 找到版本号最高的语言库；游戏安装目录里可能保留多个旧版本。
fn lang_db_path(exe: &Path) -> Option<PathBuf> {
    let database = database_dir(&install_root(exe)?);
    let mut best: Option<(u32, PathBuf)> = None;
    for entry in std::fs::read_dir(database).ok()?.flatten() {
        let Ok(version) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let path = entry.path().join(format!("{version}_fm/lang_db.dat"));
        if path.is_file() && best.as_ref().is_none_or(|(seen, _)| version > *seen) {
            best = Some((version, path));
        }
    }
    best.map(|(_, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text_bytes(value: &str) -> Vec<u8> {
        let mut bytes = (value.len() as u32).to_le_bytes().to_vec();
        bytes.extend_from_slice(value.as_bytes());
        bytes
    }

    fn buffer(entries: &[(u8, &str, &str, &str, &str)]) -> Vec<u8> {
        // 一条记录是“文本字段 + 分隔符 + 国籍 + 两个零字节”，所以先在开头放一个
        // 空的记录头，让解析器从第一条记录的文字开始读。
        let mut bytes = SEPARATOR.to_vec();
        bytes.extend_from_slice(&[0, 0, 0]);
        for (nation, zh, first, last, common) in entries {
            bytes.extend_from_slice(&text_bytes(zh));
            bytes.extend_from_slice(&text_bytes(first));
            bytes.extend_from_slice(&text_bytes(last));
            bytes.extend_from_slice(&text_bytes(common));
            bytes.extend_from_slice(&SEPARATOR);
            bytes.push(*nation);
            bytes.extend_from_slice(&[0, 0]);
        }
        bytes
    }

    #[test]
    fn parses_and_matches_a_surname() {
        let bytes = buffer(&[(0, "占位", "", "", ""), (145, "尼基施", "", "Nickisch", "")]);
        let mut names = Names::default();
        names.parse(&bytes);
        assert_eq!(names.chinese(Some("Justus"), Some("Nickisch"), None, Some(145), false), Some("尼基施".to_owned()));
    }

    #[test]
    fn falls_back_to_unique_name_across_nations() {
        let bytes = buffer(&[(0, "占位", "", "", ""), (6, "基奥约", "", "Kioyo", "")]);
        let mut names = Names::default();
        names.parse(&bytes);
        assert_eq!(names.chinese(None, Some("Kioyo"), None, Some(145), false), Some("基奥约".to_owned()));
    }

    #[test]
    fn combines_given_and_surname() {
        let bytes = buffer(&[
            (0, "占位", "", "", ""),
            (145, "贾斯图斯", "Justus", "", ""),
            (145, "尼基施", "", "Nickisch", ""),
        ]);
        let mut names = Names::default();
        names.parse(&bytes);
        assert_eq!(
            names.chinese(Some("Justus"), Some("Nickisch"), None, Some(145), false),
            Some("贾斯图斯·尼基施".to_owned())
        );
    }

    #[test]
    fn does_not_pick_between_different_translations() {
        let bytes = buffer(&[(0, "占位", "", "", ""), (143, "比隆", "", "Biron", ""), (149, "比洛", "", "Biron", "")]);
        let mut names = Names::default();
        names.parse(&bytes);
        assert_eq!(names.chinese(None, Some("Biron"), None, None, false), None);
        assert_eq!(names.chinese(None, Some("Biron"), None, Some(149), false), Some("比洛".to_owned()));
    }

    #[test]
    fn prefers_the_same_spelling_before_a_folded_one() {
        let bytes =
            buffer(&[(0, "占位", "", "", ""), (145, "奥斯特", "", "Horst", ""), (145, "霍斯特", "", "Hörst", "")]);
        let mut names = Names::default();
        names.parse(&bytes);
        assert_eq!(names.chinese(None, Some("Horst"), None, Some(145), false), Some("奥斯特".to_owned()));
        assert_eq!(names.chinese(None, Some("Hörst"), None, Some(145), false), Some("霍斯特".to_owned()));
    }

    #[test]
    fn an_ascii_name_falls_back_to_an_accented_entry() {
        let bytes = buffer(&[(0, "占位", "", "", ""), (145, "何塞", "", "José", "")]);
        let mut names = Names::default();
        names.parse(&bytes);
        assert_eq!(names.chinese(None, Some("Jose"), None, Some(145), false), Some("何塞".to_owned()));
    }
}
