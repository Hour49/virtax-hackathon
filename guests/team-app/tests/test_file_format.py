"""Wish-editable files must use UTF-8 without BOM and LF line endings."""
import os
from pathlib import Path
import tempfile
import unittest

APP = Path(os.environ.get('TEAM_APP', Path(__file__).resolve().parents[1]))


def format_errors(root):
    errors = []
    for folder in ('pages', 'lib', 'public'):
        for path in sorted((root / folder).rglob('*')):
            if not path.is_file():
                continue
            content = path.read_bytes()
            name = path.relative_to(root).as_posix()
            try:
                content.decode('utf-8')
            except UnicodeDecodeError:
                errors.append(f'{name}: invalid UTF-8')
            if content.startswith(b'\xef\xbb\xbf'):
                errors.append(f'{name}: UTF-8 BOM is not allowed')
            if b'\r' in content:
                errors.append(f'{name}: contains CR; use LF line endings')
            if not content.endswith(b'\n'):
                errors.append(f'{name}: missing final LF')
    return errors


class FileFormatTests(unittest.TestCase):
    def test_app_files_are_patchable_text(self):
        self.assertEqual(format_errors(APP), [])

    def check_fixture(self, relative, content):
        with tempfile.TemporaryDirectory(prefix='teamapp-format-') as temporary:
            root = Path(temporary)
            for folder in ('pages', 'lib', 'public'):
                (root / folder).mkdir()
            path = root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
            return format_errors(root)

    def test_rejects_crlf_and_names_the_file(self):
        self.assertEqual(self.check_fixture('pages/example.php', b'<?php\r\nreturn [];\r\n'),
                         ['pages/example.php: contains CR; use LF line endings'])

    def test_rejects_missing_final_lf_and_names_the_file(self):
        self.assertEqual(self.check_fixture('lib/example.php', b'<?php\nreturn [];'),
                         ['lib/example.php: missing final LF'])

    def test_rejects_bom_in_nested_public_file(self):
        self.assertEqual(self.check_fixture('public/nested/example.css', b'\xef\xbb\xbfbody {}\n'),
                         ['public/nested/example.css: UTF-8 BOM is not allowed'])

    def test_rejects_invalid_utf8_and_names_the_file(self):
        self.assertEqual(self.check_fixture('pages/example.php', b'<?php\n// \xff\n'),
                         ['pages/example.php: invalid UTF-8'])

    def test_accepts_utf8_names_with_lf(self):
        self.assertEqual(self.check_fixture('pages/example.php', "<?php\n// Lucian Petrescu-Vale and Zofia Klimt\n".encode('utf-8')), [])


if __name__ == '__main__':
    unittest.main(verbosity=2)
