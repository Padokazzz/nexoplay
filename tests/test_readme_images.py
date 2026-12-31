"""Integração: imagens do README existem, são SVG válido e são referenciadas."""

import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class ReadmeImagesTest(unittest.TestCase):
    def test_images_exist_and_are_valid_svg(self):
        for name in ("home.svg", "biblioteca.svg"):
            path = ROOT / "docs" / "images" / name
            self.assertTrue(path.is_file(), f"faltando {path}")
            root = ET.parse(path).getroot()
            self.assertTrue(root.tag.endswith("svg"))
            self.assertGreater(int(root.get("width")), 0)
            self.assertGreater(int(root.get("height")), 0)

    def test_readme_references_images(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertIn("docs/images/home.svg", readme)
        self.assertIn("docs/images/biblioteca.svg", readme)


if __name__ == "__main__":
    unittest.main()
