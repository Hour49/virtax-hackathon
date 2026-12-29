"""The same random requests to our stand-in (stub/contract.py) and to the program's own decisions. Every answer has to be equal.

    cargo build -p yours-testkit --example app_answers
    python3 -B guests/team-app/tests/compare_answers.py PATH/TO/app_answers [SEED] [REQUESTS]
"""
from collections import Counter
import json
from pathlib import Path
import random
import subprocess
import sys

APP = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(APP / 'stub'))
from contract import Changed, Refused, Store  # noqa: E402

CONTRACT, DATA = APP / 'package/contract.json', APP / 'package/data.json'
TEXTS = ['Ropes', 'x', '', 'Ärger am Kai', "'; drop table tasks; --", 'a\u0000b', 'long ' * 40, 'much ' * 1000]
ODD = [None, 0, -1, 1.5, True, '1', 'nobody', [], {}, 99999, 2 ** 60]


class Requests:
    def __init__(self, store, seed):
        self.store, self.dice, self.sent = store, random.Random(seed), []
        self.people = list(store.rows['people'])

    def value(self, field):
        kind, dice = field['type'], self.dice
        if field.get('optional') and dice.random() < 0.2:
            return None
        if kind == 'ref':
            return dice.choice(list(self.store.rows[field['to']]))
        return {'text': lambda: dice.choice(TEXTS), 'one_of': lambda: dice.choice(field['values']),
                'day': lambda: dice.choice(['2026-12-31', '2027-02-29', '2027-01-04', '31.12.2026']),
                'time': lambda: '2026-12-28T09:00:00Z', 'yes_no': lambda: dice.random() < 0.5,
                'whole': lambda: dice.randint(field['min'], field['max'])}[kind]()

    def read(self):
        name = self.dice.choice(list(self.store.contract['reads']) + ['me.get', 'tasks.all'])
        read = self.store.contract['reads'].get(name, {'from': 'tasks', 'filters': []})
        table = self.store.tables[read['from']]
        filters = {}
        for key in read['filters']:
            if self.dice.random() < 0.3:
                value = self.dice.choice(list(self.store.rows[read['from']])) if key == 'id' else self.value(table['fields'][key])
                filters[key] = str(self.dice.choice(ODD) if self.dice.random() < 0.1 else value)
        if self.dice.random() < 0.03:
            filters['title'] = 'Ropes'
        return {'operation': name, 'filters': filters}

    def save(self):
        name = self.dice.choice(list(self.store.contract['writes']))
        write = self.store.contract['writes'][name]
        table = write.get('insert') or write['update']
        fields = self.store.tables[table]['fields']
        body = {key: self.value(fields[key]) for key in write['input']}
        if 'update' in write:
            body['id'] = self.dice.choice(list(self.store.rows[table]))
        if 'saw' in write:
            seen = self.store.rows[table][body['id']][write['saw']]
            body['from'] = self.value(fields[write['saw']]) if self.dice.random() < 0.2 else seen
        if self.dice.random() < 0.1:
            body[self.dice.choice(list(body) + ['team', 'more'])] = self.dice.choice(ODD)
        if self.dice.random() < 0.03:
            body.pop(self.dice.choice(list(body)))
        return {'operation': name, 'body': body, 'form': f'form {len(self.sent)}'}

    def team_of(self, request):
        """The people in the team of the row that a save is about."""
        body, rows = request.get('body', {}), self.store.rows
        table = {'tasks.move': 'tasks', 'tasks.assign': 'tasks', 'members.role': 'members'}.get(request['operation'])
        for key, place in (('id', table), ('project', 'projects'), ('task', 'tasks')):
            if place and isinstance(body.get(key), int) and body[key] in rows[place]:
                team = rows[place][body[key]]['team']
                return [row['person'] for row in rows['members'].values() if row['team'] == team]
        return [None]

    def next(self):
        if self.sent and self.dice.random() < 0.05:
            again = json.loads(json.dumps(self.dice.choice(self.sent)))
            if self.dice.random() < 0.3 and 'text' in again['body']:
                again['body']['text'] = 'Something else'
            return again
        request = self.save() if self.dice.random() < 0.6 else self.read()
        # Half of the requests come from few people, so that they meet the limits of one day.
        request['person'] = self.dice.choice(self.people[:3] if self.dice.random() < 0.3 else self.people)
        if self.dice.random() < 0.6:
            request['person'] = self.dice.choice(self.team_of(request)) or request['person']
        if 'body' in request:
            self.sent.append(request)
        return request


def ours(store, request):
    save = 'body' in request
    try:
        status, answer = store.call(request['person'], 'POST' if save else 'GET', '/v1/' + request['operation'],
                                    request.get('filters', {}), request.get('body'), request.get('form'))
        return {'status': 200 if status == 201 else status, 'answer': answer}
    except Refused:
        return {'status': 403}
    except Changed:
        return {'status': 409}


def main():
    program = sys.argv[1]
    seed, many = (int(text) for text in (sys.argv[2:] + ['1', '3000'][len(sys.argv) - 2:]))
    store = Store(json.loads(CONTRACT.read_text()), json.loads(DATA.read_text()))
    requests, seen = Requests(store, seed), Counter()
    with subprocess.Popen([program, CONTRACT, DATA], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as theirs:
        for number in range(many):
            request = requests.next()
            theirs.stdin.write(json.dumps(request) + '\n')
            theirs.stdin.flush()
            line = theirs.stdout.readline()
            if not line:
                sys.exit(f'seed {seed}, request {number}: the program ended at {json.dumps(request)[:600]}')
            one, other = ours(store, request), json.loads(line)
            if one != other:
                sys.exit(f'seed {seed}, request {number}: {json.dumps(request)[:600]}\n  stand-in: {json.dumps(one)[:600]}\n'
                         f'  program:  {json.dumps(other)[:600]}')
            seen[request['operation'], one['status']] += 1
        theirs.stdin.close()
    print(f'seed {seed}: {many} requests, all answers equal. ' + json.dumps(Counter(str(status) for _, status in seen.elements())))
    for (operation, status), times in sorted(seen.items()):
        print(f'  {operation} {status}: {times}')


if __name__ == '__main__':
    main()
