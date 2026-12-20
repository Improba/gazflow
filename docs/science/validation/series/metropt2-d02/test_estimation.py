import unittest
from datetime import datetime

from estimation import HEADER, SIZE, estimate, interval, mask, predict, read_slice, solve, timestamp


def sample_raw(*lines):
    start = ",".join(HEADER) + "\n"
    complete = (start + "\n".join(lines) + "\n").encode("ascii")
    return complete + b"x" * (SIZE - len(complete))


def row(time, tp3="3.5", flow="7.5"):
    values = {"timestamp": time, "TP2": "1.5", "TP3": tp3,
              "Flowmeter": flow, "Oil_temperature": "42", "Motor_current": "0"}
    return ",".join(values.get(name, "") for name in HEADER)


class EstimationTest(unittest.TestCase):
    def setUp(self):
        self.model = {"centres": [0, 0, 0], "echelles": [1, 1, 1],
                      "coefficients": [[0, 1] + [0] * 8, [0, 0, 2] + [0] * 7]}

    def test_mask_is_invariant_to_target_changes(self):
        date = "2022-04-28 12:33:29.120"
        first = read_slice(sample_raw(row(date)), 0)[0]
        second = read_slice(sample_raw(row(date, tp3="99", flow="100")), 0)[0]
        inputs_one, targets_one = mask({"0": first})
        inputs_two, targets_two = mask({"0": second})
        self.assertEqual(inputs_one, inputs_two)
        self.assertNotEqual(targets_one, targets_two)
        self.assertEqual(predict(inputs_one, self.model), predict(inputs_two, self.model))

    def test_same_time_fit_does_not_read_future_and_persistence_respects_gap(self):
        first = "2022-04-28 12:33:29.120"
        second = "2022-04-28 12:33:30.111"
        third = "2022-04-28 12:33:35.000"
        rows = [[first, [2, 4, 8]], [second, [3, 5, 9]], [third, [17, 100, 8]]]
        estimates = predict({"0": rows}, self.model)["0"]
        self.assertEqual(estimate(rows[0][1], self.model), [2, 8])
        self.assertEqual(estimates[1], [second, [3, 10], [2, 8]])
        self.assertIsNone(estimates[2][2])
        rows[2][1] = [1000, 2000, 10]
        self.assertEqual(predict({"0": rows}, self.model)["0"][:2], estimates[:2])

    def test_rejects_bad_dates_and_nonfinite_data(self):
        date = "2022-04-28 12:33:29.120"
        with self.assertRaisesRegex(ValueError, "strictement croissante"):
            read_slice(sample_raw(row(date), row(date)), 0)
        with self.assertRaisesRegex(ValueError, "non fini"):
            read_slice(sample_raw(row(date, flow="nan")), 0)
        self.assertEqual(timestamp(date), datetime(2022, 4, 28, 12, 33, 29, 120000))
        with self.assertRaisesRegex(ValueError, "Fuseau inattendu"):
            timestamp(date + "+00:00")

    def test_fit_and_interval_math(self):
        self.assertEqual(solve([[2, 1], [0, 4]], [5, 4]), [2, 1])
        self.assertEqual(interval(range(30)), 27)
        with self.assertRaisesRegex(ValueError, "Moins de 30"):
            interval([0, 1, 2])


if __name__ == "__main__":
    unittest.main()
