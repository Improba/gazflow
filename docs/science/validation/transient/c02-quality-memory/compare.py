#!/usr/bin/env python3
"""Independent plug-flow benchmark, with cumulative mass, species and enthalpy ledgers."""
import json
import math
from dataclasses import dataclass

M_CH4 = 0.01604246
M_H2 = 0.00201588
CAPACITY = 24
BIN_WIDTH = 0.01
PROTECTED = (0.205,)


def h2_mass_fraction(x):
    return x * M_H2 / ((1 - x) * M_CH4 + x * M_H2)


def h2_mole_fraction(w):
    return (w / M_H2) / ((1 - w) / M_CH4 + w / M_H2)


@dataclass(frozen=True)
class Lot:
    mass: float
    h2: float
    enthalpy: float

    def scaled(self, ratio):
        return Lot(self.mass * ratio, self.h2 * ratio, self.enthalpy * ratio)

    @property
    def x(self):
        return h2_mole_fraction(self.h2 / self.mass)


def recipe(mass, x, h):
    return Lot(mass, mass * h2_mass_fraction(x), mass * h)


def total(lots):
    return Lot(*(math.fsum(getattr(lot, field) for lot in lots)
                 for field in ("mass", "h2", "enthalpy")))


def split_at_mass(lots, mass):
    """Split an ordered integral at a known cumulative mass coordinate."""
    left = []
    remaining = mass
    for i, lot in enumerate(lots):
        if remaining <= 1e-13:
            return left, lots[i:]
        if remaining < lot.mass - 1e-13:
            ratio = remaining / lot.mass
            left.append(lot.scaled(ratio))
            return left, [lot.scaled(1 - ratio), *lots[i + 1:]]
        left.append(lot)
        remaining -= lot.mass
    assert abs(remaining) < 1e-9, remaining
    return left, []


def category(lot):
    x = lot.x
    return math.floor(x / BIN_WIDTH), tuple(x >= threshold for threshold in PROTECTED)


def compress(lots):
    reduced = []
    for lot in lots:
        if reduced and category(reduced[-1]) == category(lot):
            combined = total((reduced[-1], lot))
            if category(combined) == category(lot):
                reduced[-1] = combined
                continue
        reduced.append(lot)
    if len(reduced) > CAPACITY:
        raise ValueError(f"{len(reduced)} protected lots exceed {CAPACITY}")
    return reduced


def remap(lots):
    mass_per_cell = total(lots).mass / CAPACITY
    result = []
    for _ in range(CAPACITY - 1):
        inside, lots = split_at_mass(lots, mass_per_cell)
        result.append(total(inside))
    result.append(total(lots))
    return result


class Column:
    def __init__(self, initial, project):
        self.initial = self.stock = initial
        self.lots = [initial]
        self.entered = []
        self.left = []
        self.project = project

    def advance(self, incoming, withdrawal, forward=True):
        oriented = self.lots if forward else list(reversed(self.lots))
        moved = [incoming, *oriented]
        kept, expelled = split_at_mass(moved, total(moved).mass - withdrawal)
        self.lots = self.project(kept if forward else list(reversed(kept)))
        outbound = total(expelled)
        self.entered.append(incoming)
        self.left.append(outbound)
        self.stock = total(self.lots)
        return outbound

    def check_balance(self):
        entered, left = total(self.entered), total(self.left)
        for key in ("mass", "h2", "enthalpy"):
            before, after = getattr(self.initial, key), getattr(self.stock, key)
            supplied, used = getattr(entered, key), getattr(left, key)
            residual = after - before - supplied + used
            scale = max(abs(before), abs(after), abs(supplied), abs(used), 1.0)
            assert abs(residual) <= 1e-10 * scale, (key, residual, scale)


def forward_front(project):
    column = Column(recipe(96, 0, 200_000), project)
    outgoing = [column.advance(recipe(1, 0.8, 400_000), 1).x for _ in range(160)]
    column.check_balance()
    return [next(i for i, x in enumerate(outgoing, start=1) if x >= fraction * 0.8)
            for fraction in (0.1, 0.5, 0.9)]


def reversal(project):
    column = Column(recipe(96, 0, 200_000), project)
    for _ in range(25):
        column.advance(recipe(1, 0.8, 400_000), 1)
    outgoing = [column.advance(recipe(1, 0, 200_000), 1, forward=False) for _ in range(40)]
    column.check_balance()
    expected = 25 * h2_mass_fraction(0.8)
    return abs(total(outgoing[:25]).h2 - expected), total(outgoing[25:]).h2


def mixture(project):
    incoming = total((recipe(8 * M_CH4, 0, 200_000), recipe(2 * M_H2, 1, 500_000)))
    column = Column(recipe(16 * incoming.mass, 0, 200_000), project)
    for _ in range(100):
        outgoing = column.advance(incoming, incoming.mass)
    column.check_balance()
    expected_enthalpy = (8 * M_CH4 * 200_000 + 2 * M_H2 * 500_000) / (8 * M_CH4 + 2 * M_H2)
    return abs(outgoing.x - 0.2), abs(outgoing.enthalpy / outgoing.mass - expected_enthalpy)


def history(project):
    column = Column(recipe(96, 0, 200_000), project)
    measurements = []
    for i in range(512):
        column.advance(recipe(1, 0.2061 if i % 2 else 0.2063, 200_000), 0)
        if i + 1 in (128, 256, 512):
            values = [vars(lot) for lot in column.lots]
            measurements.append((i + 1, len(values), len(json.dumps(values).encode())))
    column.check_balance()
    return measurements


def main():
    # The protected threshold lies strictly inside one composition class.
    left, right = recipe(1, 0.2049, 200_000), recipe(1, 0.2051, 200_000)
    assert math.floor(left.x / BIN_WIDTH) == math.floor(right.x / BIN_WIDTH)
    assert len(compress([left, right])) == 2

    for name, project in (("lots_exact", lambda lots: lots),
                          ("lots_bornes", compress), ("remappage_fixe", remap)):
        crossings = forward_front(project)
        inversion = reversal(project)
        mix = mixture(project)
        memory = history(project)
        meets_front = abs(crossings[1] - 97) <= 1 and crossings[2] - crossings[0] <= 1
        meets_reverse = max(inversion) <= 0.02
        assert mix[0] <= 0.001 and mix[1] <= 50, (name, mix)
        if name != "lots_exact":
            assert all(count <= CAPACITY for _, count, _ in memory)
        if name == "remappage_fixe":
            assert not meets_front or not meets_reverse, (crossings, inversion)
        else:
            assert meets_front and meets_reverse, (crossings, inversion)
        print(json.dumps({
            "method": name,
            "front_s_10_50_90": crossings,
            "reversal_error_and_late_h2_kg": inversion,
            "mixture_errors_x_h2_and_j_kg": mix,
            "state_seconds_lots_json_bytes": memory,
        }))


if __name__ == "__main__":
    main()
