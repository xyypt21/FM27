import json
import tempfile
import unittest
from pathlib import Path

from fm27.config import (
    DEFAULT_AGES,
    DEFAULT_DELTA,
    DEFAULT_FORMATION,
    Config,
    validate_boost,
)


class ConfigTests(unittest.TestCase):
    def test_missing_file_uses_defaults(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            config = Config.load(Path(directory) / "missing.json")

        self.assertEqual(config.delta, DEFAULT_DELTA)
        self.assertEqual(config.ages, DEFAULT_AGES)
        self.assertEqual(config.formation, DEFAULT_FORMATION)

    def test_missing_formation_uses_defaults(self) -> None:
        config = Config.from_dict(
            {
                "delta": 1,
                "growth_age": 24,
                "ninety_age": 22,
                "eighty_age": 20,
                "seventy_age": 18,
            }
        )

        self.assertEqual(config.formation, DEFAULT_FORMATION)

    def test_rejects_a_formation_that_does_not_add_up_to_eleven(self) -> None:
        with self.assertRaises(ValueError):
            Config.from_dict(
                {
                    "delta": 1,
                    "growth_age": 24,
                    "ninety_age": 22,
                    "eighty_age": 20,
                    "seventy_age": 18,
                    "formation": {"gk": 1, "dc": 3},
                }
            )

    def test_accepts_a_partial_formation(self) -> None:
        config = Config.from_dict(
            {
                "delta": 1,
                "growth_age": 24,
                "ninety_age": 22,
                "eighty_age": 20,
                "seventy_age": 18,
                "formation": {"GK": 1, "DC": 3, "MC": 2, "ST": 5},
            }
        )

        self.assertEqual(
            config.formation,
            (("gk", 1), ("dc", 3), ("mc", 2), ("st", 5)),
        )

    def test_save_and_load_round_trip(self) -> None:
        config = Config(2, (23, 21, 19, 17))
        with tempfile.TemporaryDirectory() as directory:
            file = Path(directory) / "fm27.json"
            config.save(file)

            self.assertEqual(Config.load(file), config)
            saved = json.loads(file.read_text(encoding="utf-8"))
            self.assertEqual(saved["delta"], 2)
            self.assertEqual(saved["growth_age"], 23)

    def test_invalid_file_uses_defaults(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            file = Path(directory) / "fm27.json"
            file.write_text('{"delta": 2}', encoding="utf-8")

            self.assertEqual(Config.load(file), Config(DEFAULT_DELTA, DEFAULT_AGES))

    def test_non_object_file_uses_defaults(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            file = Path(directory) / "fm27.json"
            file.write_text("[]", encoding="utf-8")

            self.assertEqual(Config.load(file), Config(DEFAULT_DELTA, DEFAULT_AGES))

    def test_rejects_invalid_ages(self) -> None:
        with self.assertRaises(ValueError):
            Config(1, (20, 22, 21, 18))


class ValidateBoostTests(unittest.TestCase):
    def test_accepts_delta_from_one_to_two_hundred(self) -> None:
        validate_boost(1, DEFAULT_AGES)
        validate_boost(200, DEFAULT_AGES)
        for bad in (0, 201):
            with self.assertRaises(ValueError):
                validate_boost(bad, DEFAULT_AGES)

    def test_accepts_ages_from_one_to_one_hundred(self) -> None:
        growth_age, ninety_age, eighty_age, _ = DEFAULT_AGES
        for bad in (0, 101):
            with self.assertRaises(ValueError):
                validate_boost(
                    1,
                    (growth_age, ninety_age, eighty_age, bad),
                )

    def test_rejects_age_tiers_out_of_order(self) -> None:
        with self.assertRaises(ValueError):
            validate_boost(1, (17, 22, 20, 18))

    def test_rejects_an_age_tuple_of_the_wrong_length(self) -> None:
        with self.assertRaises(ValueError):
            validate_boost(1, (24, 22, 20))


if __name__ == "__main__":
    unittest.main()
