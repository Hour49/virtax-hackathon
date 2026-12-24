#!/usr/bin/env python3
"""Where the two judges differ, from their own files."""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
first, second = {}, {}
for file in sorted((HERE.parent / 'run').glob('wish-*/judge.json')):
    for n, right in enumerate(json.loads(file.read_text())['release-1'], 1):
        first[int(file.parent.name[5:]), n] = right
why = {}
for row in json.loads((HERE / 'answers.json').read_text()):
    second[row['wish'], row['line']] = row['holds']
    why[row['wish'], row['line']] = row['why']
if first.keys() != second.keys():
    raise SystemExit('not the same lines: ' + str(sorted(first.keys() ^ second.keys())))
differ = [k for k in first if first[k] != second[k]]
print(len(first), 'lines, the same answer in', len(first) - len(differ))
for name, judge in (('first', first), ('second', second)):
    whole = [w for w in sorted({w for w, _ in judge}) if all(v for k, v in judge.items() if k[0] == w)]
    print(name + ':', sum(judge.values()), 'right; every line right in wishes', whole)
for k in differ:
    print('wish', k[0], 'line', str(k[1]) + ': first', first[k], '| second', second[k], '|', why[k])
