"""Tests the pictures of the front page: `python3 docs/pictures/test_front.py`. It needs only Python.

It says that banner.svg is what draw.py draws, and that wish.gif and social-preview.png are what GitHub can show. It says
nothing about how they look: somebody has to look."""
import pathlib
import re
import struct
import sys
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE))
import draw  # noqa: E402
import wish  # noqa: E402


class TheName(unittest.TestCase):
    def test_the_banner_is_what_draw_writes_now(self):
        self.assertEqual((HERE / "banner.svg").read_text(encoding="utf-8"), draw.banner().svg())

    def test_both_say_the_name_and_its_words_and_nothing_else(self):
        for sheet in (draw.banner(), draw.social()):
            self.assertEqual(sheet.texts, ["Wishtree", "Apps that become yours"])
            self.assertNotRegex(sheet.says, r"(?i)\b(she|her|hers|he|his|him)\b|\d")

    def test_they_need_no_font_and_no_other_file(self):
        for sheet in (draw.banner(), draw.social()):
            svg = sheet.svg()
            self.assertNotRegex(svg, r"<text|<script|<image|<style|@font-face|font-family")
            self.assertEqual([link for link in re.findall(r'href="([^"]*)"|url\(([^)]*)\)', svg) if not "".join(link).startswith("#")], [])

    def test_the_picture_for_links_has_the_size_that_github_wants(self):
        png = (HERE / "social-preview.png").read_bytes()
        self.assertEqual(png[:8], b"\x89PNG\r\n\x1a\n")
        self.assertEqual(struct.unpack(">II", png[16:24]), (1280, 640))
        self.assertLess(len(png), 1_000_000)
        self.assertEqual((draw.social().width, draw.social().height), (1280, 640))


def read(gif):
    """Its size, how often it is shown (0: without an end), and for how many hundredths of a second each picture stands."""
    size, flags = struct.unpack("<HH", gif[6:10]), gif[10]
    at = 13 + (3 << (flags & 7) + 1 if flags & 0x80 else 0)
    times, delays = None, []

    def blocks(at):
        out = b""
        while gif[at]:
            out += gif[at + 1 : at + 1 + gif[at]]
            at += 1 + gif[at]
        return out, at + 1

    while gif[at] != 0x3B:
        if gif[at] == 0x21:
            kind = gif[at + 1]
            data, at = blocks(at + 2)
            if kind == 0xF9:
                delays.append(struct.unpack("<H", data[1:3])[0])
            if data.startswith(b"NETSCAPE2.0"):
                times = struct.unpack("<H", data[12:14])[0]
        else:
            flags = gif[at + 9]
            at += 10 + (3 << (flags & 7) + 1 if flags & 0x80 else 0)
            _, at = blocks(at + 1)
    return size, times, delays


class OneWish(unittest.TestCase):
    def test_the_gif_has_the_pieces_of_the_script(self):
        gif = (HERE / "wish.gif").read_bytes()
        self.assertEqual(gif[:6], b"GIF89a")
        size, times, delays = read(gif)
        self.assertEqual(size, wish.SIZE)
        self.assertEqual(times, 0)
        self.assertEqual(len(delays), sum(map(wish.pictures, wish.SHOTS)))
        self.assertEqual(sum(delays), round(sum(map(wish.pictures, wish.SHOTS)) / wish.FPS * 100))

    def test_it_is_short_and_small(self):
        self.assertLessEqual((HERE / "wish.gif").stat().st_size, 5_000_000)
        self.assertTrue(10 <= sum(map(wish.pictures, wish.SHOTS)) / wish.FPS <= 15)

    def test_the_pieces_are_in_the_order_of_the_take_and_none_is_shown_twice(self):
        self.assertTrue(wish.TAKE.is_file())
        ends = 0
        for shot in wish.SHOTS:
            self.assertLess(ends, shot[0])
            self.assertLess(shot[0], shot[1])
            ends = shot[1]

    def test_the_view_stays_inside_the_take(self):
        for shot in wish.SHOTS:
            for left, top, wide in (shot[2], shot[3][0] if shot[3] else shot[2]):
                self.assertLessEqual(left + wide, 1920)
                self.assertLessEqual(top + wide * 9 / 16, 1080)


if __name__ == "__main__":
    unittest.main()
