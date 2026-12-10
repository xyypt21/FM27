"""Tkinter 界面：预览下一个月会加多少 CA，确认写入，并按月份自动监视。"""

from __future__ import annotations

import argparse
import tkinter as tk
from collections.abc import Callable, Iterable, Sequence
from datetime import datetime
from pathlib import Path
from tkinter import messagebox, ttk

from . import boost
from .boost import AbilityAges
from .bridge import Bridge, BridgeError
from .model import Change, Observation, Player, Status, WriteResult
from .monitor import MonthAction, MonthError, compare

# 和原来的 fm27-month-ca 保持一致，轮询间隔写死 10 秒。
POLL_INTERVAL_MS = 10_000


def same_state(left: Status | None, right: Status | None) -> bool:
    """比较日期和存档计数；写权限和界面刷新不影响判断。"""
    if left is None or right is None:
        return False
    before = Observation.from_status(left)
    now = Observation.from_status(right)
    return before is not None and before == now


class App(tk.Tk):
    """主窗口：只读预览、确认写入和月份监视。"""

    def __init__(self, executable: str | Path | None = None) -> None:
        super().__init__()
        self.title("FM27 CA")
        self.geometry("1020x680")
        self.minsize(800, 520)

        self._executable = executable
        self._bridge: Bridge | None = None
        self._watching = False
        self._watch_job: str | None = None
        self._baseline: Observation | None = None
        self._pending_changes: tuple[Change, ...] = ()
        self._pending_status: Status | None = None

        self._status_var = tk.StringVar(value="Disconnected")
        self._message_var = tk.StringVar(
            value="Build the bridge, start FM27, then connect."
        )
        self._delta_var = tk.IntVar(value=1)
        self._growth_var = tk.IntVar(value=24)
        self._ninety_var = tk.IntVar(value=22)
        self._eighty_var = tk.IntVar(value=20)
        self._seventy_var = tk.IntVar(value=18)
        self._auto_write = tk.BooleanVar(value=False)

        self._build_layout()
        self.protocol("WM_DELETE_WINDOW", self._on_close)

    def _build_layout(self) -> None:
        outer = ttk.Frame(self, padding=10)
        outer.pack(fill="both", expand=True)

        header = ttk.Frame(outer)
        header.pack(fill="x")

        ttk.Button(header, text="Connect", command=self._on_connect).pack(side="left")
        ttk.Button(header, text="Disconnect", command=self._on_disconnect).pack(
            side="left", padx=(6, 0)
        )
        ttk.Button(header, text="Refresh status", command=self._on_status).pack(
            side="left", padx=(6, 0)
        )
        ttk.Button(header, text="Load players", command=self._on_players).pack(
            side="left", padx=(6, 0)
        )
        ttk.Label(header, textvariable=self._status_var).pack(side="right")

        settings = ttk.LabelFrame(outer, text="Growth settings", padding=8)
        settings.pack(fill="x", pady=(10, 0))

        ttk.Label(settings, text="Delta").grid(row=0, column=0, sticky="w")
        ttk.Spinbox(
            settings, from_=1, to=200, width=6, textvariable=self._delta_var
        ).grid(row=0, column=1, padx=(4, 14))

        for column, (label, variable) in enumerate(
            (
                ("Growth age", self._growth_var),
                ("90% age", self._ninety_var),
                ("80% age", self._eighty_var),
                ("70% age", self._seventy_var),
            ),
            start=2,
        ):
            ttk.Label(settings, text=label).grid(row=0, column=column * 2, sticky="w")
            ttk.Spinbox(
                settings, from_=1, to=100, width=5, textvariable=variable
            ).grid(row=0, column=column * 2 + 1, padx=(4, 14))

        ttk.Button(settings, text="Preview CA", command=self._on_preview).grid(
            row=0, column=12, padx=(6, 0)
        )
        ttk.Button(settings, text="Write changes", command=self._on_write).grid(
            row=0, column=13, padx=(6, 0)
        )

        ttk.Checkbutton(
            settings, text="Auto-write on month change", variable=self._auto_write
        ).grid(row=1, column=0, columnspan=3, sticky="w", pady=(8, 0))
        self._start_button = ttk.Button(
            settings, text="Start watching", command=self._on_start_watch
        )
        self._start_button.grid(row=1, column=3, padx=(6, 0), pady=(8, 0))
        self._stop_button = ttk.Button(
            settings, text="Stop watching", command=self._on_stop_watch
        )
        self._stop_button.grid(row=1, column=4, padx=(6, 0), pady=(8, 0))
        self._stop_button.state(["disabled"])

        self._notebook = ttk.Notebook(outer)
        self._notebook.pack(fill="both", expand=True, pady=(10, 0))

        players_tab = ttk.Frame(self._notebook)
        self._players_tree = self._make_table(
            players_tab,
            (
                ("uid", "UID", 110, "w"),
                ("name", "Name", 300, "w"),
                ("kind", "Type", 100, "w"),
                ("age", "Age", 70, "e"),
                ("ca", "CA", 70, "e"),
                ("pa", "PA", 70, "e"),
            ),
        )
        self._notebook.add(players_tab, text="Players")

        preview_tab = ttk.Frame(self._notebook)
        self._preview_tree = self._make_table(
            preview_tab,
            (
                ("uid", "UID", 110, "w"),
                ("name", "Name", 300, "w"),
                ("age", "Age", 70, "e"),
                ("ca", "CA", 70, "e"),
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

        ttk.Label(outer, textvariable=self._message_var).pack(fill="x", pady=(8, 0))

    def _make_table(
        self,
        parent: ttk.Frame,
        columns: tuple[tuple[str, str, int, str], ...],
    ) -> ttk.Treeview:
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

    def _on_connect(self) -> None:
        self._with_busy("Connecting...", self._connect)

    def _connect(self) -> None:
        self._stop_watch()
        if self._bridge is None:
            self._bridge = Bridge.start(self._executable)
        try:
            status = self._bridge.connect(writable=False)
            self._show_status(status)
            self._load_players()
            self._preview()
            self._log("connected in read-only mode")
        except (BridgeError, OSError, ValueError, KeyError, TypeError):
            self._close_bridge()
            self._show_status(None)
            self._clear_tables()
            raise

    def _on_disconnect(self) -> None:
        self._stop_watch()
        self._close_bridge()
        self._clear_tables()
        self._show_status(None)
        self._message_var.set("Disconnected")

    def _on_status(self) -> None:
        self._with_busy("Reading status...", self._refresh_status)

    def _on_players(self) -> None:
        self._with_busy("Reading players...", self._load_players)

    def _on_preview(self) -> None:
        self._with_busy("Planning changes...", self._preview)

    def _on_write(self) -> None:
        self._with_busy("Writing changes...", self._write_pending)

    def _on_start_watch(self) -> None:
        self._with_busy("Starting watch...", self._start_watch)

    def _on_stop_watch(self) -> None:
        self._stop_watch()
        self._log("watching stopped")

    def _with_busy(self, message: str, action: Callable[[], object]) -> None:
        self._message_var.set(message)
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

    def _refresh_status(self) -> Status:
        status = self._require_bridge().status()
        self._show_status(status)
        self._message_var.set(
            f"Date {status.game_date or 'unknown'}, loads {status.loads}"
        )
        return status

    def _load_players(self) -> tuple[Player, ...]:
        players = self._require_bridge().players()
        self._fill(
            self._players_tree,
            (
                (
                    player.uid,
                    player.name,
                    player.kind_text,
                    player.age_text,
                    player.current_ability,
                    player.potential_ability,
                )
                for player in players
            ),
        )
        self._message_var.set(f"{len(players)} players")
        return players

    def _preview(self) -> tuple[Change, ...]:
        status = self._refresh_status()
        changes = self._plan(status)
        self._message_var.set(f"{len(changes)} players would gain CA; nothing written")
        return changes

    def _plan(self, status: Status) -> tuple[Change, ...]:
        delta, ages = self._read_settings()
        players = self._require_bridge().players()
        changes = boost.plan(players, delta, ages)
        self._fill_preview(changes)
        self._pending_changes = changes
        self._pending_status = status
        self._notebook.select(1)
        return changes

    def _fill_preview(self, changes: Iterable[Change]) -> None:
        self._fill(
            self._preview_tree,
            (
                (
                    change.uid,
                    change.name,
                    change.age_text,
                    change.current_ability,
                    change.new_ca,
                    change.potential_ability,
                )
                for change in changes
            ),
        )

    def _write_pending(self) -> WriteResult:
        bridge = self._require_bridge()
        changes = self._pending_changes
        expected = self._pending_status
        if not changes or expected is None:
            raise RuntimeError("preview first; there is nothing to write")

        status = bridge.status()
        self._show_status(status)
        if not same_state(status, expected):
            self._clear_pending()
            raise RuntimeError("the game state changed since the preview; preview again")

        if not status.writable:
            status = bridge.connect(writable=True)
            self._show_status(status)
            if not same_state(status, expected):
                self._clear_pending()
                raise RuntimeError(
                    "the game state changed while opening for writing; preview again"
                )

        result = bridge.write_ca(changes)
        if result.written:
            self._log(f"wrote CA for {len(result.written)} players")
        if result.failed:
            self._clear_pending()
            reasons = "; ".join(
                f"{item.uid}: {item.reason}" for item in result.failed[:3]
            )
            raise RuntimeError(f"{len(result.failed)} writes failed: {reasons}")

        self._clear_pending()
        self._message_var.set(f"Wrote CA for {len(result.written)} players")
        self._load_players_quietly()
        return result

    def _load_players_quietly(self) -> None:
        try:
            bridge = self._require_bridge()
            players = bridge.players()
        except (BridgeError, OSError, KeyError, TypeError) as error:
            self._log(f"could not refresh players: {error}")
            return
        self._fill(
            self._players_tree,
            (
                (
                    player.uid,
                    player.name,
                    player.age_text,
                    player.current_ability,
                    player.potential_ability,
                )
                for player in players
            ),
        )

    def _start_watch(self) -> None:
        if self._watching:
            return
        bridge = self._require_bridge()
        if self._auto_write.get():
            status = bridge.status()
            if not status.writable:
                status = bridge.connect(writable=True)
                self._show_status(status)
            self._log("auto-write is on; opened a writable session")
        self._watching = True
        self._baseline = None
        self._start_button.state(["disabled"])
        self._stop_button.state(["!disabled"])
        self._log("watching started; polling every 10 seconds")
        self._schedule_watch(0)

    def _stop_watch(self) -> None:
        self._watching = False
        if self._watch_job is not None:
            self.after_cancel(self._watch_job)
            self._watch_job = None
        self._start_button.state(["!disabled"])
        self._stop_button.state(["disabled"])

    def _schedule_watch(self, delay_ms: int = POLL_INTERVAL_MS) -> None:
        if not self._watching:
            return
        self._watch_job = self.after(delay_ms, self._watch_tick)

    def _watch_tick(self) -> None:
        self._watch_job = None
        if not self._watching:
            return
        try:
            status = self._require_bridge().status()
            self._show_status(status)
            now = Observation.from_status(status)
            if now is None:
                self._message_var.set("waiting for the in-game date")
                return

            if self._baseline is None:
                self._baseline = now
                self._log(f"watching from {now.label()}")
                return

            action = compare(self._baseline, now)
            self._baseline = now
            if action is MonthAction.LOADED:
                self._log(f"save loaded; baseline reset to {now.label()}")
            elif action is MonthAction.ADVANCED:
                changes = self._plan(status)
                self._log(
                    f"{now.label()}: month advanced; "
                    f"{len(changes)} players would gain CA"
                )
                if self._auto_write.get():
                    self._write_pending()
                    self._log(f"{now.label()}: wrote CA automatically")
                else:
                    self._stop_watch()
                    self._log("preview ready; press Write changes")
        except (
            BridgeError,
            OSError,
            ValueError,
            KeyError,
            TypeError,
            MonthError,
            RuntimeError,
        ) as error:
            self._stop_watch()
            self._show_error(error)
        finally:
            self._schedule_watch()

    def _read_settings(self) -> tuple[int, AbilityAges]:
        return self._read_int(self._delta_var, "Delta"), AbilityAges(
            growth_age=self._read_int(self._growth_var, "Growth age"),
            ninety_age=self._read_int(self._ninety_var, "90% age"),
            eighty_age=self._read_int(self._eighty_var, "80% age"),
            seventy_age=self._read_int(self._seventy_var, "70% age"),
        )

    @staticmethod
    def _read_int(variable: tk.IntVar, label: str) -> int:
        try:
            return int(variable.get())
        except (tk.TclError, ValueError) as error:
            raise ValueError(f"{label} must be an integer") from error

    def _require_bridge(self) -> Bridge:
        if self._bridge is None:
            raise BridgeError("connect to the game first")
        return self._bridge

    def _clear_pending(self) -> None:
        self._pending_changes = ()
        self._pending_status = None

    def _show_status(self, status: Status | None) -> None:
        if status is None or not status.connected:
            self._status_var.set("Disconnected")
            return
        loads = "unknown" if status.loads is None else str(status.loads)
        mode = "read-write" if status.writable else "read-only"
        self._status_var.set(
            f"Connected | {status.game_date or 'unknown date'} | loads {loads} | {mode}"
        )

    def _fill(
        self,
        tree: ttk.Treeview,
        rows: Iterable[Sequence[object]],
    ) -> None:
        for item in tree.get_children():
            tree.delete(item)
        for row in rows:
            tree.insert("", "end", values=row)

    def _clear_tables(self) -> None:
        for tree in (self._players_tree, self._preview_tree):
            for item in tree.get_children():
                tree.delete(item)
        self._clear_pending()

    def _log(self, message: str) -> None:
        stamp = datetime.now().strftime("%H:%M:%S")
        self._log_text.configure(state="normal")
        self._log_text.insert("end", f"{stamp}  {message}\n")
        self._log_text.see("end")
        self._log_text.configure(state="disabled")

    def _show_error(self, error: Exception) -> None:
        text = str(error)
        if "the club at 0x0 is not a club" in text or "the training manager was not found" in text:
            text += "\n\nLoad a save and continue the game, then press Connect again."
        self._message_var.set(text)
        self._log(f"error: {text}")
        messagebox.showerror("FM27 CA", text, parent=self)

    def _close_bridge(self) -> None:
        if self._bridge is not None:
            self._bridge.close()
            self._bridge = None

    def _on_close(self) -> None:
        try:
            self._stop_watch()
            self._close_bridge()
        finally:
            self.destroy()


def main() -> None:
    parser = argparse.ArgumentParser(description="FM27 CA preview and monthly monitor")
    parser.add_argument(
        "--bridge",
        type=Path,
        help="path to fm27-bridge.exe; defaults to target/debug or FM27_BRIDGE",
    )
    arguments = parser.parse_args()
    App(arguments.bridge).mainloop()
