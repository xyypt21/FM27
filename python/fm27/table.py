"""等宽文本表格。

只负责计算显示宽度、补空格和拼表头，不认识 `Status` 或 `Player`。
"""

from __future__ import annotations

import unicodedata
from collections.abc import Iterable, Sequence


def _text_width(text: str) -> int:
    """按终端显示宽度计算文字长度，中文按两列。"""
    width = 0
    for character in text:
        if unicodedata.combining(character):
            continue
        width += 2 if unicodedata.east_asian_width(character) in "WF" else 1
    return width


def _pad(text: str, width: int, right: bool) -> str:
    """在文字左侧或右侧补空格到指定显示宽度。"""
    gap = " " * (width - _text_width(text))
    return gap + text if right else text + gap


def format_table(
    headers: Sequence[str],
    rows: Iterable[Sequence[str]],
    right: Sequence[bool],
) -> str:
    """用空格和短横线拼一个简单的等宽表格。

    Args:
        headers: 表头文字。
        rows: 每一行的单元格。
        right: 每一列是否右对齐；长度必须和表头一致。

    Returns:
        多行字符串，列之间用两个空格分隔。
    """
    body = [tuple(row) for row in rows]
    widths = [
        max(_text_width(header), *(_text_width(row[index]) for row in body))
        for index, header in enumerate(headers)
    ]
    lines = [
        "  ".join(
            _pad(value, widths[index], right[index]).rstrip()
            for index, value in enumerate(headers)
        ),
        "  ".join("-" * width for width in widths),
    ]
    lines.extend(
        "  ".join(
            _pad(value, widths[index], right[index]).rstrip()
            for index, value in enumerate(row)
        )
        for row in body
    )
    return "\n".join(lines)
