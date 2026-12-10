"""Tkinter 界面：自动连接游戏，预览下一个月会加多少 CA，并按月份自动监视。"""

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


class GrowthSettingsDialog(tk.Toplevel):
    """编辑 Delta 和四个年龄档；按 OK 时校验并写回主窗口。"""

    def __init__(self, parent: "App") -> None:
        super().__init__(parent)
        self.title("Growth settings")
        self.resizable(False, False)
        self.transient(parent)
        self._parent = parent

        delta, ages = parent.settings()
        self._delta = tk.IntVar(value=delta)
        self._growth = tk.IntVar(value=ages.growth_age)
        self._ninety = tk.IntVar(value=ages.ninety_age)
        self._eighty = tk.IntVar(value=ages.eighty_age)
        self._seventy = tk.IntVar(value=ages.seventy_age)
        self._error = tk.StringVar()

        body = ttk.Frame(self, padding=12)
        body.pack(fill="both", expand=True)

        rows = (
            ("Delta", self._delta, 1, 200),
            ("Growth age", self._growth, 1, 100),
            ("90% age", self._ninety, 1, 100),
            ("80% age", self._eighty, 1, 100),
            ("70% age", self._seventy, 1, 100),
        )
        for row, (label, variable, minimum, maximum) in enumerate(rows):
            ttk.Label(body, text=label).grid(row=row, column=0, sticky="w", pady=2)
            ttk.Spinbox(
                body,
                from_=minimum,
                to=maximum,
                width=8,
                textvariable=variable,
            ).grid(row=row, column=1, sticky="w", padx=(10, 0), pady=2)

        tk.Label(body, textvariable=self._error, fg="red", anchor="w").grid(
            row=len(rows), column=0, columnspan=2, sticky="w", pady=(6, 0)
        )

        buttons = ttk.Frame(body)
        buttons.grid(row=len(rows) + 1, column=0, columnspan=2, sticky="e", pady=(12, 0))
        ttk.Button(buttons, text="Cancel", command=self.destroy).pack(side="right")
        ttk.Button(buttons, text="OK", command=self._on_ok).pack(
            side="right", padx=(0, 6)
        )

        self.bind("<Return>", lambda _event: self._on_ok())
        self.bind("<Escape>", lambda _event: self.destroy())
        self._center(parent)
        self.grab_set()

    def _on_ok(self) -> None:
        try:
            delta = self._read_int(self._delta, "Delta")
            ages = AbilityAges(
                growth_age=self._read_int(self._growth, "Growth age"),
                ninety_age=self._read_int(self._ninety, "90% age"),
                eighty_age=self._read_int(self._eighty, "80% age"),
                seventy_age=self._read_int(self._seventy, "70% age"),
            )
            boost.validate_boost(delta, ages)
        except ValueError as error:
            self._error.set(str(error))
            return
        self._parent.apply_settings(delta, ages)
        self.destroy()

    @staticmethod
    def _read_int(variable: tk.IntVar, label: str) -> int:
        try:
            return int(variable.get())
        except (tk.TclError, ValueError) as error:
            raise ValueError(f"{label} must be an integer") from error

    def _center(self, parent: tk.Misc) -> None:
        self.update_idletasks()
        x = parent.winfo_rootx() + (parent.winfo_width() - self.winfo_width()) // 2
        y = parent.winfo_rooty() + (parent.winfo_height() - self.winfo_height()) // 2
        self.geometry(f"+{max(x, 0)}+{max(y, 0)}")


class App(tk.Tk):
    """主窗口：自动连接、只读预览、确认写入和月份监视。"""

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
        self._players_loaded = False
        self._last_watch_error: str | None = None
        self._player_count = 0
        self._preview_count = 0
        self._delta = 1
        self._ages = AbilityAges(
            growth_age=24,
            ninety_age=22,
            eighty_age=20,
            seventy_age=18,
        )

        self._status_var = tk.StringVar(value="Connecting...")
        self._message_var = tk.StringVar(value="Waiting for FM27; retrying every 10 seconds.")
        self._counts_var = tk.StringVar(value="Players 0 | Preview 0")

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

        footer = ttk.Frame(outer)
        footer.pack(fill="x", pady=(8, 0))
        ttk.Label(footer, textvariable=self._counts_var).pack(side="left")
        ttk.Label(footer, textvariable=self._message_var).pack(
            side="left", padx=(12, 0), fill="x", expand=True
        )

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

    def _startup(self) -> None:
        self._log("starting; auto-connecting to the game")
        self._watching = True
        self._schedule_watch(0)

    def _on_refresh(self) -> None:
        self._with_busy("Reading status...", self._refresh)

    def _on_settings(self) -> None:
        GrowthSettingsDialog(self)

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

    def _ensure_bridge(self) -> Bridge:
        if self._bridge is not None:
            return self._bridge
        bridge = Bridge.start(self._executable)
        try:
            status = bridge.connect(writable=False)
        except Exception:
            bridge.close()
            raise
        self._bridge = bridge
        self._players_loaded = False
        self._show_status(status)
        self._log("connected in read-only mode")
        return bridge

    def _refresh(self) -> tuple[Player, ...]:
        self._ensure_bridge()
        status = self._refresh_status()
        players = self._load_players()
        changes = self._plan(status, players)
        self._message_var.set(
            f"{len(players)} players; {len(changes)} would gain CA; "
            f"date {status.game_date or 'unknown'}, loads {status.loads}"
        )
        return players

    def _refresh_status(self) -> Status:
        status = self._require_bridge().status()
        self._show_status(status)
        self._message_var.set(
            f"Date {status.game_date or 'unknown'}, loads {status.loads}"
        )
        return status

    def _load_players(self) -> tuple[Player, ...]:
        players = self._require_bridge().players()
        self._show_players(players)
        self._players_loaded = True
        self._message_var.set(f"{len(players)} players")
        return players

    def _show_players(self, players: Iterable[Player]) -> None:
        ordered = sorted(players, key=lambda player: (player.age, player.name.casefold()))
        self._player_count = len(ordered)
        self._update_counts()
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
                for player in ordered
            ),
        )

    def _plan(
        self,
        status: Status,
        players: Iterable[Player] | None = None,
    ) -> tuple[Change, ...]:
        if players is None:
            players = self._require_bridge().players()
        changes = boost.plan(players, self._delta, self._ages)
        self._fill_preview(changes)
        self._pending_changes = changes
        self._pending_status = status
        self._notebook.select(1)
        return changes

    def _fill_preview(self, changes: Iterable[Change]) -> None:
        ordered = sorted(
            changes, key=lambda change: (change.age, change.name.casefold())
        )
        self._preview_count = len(ordered)
        self._update_counts()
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
                for change in ordered
            ),
        )

    def _write_pending(self) -> WriteResult:
        self._ensure_bridge()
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
        self._fill_preview(())
        self._message_var.set(f"Wrote CA for {len(result.written)} players")
        self._load_players_quietly()
        return result

    def _load_players_quietly(self) -> None:
        try:
            players = self._require_bridge().players()
        except (BridgeError, OSError, KeyError, TypeError) as error:
            self._log(f"could not refresh players: {error}")
            return
        self._show_players(players)

    def _schedule_watch(self, delay_ms: int = POLL_INTERVAL_MS) -> None:
        if not self._watching:
            return
        self._watch_job = self.after(delay_ms, self._watch_tick)

    def _watch_tick(self) -> None:
        self._watch_job = None
        if not self._watching:
            return
        try:
            bridge = self._ensure_bridge()
            try:
                status = bridge.status()
            except (BridgeError, OSError):
                self._close_bridge()
                raise
            self._show_status(status)
            if not status.connected:
                self._close_bridge()
                self._log("game closed; reconnecting")
                self._message_var.set("the game closed; reconnecting")
                return
            now = Observation.from_status(status)
            if now is None:
                self._message_var.set("waiting for the in-game date")
                return

            if not self._players_loaded:
                players = self._load_players()
                self._log(f"loaded {len(players)} players")
                changes = self._plan(status, players)
                self._message_var.set(
                    f"{len(players)} players; {len(changes)} would gain CA"
                )

            if self._baseline is None:
                self._baseline = now
                self._log(f"watching from {now.label()}")
                return

            action = compare(self._baseline, now)
            self._baseline = now
            if action is MonthAction.LOADED:
                self._clear_pending()
                self._fill_preview(())
                players = self._load_players()
                self._log(
                    f"save loaded; reloaded {len(players)} players, "
                    f"baseline reset to {now.label()}"
                )
            elif action is MonthAction.ADVANCED:
                changes = self._plan(status)
                self._log(
                    f"{now.label()}: month advanced; "
                    f"{len(changes)} players would gain CA"
                )
                if changes:
                    self._write_pending()
                    self._log(f"{now.label()}: wrote CA automatically")
                else:
                    self._log(f"{now.label()}: no CA changes")
            self._last_watch_error = None
        except MonthError as error:
            self._baseline = None
            self._clear_pending()
            self._fill_preview(())
            self._log(f"month check failed: {error}; baseline reset")
        except (
            BridgeError,
            OSError,
            ValueError,
            KeyError,
            TypeError,
            RuntimeError,
        ) as error:
            message = str(error)
            if message != self._last_watch_error:
                self._log(f"watch error: {message}")
                self._last_watch_error = message
            self._message_var.set(message)
        finally:
            self._schedule_watch()

    def settings(self) -> tuple[int, AbilityAges]:
        return self._delta, self._ages

    def apply_settings(self, delta: int, ages: AbilityAges) -> None:
        self._delta = delta
        self._ages = ages
        self._log(
            "growth settings: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def _require_bridge(self) -> Bridge:
        if self._bridge is None:
            raise BridgeError("the game is not connected")
        return self._bridge

    def _clear_pending(self) -> None:
        self._pending_changes = ()
        self._pending_status = None

    def _update_counts(self) -> None:
        self._counts_var.set(
            f"Players {self._player_count} | Preview {self._preview_count}"
        )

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

    def _log(self, message: str) -> None:
        stamp = datetime.now().strftime("%H:%M:%S")
        self._log_text.configure(state="normal")
        self._log_text.insert("end", f"{stamp}  {message}\n")
        self._log_text.see("end")
        self._log_text.configure(state="disabled")

    def _show_error(self, error: Exception) -> None:
        text = str(error)
        if "the club at 0x0 is not a club" in text or "the training manager was not found" in text:
            text += "\n\nLoad a save and continue the game; the window reconnects automatically."
        self._message_var.set(text)
        self._log(f"error: {text}")
        messagebox.showerror("FM27 CA", text, parent=self)

    def _close_bridge(self) -> None:
        if self._bridge is not None:
            self._bridge.close()
            self._bridge = None
            self._players_loaded = False
            self._baseline = None

    def _on_close(self) -> None:
        try:
            self._watching = False
            if self._watch_job is not None:
                self.after_cancel(self._watch_job)
                self._watch_job = None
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
