"""增长参数对话框。"""

from __future__ import annotations

import tkinter as tk
from tkinter import ttk
from typing import TYPE_CHECKING

from . import boost
from .boost import AbilityAges
from .ui import center_window

if TYPE_CHECKING:
    from .app import App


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
        buttons.grid(
            row=len(rows) + 1, column=0, columnspan=2, sticky="e", pady=(12, 0)
        )
        ttk.Button(buttons, text="Cancel", command=self.destroy).pack(side="right")
        ttk.Button(buttons, text="OK", command=self._on_ok).pack(
            side="right", padx=(0, 6)
        )

        self.bind("<Return>", lambda _event: self._on_ok())
        self.bind("<Escape>", lambda _event: self.destroy())
        center_window(self, parent)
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
