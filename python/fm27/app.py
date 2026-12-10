"""Tkinter 界面：自动连接游戏，预览下一个月会加多少 CA，并按月份自动监视。"""

from __future__ import annotations

import argparse
import tkinter as tk
from collections.abc import Callable, Sequence
from datetime import datetime
from pathlib import Path
from tkinter import messagebox, ttk

from .boost import AbilityAges
from .bridge import BridgeError
from .controller import POLL_INTERVAL_MS, Controller
from .dialogs import GrowthSettingsDialog
from .model import Change, Status
from .monitor import MonthError
from .ui import fill_table, make_table, status_text


class App(tk.Tk):
    """主窗口：只负责布局和显示，状态机在 `Controller` 里。"""

    def __init__(self, executable: str | Path | None = None) -> None:
        super().__init__()
        self.title("FM27 CA")
        self.geometry("1020x680")
        self.minsize(800, 520)

        self._executable = executable
        self._watching = False
        self._watch_job: str | None = None
        self._controller = Controller(executable, self)

        self._status_var = tk.StringVar(value="Connecting...")
        self._counts_var = tk.StringVar(value="Players 0 | Will gain CA 0")

        self._build_layout()
        self.protocol("WM_DELETE_WINDOW", self._on_close)
        self.after(0, self._startup)

    def _build_layout(self) -> None:
        outer = ttk.Frame(self, padding=10)
        outer.pack(fill="both", expand=True)

        header = ttk.Frame(outer)
        header.pack(fill="x")

        ttk.Button(header, text="Refresh status", command=self._on_refresh).pack(
            side="left"
        )
        ttk.Button(header, text="Growth settings", command=self._on_settings).pack(
            side="left", padx=(6, 0)
        )
        ttk.Label(header, textvariable=self._status_var).pack(side="right")

        self._notebook = ttk.Notebook(outer)
        self._notebook.pack(fill="both", expand=True, pady=(10, 0))

        preview_tab = ttk.Frame(self._notebook)
        self._preview_tree = make_table(
            preview_tab,
            (
                ("uid", "UID", 110, "w"),
                ("name", "Name", 300, "w"),
                ("age", "Age", 70, "e"),
                ("ca", "CA", 70, "e"),
                ("ceiling", "CA limit", 80, "e"),
                ("new_ca", "New CA", 80, "e"),
                ("pa", "PA", 70, "e"),
            ),
        )
        self._notebook.add(preview_tab, text="Preview")

        log_tab = ttk.Frame(self._notebook)
        log_tab.rowconfigure(0, weight=1)
        log_tab.columnconfigure(0, weight=1)
        self._log_text = tk.Text(log_tab, height=8, state="disabled", wrap="word")
        log_scrollbar = ttk.Scrollbar(
            log_tab, orient="vertical", command=self._log_text.yview
        )
        self._log_text.configure(yscrollcommand=log_scrollbar.set)
        self._log_text.grid(row=0, column=0, sticky="nsew")
        log_scrollbar.grid(row=0, column=1, sticky="ns")
        self._notebook.add(log_tab, text="Log")

        footer = ttk.Frame(outer)
        footer.pack(fill="x", pady=(8, 0))
        ttk.Label(footer, textvariable=self._counts_var).pack(side="left")

    def on_status(self, status: Status | None) -> None:
        self._status_var.set(status_text(status))

    def on_counts(self, players: int, changes: int) -> None:
        self._counts_var.set(f"Players {players} | Will gain CA {changes}")

    def on_preview(self, changes: Sequence[Change], select: bool) -> None:
        ordered = sorted(
            changes, key=lambda change: (change.age, change.name.casefold())
        )
        fill_table(
            self._preview_tree,
            (
                (
                    change.uid,
                    change.name,
                    change.age_text,
                    change.current_ability,
                    change.ceiling,
                    change.new_ca,
                    change.potential_ability,
                )
                for change in ordered
            ),
        )
        if select:
            self._notebook.select(0)

    def on_log(self, message: str) -> None:
        self._log(message)

    def _startup(self) -> None:
        self._log("starting; auto-connecting to the game")
        self._watching = True
        self._schedule_watch(0)

    def _on_refresh(self) -> None:
        self._with_busy(self._controller.refresh)

    def _on_settings(self) -> None:
        GrowthSettingsDialog(self)

    def _with_busy(self, action: Callable[[], object]) -> None:
        self.configure(cursor="watch")
        self.update_idletasks()
        try:
            action()
        except (
            BridgeError,
            OSError,
            ValueError,
            KeyError,
            TypeError,
            MonthError,
            RuntimeError,
        ) as error:
            self._show_error(error)
        finally:
            self.configure(cursor="")
            self.update_idletasks()

    def _schedule_watch(self, delay_ms: int = POLL_INTERVAL_MS) -> None:
        if not self._watching:
            return
        self._watch_job = self.after(delay_ms, self._watch_tick)

    def _watch_tick(self) -> None:
        self._watch_job = None
        if not self._watching:
            return
        try:
            self._controller.tick()
        finally:
            self._schedule_watch()

    def settings(self) -> tuple[int, AbilityAges]:
        return self._controller.settings()

    def apply_settings(self, delta: int, ages: AbilityAges) -> None:
        self._controller.apply_settings(delta, ages)

    def _log(self, message: str) -> None:
        stamp = datetime.now().strftime("%H:%M:%S")
        self._log_text.configure(state="normal")
        self._log_text.insert("end", f"{stamp}  {message}\n")
        self._log_text.see("end")
        self._log_text.configure(state="disabled")

    def _show_error(self, error: Exception) -> None:
        text = str(error)
        if (
            "the club at 0x0 is not a club" in text
            or "the training manager was not found" in text
        ):
            text += "\n\nLoad a save and continue the game; the window reconnects automatically."
        self._log(f"error: {text}")
        messagebox.showerror("FM27 CA", text, parent=self)

    def _on_close(self) -> None:
        try:
            self._watching = False
            if self._watch_job is not None:
                self.after_cancel(self._watch_job)
                self._watch_job = None
            self._controller.close()
        finally:
            self.destroy()


def main() -> None:
    parser = argparse.ArgumentParser(description="FM27 CA preview and monthly monitor")
    parser.add_argument(
        "--bridge",
        type=Path,
        help="path to fm27-bridge.exe; defaults to the program directory or target/debug",
    )
    arguments = parser.parse_args()
    App(arguments.bridge).mainloop()
