import json
from pathlib import Path
import tempfile
import unittest

from estimer import estimate
from trajectoire import benchmark, manifest, prepare, stream


def run(events):
    return list(estimate(map(json.dumps, events)))


class EstimateTest(unittest.TestCase):
    def test_refus_et_reprise_apres_retard(self):
        _, events, _ = benchmark(1)
        rows = run(stream(events, stress=True))
        self.assertEqual('warmup', rows[0]['status'])
        self.assertEqual([31, 58, 80, 81], [i for i, row in enumerate(rows) if row['status'] == 'unobservable'])
        self.assertEqual('estimated', rows[59]['status'])
        self.assertIsNone(rows[59]['persistence'])

    def test_suffisance_du_prefixe(self):
        _, events, _ = benchmark(1)
        arrivals = stream(events, stress=True)
        end = next(i for i, event in enumerate(arrivals) if 'cycle_s' in event and event['time_s'] == arrivals[0]['time_s'] + 58 * 60)
        self.assertEqual(run(arrivals)[:59], run(arrivals[:end + 1]))

    def test_refuse_une_cible(self):
        with self.assertRaises(ValueError):
            run([{'time_s': 0, 'received_s': 0, 'channel': 'outlet_kg_s', 'value': 9.0}])

    def test_refuse_un_cycle_avec_observation_future(self):
        with self.assertRaises(ValueError):
            run([{'time_s': 0, 'received_s': 5, 'channel': 'p1_pa', 'value': 6e6}, {'time_s': 0, 'cycle_s': 3}])

    def test_scelle_sensible_au_changement(self):
        with tempfile.TemporaryDirectory() as folder:
            destination = Path(folder) / 'test'
            prepare(destination, 1)
            for name in ('nominal', 'retards'):
                (destination / f'{name}.predictions.jsonl').write_text('{}\n')
            before = manifest(destination)
            (destination / 'nominal.predictions.jsonl').write_text('{"changed":true}\n')
            self.assertNotEqual(before, manifest(destination))


if __name__ == '__main__':
    unittest.main()
