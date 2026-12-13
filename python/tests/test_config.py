import json
import tempfile
import unittest
from pathlib import Path

from fm27.config import Config
from fm27.growth import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from fm27.lineup import DEFAULT_FORMATION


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

    def test_save_and_load_round_trip(self) -> None:
        config = Config(2, AbilityAges(23, 21, 19, 17))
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
            Config(1, AbilityAges(20, 22, 21, 18))


if __name__ == "__main__":
    unittest.main()
