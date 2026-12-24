#!/usr/bin/env python3
"""Starts the nine stored versions and writes down what the people in the test school see: run.py [NN...]

Each version is the unchanged class app with the version's files mounted over it, on a network without a way out.
Output: raw/wish-NN.txt. The verdicts are not made here: a person or an agent reads the output and writes answers.md.
"""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import sys
import time
import traceback
import uuid

import looks
from school import School

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RUN = 'second-judge-' + uuid.uuid4().hex[:8]
SEED = json.loads((ROOT / 'contracts/seed.json').read_text())


def docker(*args):
    return subprocess.run(('docker', *args), check=True, text=True, stdout=subprocess.PIPE).stdout.strip()


def start(number):
    files = HERE.parent / 'run' / ('wish-' + number) / 'files'
    mounts = []
    for file in sorted(files.rglob('*')):
        if file.is_file(): mounts += ['-v', str(file) + ':/var/www/html/' + str(file.relative_to(files)) + ':ro']
    app, stub = RUN + '-app-' + number, RUN + '-stub-' + number
    docker('run', '-d', '--name', app, '--network', RUN, '--memory', '300m', '-e', 'APP_DATA_URL=http://' + stub + ':9000', *mounts, RUN + '-app')
    docker('create', '--name', stub, '--network', RUN, '--memory', '200m', '-e', 'APP_URL=http://' + app, '-e', 'CLASSAPP_TEST=1',
           '-v', str(ROOT / 'contracts') + ':/contracts:ro', '-p', '127.0.0.1::8080', RUN + '-stub')
    docker('network', 'connect', RUN + '-edge', stub)
    docker('start', stub)
    return docker('port', stub, '8080').splitlines()[0]


def look(number):
    lines = []
    try:
        school = School(start(number), SEED)
        end = time.monotonic() + 30
        while True:
            try:
                status, text, _ = school.send('GET', '/health')
                if status == 200: break
            except OSError:
                status, text = 0, ''
            if time.monotonic() > end: raise RuntimeError('not up: ' + str(status) + ' ' + text)
            time.sleep(0.2)
        lines.append('health: ' + text)
        getattr(looks, 'wish_' + number)(school, lambda *words: lines.append(' '.join(str(w) for w in words)))
        ok = True
    except Exception:
        lines.append(traceback.format_exc())
        ok = False
    (HERE / 'raw').mkdir(exist_ok=True)
    (HERE / 'raw' / ('wish-' + number + '.txt')).write_text('\n'.join(lines) + '\n')
    print('wish-' + number, 'looked at' if ok else 'STOPPED WITH AN ERROR', flush=True)
    return ok


numbers = sys.argv[1:] or ['01', '02', '03', '04', '05', '07', '08', '09', '10']
good = False
try:
    for kind, folder in (('app', 'guests/class-app'), ('stub', 'guests/class-app/stub')):
        docker('build', '-q', '-t', RUN + '-' + kind, str(ROOT / folder))
    docker('network', 'create', '--internal', RUN)
    docker('network', 'create', RUN + '-edge')
    with ThreadPoolExecutor(max_workers=3) as pool:
        good = all(list(pool.map(look, numbers)))
finally:
    for number in numbers:
        for kind in ('stub', 'app'):
            subprocess.run(('docker', 'rm', '-fv', RUN + '-' + kind + '-' + number), capture_output=True)
    for network in (RUN + '-edge', RUN):
        subprocess.run(('docker', 'network', 'rm', network), capture_output=True)
    for kind in ('app', 'stub'):
        subprocess.run(('docker', 'image', 'rm', RUN + '-' + kind), capture_output=True)
sys.exit(0 if good else 1)
