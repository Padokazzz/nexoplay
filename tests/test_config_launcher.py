import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))

from nexoplay import launcher
from nexoplay.config import Config
from nexoplay.models import Game


class ConfigTest(unittest.TestCase):
    def test_roundtrip_and_masking(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "config.json"
            config = Config(steam_id="123", steam_api_key="segredo")
            config.save(path)
            loaded = Config.load(path)
            self.assertEqual(loaded.steam_id, "123")
            self.assertEqual(loaded.public_dict()["steam_api_key"], "********")

    def test_update_ignores_unknown_and_masked_key(self):
        config = Config(steam_api_key="segredo")
        config.update({"steam_api_key": "********", "invasao": "x",
                       "steam_id": "999"})
        self.assertEqual(config.steam_api_key, "segredo")
        self.assertEqual(config.steam_id, "999")
        self.assertFalse(hasattr(config, "invasao"))


class LauncherTest(unittest.TestCase):
    def test_demo_is_simulated(self):
        game = Game(id="demo:0", title="Teste", source="steam",
                    launch_command=["steam", "-applaunch", "1"])
        result = launcher.launch(game)
        self.assertTrue(result["ok"])
        self.assertTrue(result["simulated"])


if __name__ == "__main__":
    unittest.main()
