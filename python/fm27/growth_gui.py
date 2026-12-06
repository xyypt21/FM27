"""FM27 CA 增长的独立窗口：连接正在运行的游戏，预览下一次每月结算，并监听游戏内日期。

它使用 Tkinter，不需要额外的 GUI 依赖。窗口自行连接并预览一次，游戏未运行时自动重试；
监听器会自动启动，并在每个新的游戏内月份写入 CA。窗口关闭时保存设置。
"""

from __future__ import annotations

import copy
import queue
import tkinter as tk
from tkinter import ttk
from tkinter.scrolledtext import ScrolledText

from fm27.growth import GrowthChange
from fm27.growth_worker import (
    ConnectedEvent,
    GrowthWorker,
    LogEvent,
    PlanEvent,
    PlanView,
    Preview,
    RunningEvent,
    UpdateSettings,
)
from fm27.settings import GrowthSettings, load_settings, settings_path, update_settings

#: 保留的最新日志行数：监听器可能运行很久。
MOST_LOG_LINES = 2000

FONT = ("Microsoft YaHei UI", 9)


class GrowthApp(tk.Tk):
    def __init__(self) -> None:
        super().__init__()
        self.title("FM27 CA Growth")
        self.geometry("1060x740")
        self.minsize(840, 560)

        self.settings = load_settings()
        self.loaded_settings = copy.deepcopy(self.settings)
        self.sent_settings = copy.deepcopy(self.settings)
        self.connected = False
        self.running = False
        self.plan: PlanView | None = None
        self.error: str | None = None
        self._log_lines: list[str] = []
        self._closing = False
        self._poll_id: str | None = None

        self.worker = GrowthWorker(copy.deepcopy(self.settings))
        self.worker.start()

        self._build()
        self._push_log(f"Settings: {settings_path()}")
        self._push_log("Waiting for the game…")
        self.protocol("WM_DELETE_WINDOW", self._close)
        self._poll_id = self.after(200, self._poll)

    # 界面 ---------------------------------------------------------------

    def _build(self) -> None:
        style = ttk.Style(self)
        style.configure(".", font=FONT)
        style.configure("Treeview", rowheight=20, font=FONT)
        style.configure("Treeview.Heading", font=FONT)

        top = ttk.Frame(self, padding=(8, 6))
        top.pack(fill="x")
        self.preview_button = ttk.Button(
            top, text="Preview next settlement", command=self._preview, state="disabled"
        )
        self.preview_button.pack(side="left")
        ttk.Button(top, text="Growth rules", command=self._show_rules).pack(side="left", padx=(6, 0))
        ttk.Separator(top, orient="vertical").pack(side="left", fill="y", padx=8)
        self.state_label = ttk.Label(top, text="looking for the game…")
        self.state_label.pack(side="left")
        ttk.Button(top, text="Clear log", command=self._clear_log).pack(side="right")

        self.error_label = ttk.Label(self, foreground="#b00020", padding=(8, 0))
        self.error_label.pack(fill="x")

        body = ttk.PanedWindow(self, orient="horizontal")
        body.pack(fill="both", expand=True, padx=8, pady=(4, 8))

        left = ttk.Frame(body, width=330)
        body.add(left, weight=0)
        self._build_settings(left)

        central = ttk.Frame(body)
        body.add(central, weight=1)
        self._build_plan(central)

        log_frame = ttk.LabelFrame(self, text="Log", padding=4)
        log_frame.pack(fill="both", expand=False, padx=8, pady=(0, 8))
        self.log = ScrolledText(
            log_frame, height=10, font=("Consolas", 9), state="disabled", wrap="none"
        )
        self.log.pack(fill="both", expand=True)

    def _build_settings(self, parent: ttk.Frame) -> None:
        frame = ttk.LabelFrame(parent, text="Growth settings", padding=8)
        frame.pack(fill="x")

        self.monthly_gain = tk.IntVar(value=self.settings.monthly_gain)
        self.max_age = tk.IntVar(value=self.settings.max_age)
        self.age70 = tk.IntVar(value=self.settings.cap.age70)
        self.age80 = tk.IntVar(value=self.settings.cap.age80)
        self.age90 = tk.IntVar(value=self.settings.cap.age90)

        rows = [
            ("Monthly CA gain", self.monthly_gain, 1, 50),
            ("Max age (no growth at or above)", self.max_age, 0, 60),
            ("70% of PA through age", self.age70, 0, 60),
            ("80% of PA through age", self.age80, 0, 60),
            ("90% of PA through age", self.age90, 0, 60),
        ]
        for row, (label, variable, low, high) in enumerate(rows):
            ttk.Label(frame, text=label, wraplength=190).grid(
                row=row, column=0, sticky="w", pady=3, padx=(0, 8)
            )
            spin = ttk.Spinbox(
                frame,
                from_=low,
                to=high,
                textvariable=variable,
                width=7,
                command=self._settings_changed,
            )
            spin.grid(row=row, column=1, sticky="e", pady=3)
            spin.bind("<FocusOut>", lambda _event: self._settings_changed())
            spin.bind("<Return>", lambda _event: self._settings_changed())
        frame.columnconfigure(0, weight=1)

        ttk.Label(
            frame,
            text=(
                "The watcher starts by itself and writes the planned CA on each new in-game "
                "month. The preview runs once at startup and only reads."
            ),
            wraplength=280,
            foreground="#5f6368",
        ).grid(row=len(rows), column=0, columnspan=2, sticky="w", pady=(8, 0))

        self.settings_error = ttk.Label(frame, foreground="#b00020", wraplength=280)
        self.settings_error.grid(row=len(rows) + 1, column=0, columnspan=2, sticky="w")

    def _build_plan(self, parent: ttk.Frame) -> None:
        self.plan_heading = ttk.Label(parent, text="Planned changes", font=(FONT[0], 12, "bold"))
        self.plan_heading.pack(anchor="w")
        self.plan_meta = ttk.Label(parent, foreground="#5f6368")
        self.plan_meta.pack(anchor="w")
        ttk.Separator(parent).pack(fill="x", pady=4)

        self.empty_label = ttk.Label(
            parent, text="Waiting for the game. The preview runs once the window connects."
        )
        self.empty_label.pack(anchor="w", pady=8)

        columns = ("name", "age", "ca", "new", "pa", "cap")
        self.plan_table = ttk.Treeview(parent, columns=columns, show="headings", height=20)
        headings = {
            "name": "Name",
            "age": "Age",
            "ca": "CA",
            "new": "New CA",
            "pa": "PA",
            "cap": "Cap",
        }
        widths = {"name": 250, "age": 60, "ca": 60, "new": 70, "pa": 60, "cap": 60}
        for column in columns:
            self.plan_table.heading(column, text=headings[column])
            self.plan_table.column(column, width=widths[column], anchor="w" if column == "name" else "e")
        scroll = ttk.Scrollbar(parent, orient="vertical", command=self.plan_table.yview)
        self.plan_table.configure(yscrollcommand=scroll.set)
        self.plan_table.pack(side="left", fill="both", expand=True)
        scroll.pack(side="right", fill="y")

    # 事件 ---------------------------------------------------------------

    def _preview(self) -> None:
        self.worker.send(Preview(copy.deepcopy(self.settings)))

    def _settings_changed(self) -> None:
        try:
            self.settings.monthly_gain = int(self.monthly_gain.get())
            self.settings.max_age = int(self.max_age.get())
            self.settings.cap.age70 = int(self.age70.get())
            self.settings.cap.age80 = int(self.age80.get())
            self.settings.cap.age90 = int(self.age90.get())
        except (tk.TclError, ValueError):
            self.settings_error.configure(text="Settings must be whole numbers.")
            return
        try:
            self.settings.validate()
        except ValueError as error:
            self.settings_error.configure(text=str(error))
            return
        self.settings_error.configure(text="")
        if self.settings != self.sent_settings:
            self.sent_settings = copy.deepcopy(self.settings)
            self.worker.send(UpdateSettings(copy.deepcopy(self.settings)))

    def _poll(self) -> None:
        while True:
            try:
                event = self.worker.events.get_nowait()
            except queue.Empty:
                break
            self._on_event(event)
        if not self._closing:
            self._poll_id = self.after(200, self._poll)

    def _on_event(self, event: object) -> None:
        if isinstance(event, LogEvent):
            self._push_log(event.text)
        elif isinstance(event, ConnectedEvent):
            if event.ok:
                self.connected = True
                self.error = None
                self._push_log("Connected.")
                for line in event.message.splitlines():
                    self._push_log(line)
            else:
                self.connected = False
                self.running = False
                self.plan = None
                self._push_log(f"Connect failed: {event.message}")
                self.error = event.message
        elif isinstance(event, PlanEvent):
            if event.view is not None:
                self.error = None
                self.plan = event.view
            elif event.error is not None:
                self._push_log(f"Plan failed: {event.error}")
                self.error = event.error
        elif isinstance(event, RunningEvent):
            self.running = event.running
        self._refresh()

    def _refresh(self) -> None:
        self.preview_button.configure(state="normal" if self.connected else "disabled")
        if self.running:
            self.state_label.configure(text="watching the in-game month", foreground="#1a7f37")
        elif self.connected:
            self.state_label.configure(
                text="connected; waiting for a save to watch", foreground=""
            )
        else:
            self.state_label.configure(text="looking for the game…", foreground="")
        self.error_label.configure(text=self.error or "")
        self._refresh_plan()

    def _refresh_plan(self) -> None:
        plan = self.plan
        if plan is None:
            self.plan_heading.configure(text="Planned changes")
            self.plan_meta.configure(text="")
            self.empty_label.configure(
                text="Waiting for the game. The preview runs once the window connects."
            )
            self.empty_label.pack(anchor="w", pady=8, before=self.plan_table)
            for item in self.plan_table.get_children():
                self.plan_table.delete(item)
            return

        heading = "Settlement changes" if plan.written else "Planned changes"
        self.plan_heading.configure(text=f"{heading}: {len(plan.changes)}")
        meta = f"{plan.considered} players in the controlled teams"
        if plan.date:
            meta += f" · in-game date {plan.date}"
        self.plan_meta.configure(text=meta)
        self.empty_label.pack_forget()
        for item in self.plan_table.get_children():
            self.plan_table.delete(item)
        if not plan.changes:
            self.empty_label.configure(text="No player can grow on the next settlement.")
            self.empty_label.pack(anchor="w", pady=8, before=self.plan_table)
            return
        for change in plan.changes:
            self._add_change(change)

    def _add_change(self, change: GrowthChange) -> None:
        age = "-" if change.age is None else f"{change.age:.1f}"
        self.plan_table.insert(
            "",
            "end",
            values=(change.name, age, change.ca, change.new_ca, change.pa, change.cap),
        )

    # 日志和对话框 --------------------------------------------------------

    def _push_log(self, line: str) -> None:
        self._log_lines.append(line)
        if len(self._log_lines) > MOST_LOG_LINES:
            del self._log_lines[: len(self._log_lines) - MOST_LOG_LINES]
            self._rewrite_log()
            return
        self.log.configure(state="normal")
        self.log.insert("end", line + "\n")
        self.log.see("end")
        self.log.configure(state="disabled")

    def _rewrite_log(self) -> None:
        self.log.configure(state="normal")
        self.log.delete("1.0", "end")
        self.log.insert("end", "\n".join(self._log_lines) + "\n")
        self.log.see("end")
        self.log.configure(state="disabled")

    def _clear_log(self) -> None:
        self._log_lines.clear()
        self._rewrite_log()

    def _show_rules(self) -> None:
        dialog = tk.Toplevel(self)
        dialog.title("Growth rules")
        dialog.geometry("520x520")
        text = ScrolledText(dialog, wrap="word", font=FONT, padx=10, pady=10)
        text.pack(fill="both", expand=True)
        text.insert("1.0", self._rules_text())
        text.configure(state="disabled")

    def _rules_text(self) -> str:
        settings = self.settings
        cap = settings.cap
        return (
            "Players of the human manager's clubs are checked automatically. The preview only "
            "reads; the watcher writes when the in-game month changes.\n\n"
            "One settlement\n"
            f"Adds {settings.monthly_gain} CA to each player who can grow, once per in-game month; "
            "not on start and not on a save load.\n\n"
            "Age cap (share of PA)\n"
            f"Age {cap.age70}.0 and below: 70% of PA\n"
            f"Age {cap.age70}.1 to {cap.age80}.0: 80% of PA\n"
            f"Age {cap.age80}.1 to {cap.age90}.0: 90% of PA\n"
            f"Age {cap.age90}.1 and above: PA itself (100%)\n\n"
            f"Each age is the last one at its share: exactly {cap.age70}.0 takes 70%, and "
            f"{cap.age70}.1 already 80%. The cap does not interpolate.\n\n"
            "Other limits\n"
            f"No growth at or above {settings.max_age} years old.\n"
            "CA and PA must be 1 to 200, and CA must not be above PA.\n"
            "A player at his PA does not grow.\n"
            "If CA + the monthly gain would pass the cap, that player is skipped; CA is not "
            "clamped.\n\n"
            "Save loads\n"
            "Only the game's save-load counter resets the watch. A backward in-game date without "
            "a save load writes nothing and is ignored.\n\n"
            "Editing\n"
            "Settings apply to the next preview and the next settlement. Settings are saved when "
            "the window closes."
        )

    # 关闭 ---------------------------------------------------------------

    def _close(self) -> None:
        self._closing = True
        if self._poll_id is not None:
            self.after_cancel(self._poll_id)
            self._poll_id = None
        try:
            if self.settings != self.loaded_settings:
                self.settings.validate()
                settings = copy.deepcopy(self.settings)
                update_settings(lambda saved: _copy_growth_fields(saved, settings))
        except (ValueError, OSError):
            pass
        self.worker.stop()
        self.destroy()


def _copy_growth_fields(saved: GrowthSettings, settings: GrowthSettings) -> None:
    """只保存增长窗口负责的字段，避免覆盖阵容窗口写入的阵型。"""
    saved.monthly_gain = settings.monthly_gain
    saved.max_age = settings.max_age
    saved.cap = copy.deepcopy(settings.cap)


def main() -> None:
    GrowthApp().mainloop()


if __name__ == "__main__":
    main()
