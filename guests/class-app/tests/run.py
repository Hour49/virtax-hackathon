"""Independent source/stub tests run beside browser checks."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys

TESTS = Path(__file__).resolve().parent
commands = [
    [sys.executable, '-B', '-m', 'unittest', 'discover', '-s', str(TESTS), '-p', 'test_*.py', '-v'],
    [sys.executable, '-B', str(TESTS / 'browser.py')],
]
with ThreadPoolExecutor(max_workers=2) as pool:
    results = list(pool.map(lambda cmd: subprocess.run(cmd).returncode, commands))
raise SystemExit(1 if any(results) else 0)
