"""通用的 ttk 控件和状态文本。"""

from __future__ import annotations

import tkinter as tk
from collections.abc import Iterable, Sequence
from tkinter import ttk

from .model import Status


def make_table(
    parent: ttk.Frame,
    columns: tuple[tuple[str, str, int, str], ...],
) -> ttk.Treeview:
    """创建带滚动条的只读表格。"""
    parent.rowconfigure(0, weight=1)
    parent.columnconfigure(0, weight=1)
    tree = ttk.Treeview(
        parent,
        columns=tuple(column[0] for column in columns),
        show="headings",
        selectmode="browse",
    )
    for key, heading, width, anchor in columns:
        tree.heading(key, text=heading)
        tree.column(key, width=width, anchor=anchor, stretch=key == "name")
    scrollbar = ttk.Scrollbar(parent, orient="vertical", command=tree.yview)
    tree.configure(yscrollcommand=scrollbar.set)
    tree.grid(row=0, column=0, sticky="nsew")
    scrollbar.grid(row=0, column=1, sticky="ns")
    return tree


def fill_table(tree: ttk.Treeview, rows: Iterable[Sequence[object]]) -> None:
    """清空表格再写入新行。"""
    for item in tree.get_children():
        tree.delete(item)
    for row in rows:
        tree.insert("", "end", values=row)


def center_window(window: tk.Misc, parent: tk.Misc) -> None:
    """把窗口放到父窗口中央，至少贴住屏幕左上角。"""
    window.update_idletasks()
    x = parent.winfo_rootx() + (parent.winfo_width() - window.winfo_width()) // 2
    y = parent.winfo_rooty() + (parent.winfo_height() - window.winfo_height()) // 2
    window.geometry(f"+{max(x, 0)}+{max(y, 0)}")


def status_text(status: Status | None) -> str:
    """状态栏文字；没有状态时只显示 Disconnected。"""
    if status is None:
        return "Disconnected"
    loads = "unknown" if status.loads is None else str(status.loads)
    return f"Connected | {status.game_date or 'unknown date'} | loads {loads}"
