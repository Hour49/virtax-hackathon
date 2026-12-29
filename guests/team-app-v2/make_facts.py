#!/usr/bin/env python3
"""Writes package/releases/release-2.facts.json: a day of each of the 60 people, for the comparison of an update.

    guests/team-app-v2/make_facts.py            write it
    guests/team-app-v2/make_facts.py --check    change nothing, and fail if it is old

Each person has a journey alone, because only those of the people in a wish's check are played (docs/specs/05-update-tester.md, "What the
owner says about the app"). It is played in release 1 and in release 2, so it uses only names that both have. Release 1 has no /this-week.
"""
import json
from pathlib import Path
import sys

APP = Path(__file__).resolve().parent
FILE = APP / 'package/releases/release-2.facts.json'
DATA = json.loads((APP.parent / 'team-app/package/data.json').read_text())
TABLES = DATA['tables']
# There is always another month and another week, so nobody can open all of them.
ENDLESS = ['/calendar', '/this-week']


def submit(button, **fields):
    # The label of a field has spaces, and a keyword can't.
    return {'submit': {'form': {'label': button}, 'fields': [{'label': name.replace('_', ' '), 'value': text} for name, text in fields.items()]}}


def day_of(person):
    me = person['id']
    team, role = next((row['team'], row['role']) for row in TABLES['members'] if row['person'] == me)
    team_name = next(row['name'] for row in TABLES['teams'] if row['id'] == team)
    tasks = [row for row in TABLES['tasks'] if row['team'] == team and row['state'] == 'todo']
    task = next((row for row in tasks if row['assignee'] == me), tasks[0])
    works = any(row['person'] == me and row['role'] != 'guest' for row in TABLES['members'])
    here = f'/task?id={task["id"]}'
    steps = [{'open': '/'}, {'follow': {'link': 'Projects'}}, {'open': f'/board?project={task["project"]}'}, {'open': here},
             submit('Send comment', Your_comment=f'{person["name"]} looked at this today.')]
    if role != 'guest':
        steps += [{'open': here}, submit('Save person', Who_does_it=person['name']), submit('Save state', State='Doing'),
                  {'open': f'/new-task?project={task["project"]}'},
                  submit('Add task', Title='Count the folding chairs', Details='There were ninety last year.', Who_does_it=person['name'],
                         Priority='High', Due='2027-02-08'),
                  {'open': '/new-date'}, submit('Add date', Title='Rehearsal with the lights on', Day='2027-02-09', Kind='Meeting', Team=team_name)]
    if role == 'admin':
        steps += [{'open': f'/new-project?team={team}'},
                  submit('Start project', Name='The day after', What_it_is_for='Everything that has to be clean and back by Monday.')]
    if works:
        steps.append({'open': '/my-tasks'})
    steps += [{'open': path} for path in (f'/team?id={team}', '/calendar', '/activity', '/people', '/this-week')]
    return {'version': 1, 'id': f'day-of-{me}', 'now': DATA['now'], 'source': {'kind': 'seed'},
            'names': {'links': [], 'headings': [], 'labels': [], 'records': []}, 'scenes': [{'as': me, 'steps': steps}]}


def facts():
    pages = sorted('/' + ('' if path.stem == 'home' else path.stem) for path in (APP / 'pages').glob('*.php'))
    journeys = ',\n    '.join(json.dumps(day_of(person), ensure_ascii=False) for person in TABLES['people'])
    return ('{\n  "version": 1,\n  "release": "release-2",\n'
            f'  "known_pages": {json.dumps(pages)},\n  "endless_pages": {json.dumps(ENDLESS)},\n  "shared_parts": ["head", "header"],\n  "journeys": [\n    {journeys}\n  ]\n}}\n')


if __name__ == '__main__':
    if sys.argv[1:] == ['--check']:
        if not FILE.exists() or FILE.read_text() != facts():
            sys.exit(f'{FILE} is old: run {Path(__file__).name}, and commit what it writes.')
    elif sys.argv[1:]:
        sys.exit(__doc__)
    else:
        FILE.write_text(facts())
