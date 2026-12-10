"""Tkinter 只读预览：连接游戏、查看名单、计算下一个月会加多少 CA。"""

from __future__ import annotations

import argparse
import tkinter as tk
from collections.abc import Callable, Iterable, Sequence
from pathlib import Path
from tkinter import messagebox, ttk

from .bridge import Bridge, BridgeError
from .model import Change, Player, Status


class App(tk.Tk):
    """主窗口；这一步只读，不提供任何写入按钮。"""

    def __init__(self, executable: str | Path | None = None) -> None:
        super().__init__()
        self.title("FM27 CA Preview")
        self.geometry("980x620")
        self.minsize(760, 460)

        self._executable = executable
        self._bridge: Bridge | None = None

        self._status_var = tk.StringVar(value="Disconnected")
        self._message_var = tk.StringVar(value="Build the bridge, start FM27, then connect.")
        self._delta_var = tk.IntVar(value=1)
        self._growth_var = tk.IntVar(value=24)
        self._ninety_var = tk.IntVar(value=22)
        self._eighty_var = tk.IntVar(value=20)
        self._seventy_var = tk.IntVar(value=18)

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

        settings = ttk.LabelFrame(outer, text="Plan settings", padding=8)
        settings.pack(fill="x", pady=(10, 0))

        ttk.Label(settings, text="Delta").pack(side="left")
        ttk.Spinbox(
            settings,
            from_=1,
            to=200,
            width=6,
            textvariable=self._delta_var,
        ).pack(side="left", padx=(4, 14))

        for label, variable in (
            ("Growth age", self._growth_var),
            ("90% age", self._ninety_var),
            ("80% age", self._eighty_var),
            ("70% age", self._seventy_var),
        ):
            ttk.Label(settings, text=label).pack(side="left")
            ttk.Spinbox(
                settings,
                from_=1,
                to=100,
                width=5,
                textvariable=variable,
            ).pack(side="left", padx=(4, 14))

        ttk.Button(settings, text="Preview CA", command=self._on_preview).pack(
            side="right"
        )

        self._notebook = ttk.Notebook(outer)
        self._notebook.pack(fill="both", expand=True, pady=(10, 0))

        players_tab = ttk.Frame(self._notebook)
        self._players_tree = self._make_table(
            players_tab,
            (
                ("uid", "UID", 110, "w"),
                ("name", "Name", 320, "w"),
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

        ttk.Label(outer, textvariable=self._message_var).pack(
            fill="x", pady=(8, 0)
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

    def _on_connect(self) -> None:
        self._with_busy("Connecting...", self._connect)

    def _connect(self) -> None:
        if self._bridge is None:
            self._bridge = Bridge.start(self._executable)
        try:
            status = self._bridge.connect(writable=False)
            self._show_status(status)
            self._load_players()
            self._preview()
        except (BridgeError, OSError, ValueError, KeyError, TypeError):
            self._close_bridge()
            self._show_status(None)
            self._clear_tables()
            raise

    def _on_disconnect(self) -> None:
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

    def _with_busy(self, message: str, action: Callable[[], object]) -> None:
        self._message_var.set(message)
        self.configure(cursor="watch")
        self.update_idletasks()
        try:
            action()
        except (BridgeError, OSError, ValueError, KeyError, TypeError) as error:
            self._show_error(error)
        finally:
            self.configure(cursor="")
            self.update_idletasks()

    def _refresh_status(self) -> Status:
        status = self._require_bridge().status()
        self._show_status(status)
        self._message_var.set(f"Date {status.game_date or 'unknown'}, loads {status.loads}")
        return status

    def _load_players(self) -> tuple[Player, ...]:
        players = self._require_bridge().players()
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
        self._message_var.set(f"{len(players)} players")
        return players

    def _preview(self) -> tuple[Change, ...]:
        delta, ages = self._read_settings()
        changes = self._require_bridge().plan(delta, ages)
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
        self._notebook.select(1)
        self._message_var.set(f"{len(changes)} players would gain CA; nothing written")
        return changes

    def _read_settings(self) -> tuple[int, dict[str, int]]:
        return self._read_int(self._delta_var, "Delta"), {
            "growth_age": self._read_int(self._growth_var, "Growth age"),
            "ninety_age": self._read_int(self._ninety_var, "90% age"),
            "eighty_age": self._read_int(self._eighty_var, "80% age"),
            "seventy_age": self._read_int(self._seventy_var, "70% age"),
        }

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

    def _show_error(self, error: Exception) -> None:
        text = str(error)
        if "the club at 0x0 is not a club" in text or "the training manager was not found" in text:
            text += "\n\nLoad a save and continue the game, then press Connect again."
        self._message_var.set(text)
        messagebox.showerror("FM27 CA Preview", text, parent=self)

    def _close_bridge(self) -> None:
        if self._bridge is not None:
            self._bridge.close()
            self._bridge = None

    def _on_close(self) -> None:
        try:
            self._close_bridge()
        finally:
            self.destroy()


def main() -> None:
    parser = argparse.ArgumentParser(description="Read-only FM27 CA preview")
    parser.add_argument(
        "--bridge",
        type=Path,
        help="path to fm27-bridge.exe; defaults to target/debug or FM27_BRIDGE",
    )
    arguments = parser.parse_args()
    App(arguments.bridge).mainloop()
