import csv
from datetime import datetime, timedelta, UTC
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from campaign import LOSSES, compare, observations, select_reference, serial, summarize
from cli import predict
from model import HOUR, Observation, ZONE, forecast

START = datetime(2026, 1, 1, tzinfo=UTC)


def periodic(count):
    return [Observation(stamp, stamp + 2 * HOUR, 100 + 3 * stamp.astimezone(ZONE).hour)
            for stamp in (START + hour * HOUR for hour in range(count))]


def schedule(count):
    return (START + hour * HOUR for hour in range(count))


class CausalForecastTests(unittest.TestCase):
    def test_receipt_time_and_out_of_order_arrival(self):
        rows = [Observation(START, START + 4 * HOUR, 80),
                Observation(START + HOUR, START + 3 * HOUR, 100)]
        outputs = list(forecast(rows[::-1], schedule(5)))
        self.assertIsNone(outputs[2].predictions["persistance"].point)
        self.assertEqual(outputs[3].predictions["persistance"].point.value, 100)
        self.assertEqual(outputs[4].predictions["persistance"].point.value, 100)
        self.assertEqual(outputs[4].latest_observed, START + HOUR)

    def test_future_measurements_do_not_change_any_part_of_emission(self):
        rows = periodic(11 * 24)
        count = 10 * 24
        cutoff = START + (count - 1) * HOUR
        original = [serial(row) for row in forecast(rows, schedule(count))]
        impossible = [row if row.received <= cutoff else Observation(row.start, row.received, 0) for row in rows]
        self.assertEqual(original, [serial(row) for row in forecast(impossible, schedule(count))])
        self.assertIsNotNone(original[-1]["robuste"]["reception_calage_utc"])
        self.assertEqual(original[-1]["robuste"]["mwh"], rows[count - 1].value)

    def test_exact_veille_on_noiseless_periodic_series(self):
        rows = periodic(9 * 24)
        result = list(forecast(rows, schedule(len(rows))))
        for row, emission in zip(rows[7 * 24:], result[7 * 24:], strict=True):
            for method in ("veille", "semaine", "robuste"):
                self.assertEqual(emission.predictions[method].point.value, row.value)

    def test_simulated_loss_falls_back_to_profile_then_abstains_when_stale(self):
        rows = periodic(12 * 24)
        outputs = list(forecast(rows, schedule(21 * 24)))
        after_loss = outputs[16 * 24]
        self.assertEqual(after_loss.predictions["robuste"].point.source, "profil")
        self.assertIsNone(after_loss.predictions["veille"].point)
        self.assertIsNotNone(after_loss.predictions["semaine"].point)
        self.assertIsNone(outputs[-1].predictions["robuste"].point)
        self.assertIsNotNone(outputs[-1].predictions["persistance"].point)

    def test_ambiguous_clock_cannot_supply_a_veille_reference(self):
        previous = datetime(2026, 10, 25, 0, tzinfo=UTC)
        duplicate = previous + HOUR
        today = datetime(2026, 10, 26, 1, tzinfo=UTC)
        rows = [Observation(previous, previous + HOUR, 100), Observation(duplicate, duplicate + HOUR, 900)]
        result, = forecast(rows, [today])
        self.assertIsNone(result.predictions["veille"].point)
        self.assertEqual(result.predictions["persistance"].point.value, 900)

    def test_bad_values_and_duplicate_starts_fail_closed(self):
        rows = [Observation(START, START + HOUR, 80)]
        with self.assertRaisesRegex(ValueError, "dupliqué"):
            list(forecast(rows * 2, schedule(1)))
        with self.assertRaisesRegex(ValueError, "antérieure"):
            list(forecast([Observation(START, START, 80)], schedule(1)))
        with self.assertRaisesRegex(ValueError, "finie"):
            list(forecast([Observation(START, START + HOUR, float("nan"))], schedule(1)))
        with self.assertRaisesRegex(ValueError, "croissantes"):
            list(forecast([], [START + HOUR, START]))

    def test_delayed_loss_filters_only_inputs(self):
        start, stop = LOSSES[0]
        before, end = start - HOUR, stop + HOUR
        base = [(t, end, value) for t, value in [(before, 10), (start, 20), (stop, 30)]]
        rows = list(observations(base, delayed=True, outages=True))
        self.assertEqual([row.value for row in rows], [10, 30])
        self.assertTrue(all(row.received == end + timedelta(days=1) for row in rows))
        self.assertEqual(len(base), 3)

    def test_missing_reference_exposes_support_and_is_not_selected(self):
        result = list(forecast(periodic(4), schedule(4)))
        rows = [(START.date(), 100, result[-1]), (START.date(), None, result[-2])]
        scores = summarize(rows)
        self.assertEqual(scores["emissions"], 2)
        self.assertEqual(scores["cibles"], 1)
        self.assertEqual(compare(rows, "veille")["n"], 0)
        best, selection = select_reference(rows)
        self.assertEqual(best, "persistance")
        self.assertEqual(selection["eligibles"], ["persistance"])

    def test_cli_prediction_without_reading_future_values(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "history.csv"
            stop = START + 27 * HOUR
            with path.open("w", encoding="utf-8", newline="") as stream:
                writer = csv.writer(stream)
                writer.writerow(("debut_utc", "reception_utc", "mwh"))
                for row in periodic(27):
                    value = row.value if row.received <= stop else "masquee"
                    writer.writerow((row.start.isoformat(), row.received.isoformat(), value))
            result = predict(path, stop)
            self.assertEqual(result["fin_cible_utc"], stop + HOUR)
            self.assertEqual(result["veille"]["mwh"], 100 + 3 * stop.astimezone(ZONE).hour)


if __name__ == "__main__":
    unittest.main()
