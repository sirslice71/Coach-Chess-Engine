"""Sentinels for the isolated non-pawn PGO variant; no engine/build is launched."""
import unittest
import tomllib
from pathlib import Path
from build_pgo import build_configuration


class BuildSwitchTests(unittest.TestCase):
    def test_old_variants_are_unchanged(self):
        self.assertEqual(build_configuration(False, False, False), ("coach2-search", "pgo"))
        self.assertEqual(build_configuration(True, False, False), ("coach3-corrhist", "pgo-corrhist"))
        self.assertEqual(build_configuration(True, False, True), ("coach3-corrhist,pext", "pgo-corrhist"))

    def test_nonpawn_implies_pawn_and_has_isolated_paths(self):
        for pawn in [False, True]:
            self.assertEqual(build_configuration(pawn, True, False),
                             ("corrhist-nonpawn", "pgo-corrhist-nonpawn"))
        self.assertEqual(build_configuration(False, True, True),
                         ("corrhist-nonpawn,pext", "pgo-corrhist-nonpawn"))
        manifest = tomllib.loads((Path(__file__).resolve().parent.parent / "Cargo.toml").read_text())
        self.assertNotIn("corrhist-nonpawn", manifest["features"]["default"])
        self.assertEqual(manifest["features"]["corrhist-nonpawn"], ["coach3-corrhist"])


if __name__ == "__main__":
    unittest.main()
