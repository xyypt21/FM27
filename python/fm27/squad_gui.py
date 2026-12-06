"""FM27 阵容深度的独立窗口：ACA/APA、阵型留下的缺口，以及出售规则允许卖掉谁。

窗口自行连接，每 30 秒读取一次，并且只读取游戏；阵型和 ACA/APA 设置保存在
`%APPDATA%\\fm27-growth\\settings.toml`，与增长窗口共用。
"""

from __future__ import annotations

import copy
import queue
import tkinter as tk
from tkinter import ttk
from tkinter.scrolledtext import ScrolledText

from fm27.settings import (
    DEFAULT_FORMATION,
    GrowthSettings,
    load_settings,
    update_settings,
)
from fm27.squad import SquadEntry, formation_text, parse_formation, position_counts
from fm27.squad_worker import (
    ConnectedEvent,
    Refresh,
    ReportEvent,
    SquadWorker,
    StatusEvent,
    UpdateSettings,
)
from fm27.squad_view import SquadView

FONT = ("Microsoft YaHei UI", 9)
GAP_COLOR = "#b00020"
GOOD_COLOR = "#1a7f37"
MUTED_COLOR = "#5f6368"

#: 位置表的分组：门将、后卫、中场、前锋。15 个位置每个只出现一次。
POSITION_GROUPS: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("Keeper", ("GK", "SW")),
    ("Defence", ("DL", "DC", "DR", "WBL", "WBR")),
    ("Midfield", ("DM", "MC")),
    ("Attack", ("ML", "MR", "AML", "AMC", "AMR", "ST")),
)


class SquadApp(tk.Tk):
    def __init__(self) -> None:
        super().__init__()
        self.title("FM27 Squad Gaps")
        self.geometry("1120x780")
        self.minsize(900, 600)

        self.settings = load_settings()
        try:
            counts = position_counts(parse_formation(self.settings.formation))
        except ValueError:
            counts = position_counts(parse_formation(DEFAULT_FORMATION))
        # 保持 worker 手中的副本有效，并符合游戏中的位置顺序。
        self.settings.formation = formation_text(counts)
        self.count_vars: dict[str, tk.IntVar] = {
            position: tk.IntVar(value=value) for position, value in counts
        }
        self.view: SquadView | None = None
        self.status = "Looking for the game…"
        self.error: str | None = None
        self.settings_dirty = False
        self._closing = False
        self._poll_id: str | None = None

        self.worker = SquadWorker(copy.deepcopy(self.settings))
        self.worker.start()

        self._build()
        self.protocol("WM_DELETE_WINDOW", self._close)
        self._poll_id = self.after(200, self._poll)

    # 界面 ---------------------------------------------------------------

    def _build(self) -> None:
        style = ttk.Style(self)
        style.configure(".", font=FONT)
        style.configure("Treeview", rowheight=20, font=FONT)
        style.configure("Treeview.Heading", font=FONT)

        top = ttk.Frame(self, padding=(8, 6, 8, 0))
        top.pack(fill="x")
        ttk.Button(top, text="Refresh", command=lambda: self.worker.send(Refresh())).pack(
            side="left"
        )
        ttk.Button(top, text="Rules", command=self._show_rules).pack(side="left", padx=(6, 0))
        ttk.Button(top, text="ACA / APA settings", command=self._show_settings).pack(
            side="left", padx=(6, 0)
        )
        ttk.Separator(top, orient="vertical").pack(side="left", fill="y", padx=8)
        self.status_label = ttk.Label(top, text=self.status, foreground=MUTED_COLOR)
        self.status_label.pack(side="left", fill="x", expand=True)
        self.date_label = ttk.Label(top, text="", foreground=MUTED_COLOR, font=("Consolas", 9))
        self.date_label.pack(side="right")

        self.metrics_label = ttk.Label(self, padding=(8, 2))
        self.metrics_label.pack(fill="x")
        self.transfer_label = ttk.Label(self, foreground=GAP_COLOR, padding=(8, 0))
        self.transfer_label.pack(fill="x")

        body = ttk.PanedWindow(self, orient="horizontal")
        body.pack(fill="both", expand=True, padx=8, pady=(2, 8))

        positions = ttk.Frame(body)
        body.add(positions, weight=1)
        self._build_positions(positions)

        sell = ttk.Frame(body)
        body.add(sell, weight=1)
        self._build_sell(sell)

    def _build_positions(self, parent: ttk.Frame) -> None:
        header = ttk.Frame(parent)
        header.pack(fill="x")
        ttk.Label(header, text="Formation", font=(FONT[0], 10, "bold")).pack(side="left")
        self.starters_label = ttk.Label(header, font=(FONT[0], 10, "bold"))
        self.starters_label.pack(side="left", padx=(6, 8))
        ttk.Label(
            header, text="Starters editable · 0 = unused", foreground=MUTED_COLOR
        ).pack(side="left")
        self.formation_error = ttk.Label(parent, foreground=GAP_COLOR)
        self.formation_error.pack(fill="x")

        table = ttk.Frame(parent)
        table.pack(fill="both", expand=True, pady=(4, 2))
        headings = ("Pos", "Starters", "Filled", "High", "Low")
        for column, text in enumerate(headings):
            anchor = "w" if column == 0 else "e"
            ttk.Label(
                table,
                text=text,
                foreground=MUTED_COLOR,
                font=(FONT[0], 8, "bold"),
                anchor=anchor,
            ).grid(row=0, column=column, sticky="ew", padx=4)

        self.position_cells: dict[str, tuple[ttk.Label, ttk.Label, ttk.Label]] = {}
        row = 1
        for group, positions in POSITION_GROUPS:
            ttk.Label(
                table,
                text=group,
                foreground=MUTED_COLOR,
                font=(FONT[0], 8, "bold"),
            ).grid(row=row, column=0, columnspan=5, sticky="w", padx=4, pady=(6, 0))
            row += 1
            for position in positions:
                ttk.Label(table, text=position, font=(FONT[0], 9, "bold")).grid(
                    row=row, column=0, sticky="w", padx=4
                )
                spin = ttk.Spinbox(
                    table,
                    from_=0,
                    to=11,
                    width=5,
                    textvariable=self.count_vars[position],
                    command=self._apply_counts,
                )
                spin.grid(row=row, column=1, sticky="e", padx=4)
                spin.bind("<FocusOut>", lambda _event: self._apply_counts())
                spin.bind("<Return>", lambda _event: self._apply_counts())
                filled = ttk.Label(table, anchor="e", font=("Consolas", 9))
                high = ttk.Label(table, anchor="e", font=("Consolas", 9))
                low = ttk.Label(table, anchor="e", font=("Consolas", 9))
                filled.grid(row=row, column=2, sticky="ew", padx=4)
                high.grid(row=row, column=3, sticky="ew", padx=4)
                low.grid(row=row, column=4, sticky="ew", padx=4)
                self.position_cells[position] = (filled, high, low)
                row += 1
        for column in range(5):
            table.columnconfigure(column, weight=1 if column >= 1 else 0)

        self.needs_depth_label = ttk.Label(parent, wraplength=520)
        self.needs_depth_label.pack(fill="x", pady=(4, 0))
        self._refresh_formation()

    def _build_sell(self, parent: ttk.Frame) -> None:
        header = ttk.Frame(parent)
        header.pack(fill="x")
        ttk.Label(header, text="Sell candidates", font=(FONT[0], 10, "bold")).pack(side="left")
        self.sell_count_label = ttk.Label(header, foreground=MUTED_COLOR)
        self.sell_count_label.pack(side="left", padx=6)
        ttk.Label(header, text="oldest first", foreground=MUTED_COLOR).pack(side="right")

        columns = ("name", "age", "ca", "pa", "aca", "apa")
        self.sell_table = ttk.Treeview(parent, columns=columns, show="headings")
        headings = {
            "name": "Name",
            "age": "Age",
            "ca": "CA",
            "pa": "PA",
            "aca": "ACA",
            "apa": "APA",
        }
        widths = {"name": 170, "age": 50, "ca": 45, "pa": 45, "aca": 50, "apa": 50}
        for column in columns:
            self.sell_table.heading(column, text=headings[column])
            self.sell_table.column(
                column, width=widths[column], anchor="w" if column == "name" else "e"
            )
        scroll = ttk.Scrollbar(parent, orient="vertical", command=self.sell_table.yview)
        self.sell_table.configure(yscrollcommand=scroll.set)
        self.sell_table.pack(side="left", fill="both", expand=True, pady=(4, 0))
        scroll.pack(side="right", fill="y", pady=(4, 0))

    # 阵型 ---------------------------------------------------------------

    def _starters(self) -> int:
        return sum(variable.get() for variable in self.count_vars.values())

    def _apply_counts(self) -> None:
        try:
            starters = self._starters()
        except tk.TclError:
            return
        if starters != 11:
            self.formation_error.configure(
                text=(
                    f"Formation: the starters must add up to 11, not {starters}; "
                    "the previous formation stays in use"
                )
            )
            self._refresh_formation()
            return
        self.formation_error.configure(text="")
        ordered = [(position, self.count_vars[position].get()) for position in self.count_vars]
        self.settings.formation = formation_text(position_counts(ordered))
        self.worker.send(UpdateSettings(copy.deepcopy(self.settings)))
        self._refresh_formation()

    def _refresh_formation(self) -> None:
        try:
            starters = self._starters()
        except tk.TclError:
            starters = 0
        self.starters_label.configure(
            text=f"{starters}/11", foreground=GOOD_COLOR if starters == 11 else GAP_COLOR
        )

    # 事件 ---------------------------------------------------------------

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
        if isinstance(event, StatusEvent):
            self.status = event.text
        elif isinstance(event, ConnectedEvent):
            if not event.connected:
                self.view = None
        elif isinstance(event, ReportEvent):
            if event.view is not None:
                self.error = None
                self.view = event.view
            elif event.error is not None:
                self.error = event.error
        self._refresh()

    def _refresh(self) -> None:
        view = self.view
        if self.error:
            self.status_label.configure(text=self.error, foreground=GAP_COLOR)
            self.date_label.configure(text="")
        elif view is not None:
            self.status_label.configure(
                text=f"updated {view.updated}", foreground=MUTED_COLOR
            )
            self.date_label.configure(text=f"date {view.date or '-'}")
        else:
            self.status_label.configure(text=self.status, foreground=MUTED_COLOR)
            self.date_label.configure(text="")

        if view is not None:
            squad = view.squad
            floor = "-" if squad.floor is None else str(squad.floor)
            self.metrics_label.configure(
                text=(
                    f"players {view.players}   ·   in squad {squad.unique}   ·   "
                    f"floor {floor}   ·   loaned out {len(squad.loaned_out)}   ·   "
                    f"leaving {view.leaving}   ·   joining {view.joining}"
                )
            )
            if view.transfer_error:
                self.transfer_label.configure(
                    text=f"transfers not read: {view.transfer_error}"
                )
            else:
                self.transfer_label.configure(text="")
        else:
            self.metrics_label.configure(text="")
            self.transfer_label.configure(text="")

        self._refresh_positions()
        self._refresh_sell()
        self._refresh_formation()

    def _refresh_positions(self) -> None:
        view = self.view
        lines = {}
        if view is not None:
            lines = {line.position: line for line in view.squad.positions}
        for position, (filled, high, low) in self.position_cells.items():
            line = lines.get(position)
            if line is None:
                filled.configure(text="-")
                high.configure(text="-")
                low.configure(text="-")
                continue
            filled.configure(text=f"{line.count()}/{line.quota}")
            highest = line.highest_apa()
            weakest = line.weakest_apa()
            high.configure(text="-" if highest is None else str(highest))
            low.configure(text="-" if weakest is None else str(weakest))

        if view is None:
            self.needs_depth_label.configure(
                text="Needs depth: waiting for a game read", foreground=MUTED_COLOR
            )
            return
        gaps = [
            (line.position, line.gap_score, line.missing)
            for line in view.squad.positions
            if line.missing > 0
        ]
        gaps.sort(key=lambda gap: (-gap[1], gap[0]))
        if not gaps:
            self.needs_depth_label.configure(text="Needs depth: none", foreground=GOOD_COLOR)
        else:
            text = ", ".join(f"{position} {score} (x{missing})" for position, score, missing in gaps)
            self.needs_depth_label.configure(text=f"Needs depth: {text}", foreground=GAP_COLOR)

    def _refresh_sell(self) -> None:
        for item in self.sell_table.get_children():
            self.sell_table.delete(item)
        view = self.view
        if view is None:
            self.sell_count_label.configure(text="")
            return
        sales = view.squad.sell
        self.sell_count_label.configure(text=str(len(sales)))
        if not sales:
            self.sell_table.insert("", "end", values=("nobody", "", "", "", "", ""))
            return
        for sale in sales:
            player: SquadEntry = sale.player
            age = "-" if player.age is None else f"{player.age:.1f}"
            self.sell_table.insert(
                "",
                "end",
                values=(player.name, age, player.ca, player.pa, player.aca, player.apa),
            )

    # 规则和设置 ----------------------------------------------------------

    def _show_rules(self) -> None:
        dialog = tk.Toplevel(self)
        dialog.title("Squad rules")
        dialog.geometry("640x640")
        text = ScrolledText(dialog, wrap="word", font=FONT, padx=10, pady=10)
        text.pack(fill="both", expand=True)
        text.insert("1.0", self._rules_text())
        text.configure(state="disabled")

    def _rules_text(self) -> str:
        settings = self.settings
        return (
            "The window reads the human manager's clubs, their teams and B teams, and never "
            "writes to the game; it only writes the shared settings file. It reconnects every 3 "
            "seconds while the game is missing, reads the squad every 30 seconds, and Refresh "
            "reads at once.\n\n"
            "ACA and APA\n"
            f"CA after N years = round(CA + {settings.monthly_gain} × 12 × N), so "
            f"{settings.monthly_gain * 12} CA a year. An unknown age, or an age at or above "
            f"{settings.max_age}, is just CA.\n"
            f"APA = min(PA, CA after (max_age − age), CA after "
            f"{_number(settings.apa_shortfall_years)} years): never above PA, never past "
            f"{settings.max_age}, and at most {_number(settings.apa_shortfall_years)} years ahead.\n"
            f"ACA = max(CA, min(CA after {_number(settings.aca_growth_years)} years, the age cap, "
            f"APA)). The age cap is 70% × PA at age {settings.cap.age70} or younger, 80% × PA from "
            f"{settings.cap.age70}.1 through {settings.cap.age80}, 90% × PA from "
            f"{settings.cap.age80}.1 through {settings.cap.age90}, and PA itself from "
            f"{settings.cap.age90}.1 on.\n\n"
            "Depth\n"
            "Edit the Starters column. The counts must add up to 11; otherwise the previous "
            "formation stays in use. All 15 positions are shown, and a count of 0 leaves a "
            "position unused, needing nobody. The goalkeeper needs 2 players; every other used "
            "position needs 2 per starter plus 2.\n"
            "Players are ranked by ACA, then APA. A player fills every position he can play (a "
            "rating of 15 or more), so one player can hold several slots: Filled counts slots, "
            "while in squad counts distinct players.\n"
            "The floor is the highest APA in the lowest 20% of the filled slots, a player holding "
            "several positions counting once per slot. A filled player at or below the floor is "
            "weak, and a weak player is covered by a left-over player who can play the position "
            "with a higher APA, one cover per weak player.\n"
            "High and Low are the highest and lowest APA in the position. Needs depth at the "
            "bottom of the window scores every position short of depth: floor − APA + 1 for each "
            "weak player still without a cover, added up. The worst positions come first.\n\n"
            "Sell\n"
            f"Only a left-over player is listed: older than {settings.max_age}, or older than "
            f"{_number(settings.sell_age_or_default())} with an APA at or below the floor. An "
            "unknown age is never listed, and the list is oldest first.\n"
            "A player on the transfer list is left out, since his club is already selling him. A "
            "player on loan at another club is out of the squad, and so out of Sell; a player on "
            "loan here stays.\n"
            "A player with a transfer or loan away agreed is left out, and a player with one to "
            "the club agreed is added, as the game will have the squad on the day of the move. "
            "Depth and Sell share this list.\n\n"
            "Settings\n"
            "The formation and the ACA and APA parameters are stored in "
            "%APPDATA%\\fm27-growth\\settings.toml; the growth window shares that file. The "
            "formation is read at start and the last valid one is saved when this window closes; "
            "they can also be edited here under ACA / APA settings and are saved when this window "
            "closes."
        )

    def _show_settings(self) -> None:
        dialog = tk.Toplevel(self)
        dialog.title("ACA / APA settings")
        dialog.geometry("460x560")
        frame = ttk.Frame(dialog, padding=10)
        frame.pack(fill="both", expand=True)

        vars_: dict[str, tk.StringVar] = {
            "monthly_gain": tk.StringVar(value=str(self.settings.monthly_gain)),
            "max_age": tk.StringVar(value=str(self.settings.max_age)),
            "sell_age": tk.StringVar(value=str(round(self.settings.sell_age_or_default()))),
            "apa_shortfall_years": tk.StringVar(
                value=_number(self.settings.apa_shortfall_years)
            ),
            "aca_growth_years": tk.StringVar(value=_number(self.settings.aca_growth_years)),
            "age70": tk.StringVar(value=str(self.settings.cap.age70)),
            "age80": tk.StringVar(value=str(self.settings.cap.age80)),
            "age90": tk.StringVar(value=str(self.settings.cap.age90)),
        }
        labels = (
            ("monthly_gain", "CA gain per month"),
            ("max_age", "Max age (no growth at or above)"),
            ("sell_age", "Sell age (weak left-over players over this)"),
            ("apa_shortfall_years", "APA growth years"),
            ("aca_growth_years", "ACA growth years"),
            ("age70", "70% of PA through age"),
            ("age80", "80% of PA through age"),
            ("age90", "90% of PA through age"),
        )
        for row, (key, text) in enumerate(labels):
            ttk.Label(frame, text=text, wraplength=250).grid(
                row=row, column=0, sticky="w", pady=4, padx=(0, 10)
            )
            ttk.Entry(frame, textvariable=vars_[key], width=10).grid(
                row=row, column=1, sticky="e", pady=4
            )
        frame.columnconfigure(0, weight=1)

        ttk.Label(
            frame,
            text=(
                "These are the inputs of ACA and APA, shared with the growth window through "
                "settings.toml."
            ),
            foreground=MUTED_COLOR,
            wraplength=400,
        ).grid(row=len(labels), column=0, columnspan=2, sticky="w", pady=(8, 4))

        formulas = ttk.Label(frame, wraplength=400, justify="left")
        formulas.grid(row=len(labels) + 1, column=0, columnspan=2, sticky="w", pady=(4, 0))
        error = ttk.Label(frame, foreground=GAP_COLOR, wraplength=400)
        error.grid(row=len(labels) + 2, column=0, columnspan=2, sticky="w", pady=(6, 0))

        def refresh_formulas(settings: GrowthSettings) -> None:
            formulas.configure(
                text=(
                    f"CA after N years = CA + {settings.monthly_gain * 12} × N.\n"
                    f"APA = min(PA, CA at age {settings.max_age}, CA after "
                    f"{_number(settings.apa_shortfall_years)} years).\n"
                    f"ACA = max(CA, min(CA after {_number(settings.aca_growth_years)} years, "
                    "the age cap, APA)).\n"
                    f"Age cap: 70% through {settings.cap.age70}, 80% through "
                    f"{settings.cap.age80}, 90% through {settings.cap.age90}.\n"
                    f"Sell: over {settings.max_age}, or over "
                    f"{_number(settings.sell_age_or_default())} with APA at or below the floor."
                )
            )

        refresh_formulas(self.settings)

        def apply() -> None:
            try:
                candidate = copy.deepcopy(self.settings)
                candidate.monthly_gain = int(vars_["monthly_gain"].get())
                candidate.max_age = int(vars_["max_age"].get())
                candidate.sell_age = int(vars_["sell_age"].get())
                candidate.apa_shortfall_years = float(vars_["apa_shortfall_years"].get())
                candidate.aca_growth_years = float(vars_["aca_growth_years"].get())
                candidate.cap.age70 = int(vars_["age70"].get())
                candidate.cap.age80 = int(vars_["age80"].get())
                candidate.cap.age90 = int(vars_["age90"].get())
                candidate.validate()
            except ValueError as exception:
                error.configure(text=str(exception))
                return
            error.configure(text="")
            self.settings = candidate
            self.settings_dirty = True
            refresh_formulas(candidate)
            self.worker.send(UpdateSettings(copy.deepcopy(candidate)))
            self._refresh()

        buttons = ttk.Frame(frame)
        buttons.grid(row=len(labels) + 3, column=0, columnspan=2, sticky="e", pady=(10, 0))
        ttk.Button(buttons, text="Apply", command=apply).pack(side="right")
        ttk.Button(buttons, text="Close", command=dialog.destroy).pack(
            side="right", padx=(0, 6)
        )

    # 关闭 ---------------------------------------------------------------

    def _close(self) -> None:
        self._closing = True
        if self._poll_id is not None:
            self.after_cancel(self._poll_id)
            self._poll_id = None
        try:
            formation = parse_formation(self.settings.formation)
            formation = formation_text(position_counts(formation))
        except ValueError:
            formation = DEFAULT_FORMATION
        try:
            if self.settings_dirty and _valid(self.settings):
                settings = copy.deepcopy(self.settings)
                update_settings(lambda saved: _copy_all_fields(saved, settings, formation))
            else:
                update_settings(lambda saved: setattr(saved, "formation", formation))
        except OSError:
            pass
        self.worker.stop()
        self.destroy()


def _number(value: float) -> str:
    if float(value).is_integer():
        return f"{value:.0f}"
    return f"{value}"


def _valid(settings: GrowthSettings) -> bool:
    try:
        settings.validate()
    except ValueError:
        return False
    return True


def _copy_all_fields(
    saved: GrowthSettings, settings: GrowthSettings, formation: str
) -> None:
    """只保存本窗口负责的字段，保留增长窗口写入的内容。"""
    saved.formation = formation
    saved.monthly_gain = settings.monthly_gain
    saved.max_age = settings.max_age
    saved.apa_shortfall_years = settings.apa_shortfall_years
    saved.aca_growth_years = settings.aca_growth_years
    saved.cap = copy.deepcopy(settings.cap)
    saved.sell_age = settings.sell_age


def main() -> None:
    SquadApp().mainloop()


if __name__ == "__main__":
    main()
