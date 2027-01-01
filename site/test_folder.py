"""Tests folder.py without building anything: `python3 site/test_folder.py`. The built folder itself is walked by check.mjs."""
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import folder  # noqa: E402


class Folder(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.temp = Path(temp.name)

    def test_the_stored_results_are_the_ones_of_the_readme_and_are_there(self):
        attacks, faults, before = folder.stored()
        readme = (folder.ROOT / "evidence/check-readme").read_text(encoding="utf-8")
        for file in (*attacks, faults, before):
            self.assertIn(file, readme)
        for file in (*attacks, faults, before, folder.KILLS, folder.GOLDEN):
            self.assertTrue((folder.ROOT / file).is_file(), file)

    def test_each_address_with_a_rule_of_its_own_takes_the_one_of_the_site_away_first(self):
        """Two rules for one header are joined with a comma, and then both hold: no WebAssembly in /end-it/, no style in /break-it."""
        part = self.temp / "part"
        part.mkdir()
        (part / "_headers").write_text("/end-it/*\n  ! Content-Security-Policy\n  Content-Security-Policy: script-src 'self' 'wasm-unsafe-eval'\n")
        blocks = {}
        for line in folder.headers([part]).splitlines():
            if line.startswith(" "):
                blocks[address].append(line.strip())
            else:
                address = line
                blocks[address] = []
        self.assertEqual(list(blocks), ["/*", "/break-it", "/break-it.html", "/film/", "/film/*", "/end-it/*"])
        self.assertIn("X-Robots-Tag: noindex", blocks["/*"])
        for address in list(blocks)[1:]:
            self.assertEqual(blocks[address][0], "! Content-Security-Policy", address)
            self.assertTrue(blocks[address][1].startswith("Content-Security-Policy: "), address)
        for address in blocks:
            self.assertEqual("media-src" in "".join(blocks[address]), address.startswith("/film/"), address)
        self.assertNotIn("script-src", blocks["/film/"][1])

    def test_only_the_film_of_film_json_goes_online(self):
        film = self.temp / "film.mp4"
        for data in (None, b"another cut", b"x" * 40):
            if data is not None:
                film.write_bytes(data)
            with mock.patch.object(folder, "LARGEST", 30), self.assertRaises(folder.Wrong):
                folder.the_film(film)
        sha = folder.json.loads((folder.HERE / "film.json").read_text(encoding="utf-8"))["sha256"]
        with mock.patch.object(folder.hashlib, "sha256") as made:
            made.return_value.hexdigest.return_value = sha
            self.assertEqual(folder.the_film(film), f"film/wishtree-{sha[:8]}.mp4")
        page = (folder.HERE / "film/index.html").read_text(encoding="utf-8")
        self.assertEqual(page.count('"{{film}}"'), 2)
        for file in ("site/film/index.html", "site/check.mjs", "site/folder.py", "site/vite.config.ts", "site/README.md"):
            self.assertNotIn(sha[:8], (folder.HERE.parent / file).read_text(encoding="utf-8"), f"{file}: only film.json names the film")
        for wrong in ("autoplay", "<script", "default>"):
            self.assertNotIn(wrong, page)

    def test_every_page_asks_not_to_be_found_and_has_our_icon(self):
        page = self.temp / "page.html"
        page.write_text(f"<head>\n{folder.VIEWPORT}</head>")
        folder.with_head(page)
        folder.with_head(page)
        self.assertEqual([page.read_text().count(line) for line in (folder.NOINDEX, folder.ICON)], [1, 1])
        page.write_text("<head></head>")
        with self.assertRaises(folder.Wrong):
            folder.with_head(page)

    def test_each_font_goes_online_with_its_licence(self):
        folder.licences(self.temp)
        texts = {file.name: file.read_text(encoding="utf-8") for file in (self.temp / "licences").iterdir()}
        self.assertEqual(sorted(texts), ["familjen-grotesk.txt", "jetbrains-mono.txt", "patrick-hand.txt"])
        for name, text in texts.items():
            self.assertIn("SIL OPEN FONT LICENSE Version 1.1", text, name)
        fonts = self.temp / "src/fonts"
        fonts.mkdir(parents=True)
        (fonts / "new-latin-400.woff2").write_bytes(b"")
        (self.temp / "other").mkdir()
        with mock.patch.object(folder, "HERE", self.temp), self.assertRaises(folder.Wrong):
            folder.licences(self.temp / "other")

    def test_what_is_not_committed_and_a_full_folder_are_refused(self):
        full = self.temp / "full"
        full.mkdir()
        (full / "x").write_text("mine")
        for out, status in ((full, ""), (self.temp / "new", " M site/index.html\n")):
            with mock.patch.object(sys, "argv", ["folder.py", str(out), "--film", "x.mp4"]), mock.patch.object(folder, "run", return_value=status), mock.patch.object(folder, "put_together") as made, mock.patch("sys.stderr"):
                self.assertEqual(folder.main(), 2)
                made.assert_not_called()
        self.assertEqual((full / "x").read_text(), "mine")
        self.assertFalse((self.temp / "new").exists())


if __name__ == "__main__":
    unittest.main()
