"""Rejeu allégé et témoin analytique indépendant jusqu'à 24 s."""
from decimal import Decimal as D, localcontext
import hashlib
import json
import unittest

from retard import (HERE, HORIZONS, MS, S, TRIALS, ZERO, compare, contact,
                    point, render, report, solve, stroke, trial)


def lossless(t, commands):
    """Cas B à m = b = 50 ms. Convolutions exactes de l'échelon et de la rampe."""
    def kernels(dt, k):
        x = max(D(0), dt)/4
        exponential = (-x).exp()
        term = series = D(1)
        ramp = 4*x
        for i in range(1, k+1):
            step = 4**i*(1-exponential*series)
            ramp = 4*(ramp-step)
            term *= x/i
            series += term
        return step, ramp

    def draw(delay, k):
        return D("4.5")*(kernels(t-delay, k)[0]-kernels(t-delay-D("4.05"), k)[0])

    def valve(delay, k):
        return sum((-1)**i*(kernels(t-delay-a, k)[1]-kernels(t-delay-a-4, k)[1])
                   for i, a in enumerate(commands))

    return (draw(0, 1)-valve(4, 1)+valve(12, 1)-valve(20, 1)
            + (draw(8, 2)-draw(16, 2)-valve(12, 2)+2*valve(20, 2))/2
            + (draw(16, 3)-valve(20, 3))/4)


class Retard(unittest.TestCase):
    def test_lossless(self):
        events, history, failure = solve("B", 50, 50, friction=False)
        self.assertIsNone(failure)
        self.assertEqual(len(history), 480)
        self.assertEqual(len(events), 4)
        with localcontext() as ctx:
            ctx.prec = 45
            commands = []
            for i, (start, end) in enumerate(((1, 2), (7, 8), (14, 15), (19, 20))):
                a, b = D(start), D(end)
                level = 5 if i % 2 == 0 else 3
                for _ in range(90):
                    m = (a+b)/2
                    if (lossless(m, commands) < level) == (i % 2 == 0):
                        a = m
                    else:
                        b = m
                trigger = (a+b)/2
                self.assertLess(abs(lossless(trigger, commands)-level), D("1e-25"))
                commands.append(trigger+D("0.05"))
                self.assertLessEqual(events[i][0], S*commands[-1])
                self.assertLessEqual(S*commands[-1], events[i][1])
            self.assertTrue(all(b-a > 4 for a, b in zip(commands, commands[1:])))
            for i, (y, _, _, _) in enumerate(history, 1):
                exact = S*lossless(D(i)/20, commands)
                self.assertLessEqual(y[0], exact, i)
                self.assertLessEqual(exact, y[1], i)

    def test_interrupted_stroke(self):
        # Début de la montée à 16, retour à 19 au lieu d'attendre 20.
        events = [point(t*S) for t in (1, 7, 16, 19)]
        self.assertEqual(stroke(20*S, events, 4, 20), (point(2*S), point(-S)))
        self.assertEqual(stroke(23*S, events, 4, 20), (ZERO, ZERO))
        events[-1] = (19*S-10*MS, 19*S+10*MS)
        value, rate = stroke(19*S, events, 4, 20)
        self.assertEqual(rate, (-S, S))
        self.assertLessEqual(value[0], 3*S-20*MS)
        self.assertGreaterEqual(value[1], 3*S)
        with self.assertRaisesRegex(ValueError, "ordre"):
            stroke(21*S, events+[point(21*S)], 4, 20)

    def test_refusal(self):
        with self.assertRaisesRegex(ValueError, "hors protocole"):
            solve("A", 10, 10)
        with self.assertRaisesRegex(ValueError, "orienté"):
            contact([(ZERO, ZERO), (point(13*S), (-1, 1))], (S//20, S//10), 20)
        with self.assertRaisesRegex(ValueError, "disjoints"):
            compare({"contact_us": [1, 2]}, {"contact_us": [3, 4]})
        example = trial("B", 350, 350, 20)
        self.assertNotIn("16", example)
        self.assertLess(example["contact_us"][1], 4_350_000)

    def test_report(self):
        self.assertEqual(hashlib.sha256((HERE/"criteres.md").read_bytes()).hexdigest(),
                         "cdb33dee59af6c252ddaa96fe76dd40c8b48d7e3b58094018c6a7ba03d93475c")
        raw = (HERE/"resultats.json").read_text()
        rows = json.loads(raw)
        self.assertEqual(len(rows), 2*len(TRIALS))
        cache = {}
        for row in rows:
            case, m, b = row["case"], row["measure_ms"], row["fallback_ms"]
            for n in (20, 40):
                if f"grid{n}" in row:
                    cache[case, m, b, n] = row[f"grid{n}"]
            data = row.get("grid40", row["grid20"])
            if "contact_us" in data:
                lo, hi = data["contact_us"]
                self.assertTrue(0 < hi-lo < 50_000)
                self.assertTrue(all(str(t) not in data for t in HORIZONS if t*10**6 > hi))
            else:
                self.assertLess(data["wave_us"][1], 24_000_000)
                self.assertGreater(data["24"]["min_mg"][0], 0)
            for t in HORIZONS:
                if str(t) in data:
                    extra = 20_000+4*b if case == "A" else 18_000+9*b//2
                    self.assertEqual(data[str(t)]["served_g"], 3000*t+extra)
        self.assertEqual(render(report(lambda *key: cache[key]))+"\n", raw)
        self.assertEqual(sum("24" in row["grid20"] for row in rows), 22)
        for delay in (200, 400):
            events = cache["B", delay, 0, 20]["orders_us"]
            self.assertLess(events[3][1]-events[2][0], 4_000_000)
        self.assertIn("16", cache["A", 0, 400, 40])
        self.assertLess(cache["A", 0, 400, 40]["contact_us"][1],
                        cache["A", 0, 400, 40]["wave_us"][0])
        for case, limit in (("A", 400), ("B", 300)):
            self.assertIn("24", cache[case, limit, limit, 40])
            self.assertIn("contact_us", cache[case, limit+50, limit+50, 20])


if __name__ == "__main__":
    unittest.main()
