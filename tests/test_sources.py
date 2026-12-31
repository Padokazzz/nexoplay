import json
import sqlite3
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))

from nexoplay.config import Config
from nexoplay.sources import heroic, hydra, lutris, roms, steam


class SteamTest(unittest.TestCase):
    def test_installed_from_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            apps = Path(tmp) / "steamapps"
            apps.mkdir(parents=True)
            (apps / "appmanifest_1145360.acf").write_text(
                '"AppState"\n{\n"appid"\t\t"1145360"\n"name"\t\t"Hades II"\n}\n'
            )
            games = steam.installed_games(Path(tmp))
            self.assertEqual(games["1145360"].title, "Hades II")
            self.assertTrue(games["1145360"].installed)
            self.assertEqual(
                games["1145360"].launch_command,
                ["steam", "-applaunch", "1145360"],
            )


class HeroicTest(unittest.TestCase):
    def test_library_and_installed(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp) / "store_cache"
            cache.mkdir(parents=True)
            (cache / "gog_library.json").write_text(json.dumps({"library": [
                {"app_name": "123", "title": "Cyberpunk 2077",
                 "is_installed": True},
                {"app_name": "456", "title": "The Witcher 3"},
            ]}))
            config = Config(heroic_path=tmp)
            games = heroic.discover(config)
            self.assertEqual(len(games), 2)
            by_title = {g.title: g for g in games}
            self.assertTrue(by_title["Cyberpunk 2077"].installed)
            self.assertFalse(by_title["The Witcher 3"].installed)


class LutrisTest(unittest.TestCase):
    def test_sqlite_library(self):
        with tempfile.TemporaryDirectory() as tmp:
            connection = sqlite3.connect(Path(tmp) / "pga.db")
            connection.execute(
                "CREATE TABLE games (name TEXT, slug TEXT, installed INTEGER,"
                " runner TEXT, playtime REAL, lastplayed INTEGER)"
            )
            connection.execute(
                "INSERT INTO games VALUES ('Far Cry 6', 'far-cry-6', 1,"
                " 'ubisoft', 2.5, 1700000000)"
            )
            connection.commit()
            connection.close()
            games = lutris.discover(Config(lutris_path=tmp))
            self.assertEqual(games[0].title, "Far Cry 6")
            self.assertEqual(
                games[0].launch_command, ["lutris", "lutris:rungame/far-cry-6"]
            )


class HydraTest(unittest.TestCase):
    def test_tolerant_json_scan(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "library.json").write_text(json.dumps({"games": [
                {"title": "Red Dead Redemption 2", "objectId": "rdr2",
                 "downloaded": False},
            ]}))
            games = hydra.discover(Config(hydra_path=tmp))
            self.assertEqual(games[0].title, "Red Dead Redemption 2")
            self.assertFalse(games[0].installed)


class RomsTest(unittest.TestCase):
    def test_scan_by_console_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            ps2 = Path(tmp) / "ps2"
            ps2.mkdir()
            (ps2 / "God of War II (USA).iso").write_bytes(b"")
            (ps2 / "leiame.txt").write_text("ignorar")
            games = roms.discover(Config(rom_dirs=[tmp]))
            self.assertEqual(len(games), 1)
            self.assertEqual(games[0].title, "God of War II")
            self.assertEqual(games[0].platform, "PlayStation 2")
            self.assertEqual(games[0].launch_command[0], "pcsx2-qt")


if __name__ == "__main__":
    unittest.main()
