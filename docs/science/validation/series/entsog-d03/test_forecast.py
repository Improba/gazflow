import json
import unittest
from datetime import date, timedelta
from pathlib import Path
from tempfile import TemporaryDirectory
from subprocess import run
from sys import executable

from forecast import ONE_DAY, Observation, emission, forecast, metrics, read_export

POINT = "ITP-00038"


def row(day, **updates):
    start = emission(day)
    end = emission(day + ONE_DAY)
    return {
        "pointKey": POINT,
        "operatorKey": "NL-TSO-0001",
        "directionKey": "exit",
        "dataSet": 1,
        "indicator": "Physical Flow",
        "periodType": "day",
        "unit": "kWh/d",
        "isArchived": False,
        "periodFrom": start.isoformat(),
        "periodTo": end.isoformat(),
        "flowStatus": "Confirmed",
        "isNA": None,
        "value": 0,
        "lastUpdateDateTime": end.isoformat(),
    } | updates


def export(*rows):
    return json.dumps({"meta": {"count": len(rows), "offset": 0, "limit": 100}, "operationaldatas": rows})


class ForecastTest(unittest.TestCase):
    def test_past_under_same_clock_and_no_future_revision(self):
        day = date(2024, 4, 16)
        issue = emission(day)
        yesterday = emission(day - ONE_DAY)
        history = {
            day: Observation(900, issue, issue + ONE_DAY),
            day + ONE_DAY: Observation(800, issue, issue + 2 * ONE_DAY),
            day - ONE_DAY: Observation(500, issue + timedelta(seconds=1), issue),
            day - 2 * ONE_DAY: Observation(0, issue, yesterday),
            day - 7 * ONE_DAY: Observation(700, issue + ONE_DAY, issue - 6 * ONE_DAY),
            day - 14 * ONE_DAY: Observation(30, issue, issue - 13 * ONE_DAY),
            day - 21 * ONE_DAY: Observation(10, issue, issue - 20 * ONE_DAY),
        }
        expected = {"persistance": 0, "semaine_precedente": None, "mediane_calendaire": 20}
        self.assertEqual(forecast(history, day), expected)
        history[day] = Observation(99999, issue, issue + ONE_DAY)
        self.assertEqual(forecast(history, day), expected)

    def test_dst_and_zero(self):
        for day, expected_hours in ((date(2024, 3, 30), 23), (date(2024, 10, 26), 25)):
            with self.subTest(day=day):
                values, rejected = read_export(export(row(day)), day, day + ONE_DAY)
                observation = values[POINT][day]
                self.assertEqual(observation.value, 0)
                self.assertEqual(observation.end - emission(day), timedelta(hours=expected_hours))
                self.assertEqual(rejected[POINT], 0)

    def test_rejects_mismatched_unit_duplicate_and_bad_clock(self):
        day = date(2024, 4, 16)
        for rows, reason in (
            ([row(day, unit="m³/h")], "unité"),
            ([row(day), row(day)], "dupliquée"),
            ([row(day, periodFrom="2024-04-16T04:30:00Z")], "Journée gazière"),
            ([row(day, value=float("nan"))], "Valeur confirmée"),
        ):
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                read_export(export(*rows), day, day + ONE_DAY)

    def test_indisponible_differs_from_zero(self):
        day = date(2024, 4, 16)
        values, rejected = read_export(export(row(day, flowStatus="Provisional")), day, day + ONE_DAY)
        self.assertNotIn(day, values[POINT])
        self.assertEqual(rejected[POINT], 1)

    def test_interval_boundaries(self):
        day = date(2024, 4, 16)
        predictions = {"persistance": 5, "semaine_precedente": 6, "mediane_calendaire": 8}
        result = metrics([(day, 10, predictions)], dict.fromkeys(predictions, 4))["methodes"]
        self.assertEqual(result["persistance"]["couverture"], 0)
        self.assertEqual(result["semaine_precedente"]["couverture"], 1)
        self.assertEqual(result["mediane_calendaire"]["biais_kwh_j"], -2)

    def test_refuses_seal_before_attempting_target(self):
        directory = Path(__file__).parent
        source = directory / "calibration.raw.json"
        if not source.exists():
            self.skipTest("export public de calibration non présent")
        with TemporaryDirectory(dir=directory) as pending:
            bad_seal = Path(pending) / "scelle.json"
            bad_seal.write_text("{}", encoding="utf-8")
            nonexistent_target = Path(pending) / "cible-inexistante.json"
            result = run(
                [executable, "-B", str(directory / "forecast.py"), "noter",
                 str(source), str(bad_seal), str(nonexistent_target)],
                capture_output=True, text=True, check=False,
            )
        self.assertEqual(result.returncode, 2)
        self.assertIn("Scellé différent avant ouverture", result.stderr)
        self.assertNotIn("cible-inexistante", result.stderr)


if __name__ == "__main__":
    unittest.main()
