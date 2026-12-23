"""Guardrails run against the shipped files, including future page additions."""
from pathlib import Path
import re
import unittest

APP = Path(__file__).resolve().parents[1]
FORBIDDEN = re.compile(r'\b(?:mt_rand|mt_srand|rand|srand|uniqid|shuffle|array_rand|time|microtime|hrtime|date|gmdate|getdate|strtotime|sleep|usleep|session_\w+|setcookie|setrawcookie|file_put_contents|fwrite|fputs|mkdir|unlink|rename|touch|copy|move_uploaded_file|pfsockopen|mysqli_connect|pg_pconnect|curl_init|apcu_\w+)\s*\(', re.I)


def violations(source):
    found = [m.group() for m in FORBIDDEN.finditer(source)]
    for pattern in [r'<script\b', r'\sstyle\s*=', r'\son(?:click|load|submit|error)\s*=', r'<style\b', r'new\s+DateTime(?:Immutable)?\s*\(\s*\)', r'new\s+PDO\b', r'\bfopen\([^\n]*[\'"][waxc][b+]*[\'"]']:
        found.extend(re.findall(pattern, source, re.I))
    return found


class SourceTests(unittest.TestCase):
    def test_shipped_php_has_no_forbidden_state_or_clock(self):
        files = [p for folder in ('public', 'pages', 'lib') for p in (APP / folder).rglob('*.php')]
        self.assertGreaterEqual(len(files), 9)
        for path in files:
            self.assertEqual(violations(path.read_text()), [], str(path))

    def test_scanner_rejects_planted_violations(self):
        for source in ['mt_rand();', 'time();', 'session_start();', 'file_put_contents("x", "y");', 'shuffle($a);', '<script>alert(1)</script>', '<p style="color:red">', 'new DateTimeImmutable()', 'fopen("x", "w")']:
            self.assertTrue(violations(source), source)

    def test_image_contains_only_app_and_config(self):
        dockerfile = (APP / 'Dockerfile').read_text()
        self.assertRegex(dockerfile, r'FROM php:8\.5-apache@sha256:[0-9a-f]{64}')
        copies = re.findall(r'^COPY (.+)$', dockerfile, re.M)
        self.assertEqual(len(copies), 5)
        self.assertFalse(any('stub' in line or 'tests' in line or 'contracts' in line for line in copies))
        self.assertFalse(list((APP / 'public').rglob('*.js')))

    def test_server_settings(self):
        apache = (APP / 'config/apache.conf').read_text()
        for key in ('StartServers', 'MinSpareServers', 'MaxSpareServers', 'MaxRequestWorkers', 'ServerLimit'):
            self.assertRegex(apache, rf'(?m)^{key} 4$')
        self.assertIn('KeepAlive Off', apache)
        php = (APP / 'config/php.ini').read_text()
        for line in ['opcache.revalidate_freq=0', 'opcache.file_update_protection=0', 'opcache.validate_timestamps=1', 'opcache.jit=disable', 'session.auto_start=Off']:
            self.assertIn(line, php)


if __name__ == '__main__':
    unittest.main()
