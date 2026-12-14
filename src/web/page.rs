//! 页面渲染：把配置和快照填进 `page.html`。
//!
//! 模板沿用 Python 版本的 `$name` 占位符；这里只替换已知名字，值先做 HTML 转义。
//! `pico.css` 随二进制打包，页面离线可用。

use crate::{ABILITY_MAX, ABILITY_MIN, AGE_MAX, AGE_MIN, Config, FORMATION_TOTAL};

use crate::state::{Snapshot, formation_counts};

/// 页面模板和样式，编译时嵌入。
const PAGE: &str = include_str!("../../assets/page.html");
const STYLE: &str = include_str!("../../assets/pico.css");

/// 把配置和快照渲染成完整 HTML。
pub fn render(config: &Config, snapshot: &Snapshot) -> String {
    let status = snapshot.status.as_ref();
    let date = status
        .and_then(|status| status.game_date.as_deref())
        .unwrap_or("unknown");
    let loads = status
        .and_then(|status| status.loads)
        .map_or_else(|| "unknown".to_owned(), |loads| loads.to_string());
    let (growth_age, ninety_age, eighty_age, seventy_age) = config.ages();

    let mut values: Vec<(&str, String)> = vec![
        ("style", style().to_owned()),
        ("date", escape(date)),
        ("loads", escape(&loads)),
        ("logs", escape(&snapshot.logs.join("\n"))),
        ("ability_min", ABILITY_MIN.to_string()),
        ("ability_max", ABILITY_MAX.to_string()),
        ("age_min", AGE_MIN.to_string()),
        ("age_max", AGE_MAX.to_string()),
        ("formation_total", FORMATION_TOTAL.to_string()),
        ("delta", config.delta().to_string()),
        ("seventy_age", seventy_age.to_string()),
        ("eighty_age", eighty_age.to_string()),
        ("ninety_age", ninety_age.to_string()),
        ("growth_age", growth_age.to_string()),
    ];
    for (position, count) in formation_counts(config) {
        values.push((position, count.to_string()));
    }
    substitute(PAGE, &values)
}

/// 去掉 `pico.css` 的 `@charset`，它只能出现在文件开头，嵌入 `<style>` 里无效。
fn style() -> &'static str {
    STYLE.strip_prefix("@charset \"UTF-8\";").unwrap_or(STYLE)
}

/// 替换模板里的 `$name`；未知名字保持原样。
fn substitute(template: &str, values: &[(&str, String)]) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(index) = rest.find('$') {
        output.push_str(&rest[..index]);
        let after = &rest[index + 1..];
        let length = after
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count();
        if length == 0 {
            output.push('$');
            rest = after;
            continue;
        }
        let name = &after[..length];
        match values.iter().find(|(key, _)| *key == name) {
            Some((_, value)) => output.push_str(value),
            None => {
                output.push('$');
                output.push_str(name);
            }
        }
        rest = &after[length..];
    }
    output.push_str(rest);
    output
}

/// 转义 HTML 文本和双引号。
fn escape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#x27;"),
            other => output.push(other),
        }
    }
    output
}
