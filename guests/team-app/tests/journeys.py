"""People use the running app over HTTP, without scripts. BASE_URL is the stand-in's router. Run by ../test."""
from concurrent.futures import ThreadPoolExecutor
from html import unescape
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import re
import unittest
from urllib.parse import urlencode, urlsplit

# The folder of another release, for ../../team-app-v2/test.
APP = Path(os.environ.get('TEAM_APP', Path(__file__).resolve().parents[1]))
IS_FIRST = json.loads((APP / 'package/contract.json').read_text())['contract'] == 1
# Release 2 has another name for it.
OWNER = 'assignee' if IS_FIRST else 'owner'
HOST = urlsplit(os.environ['BASE_URL']).netloc


class Person:
    """One browser of one person: a cookie, the last page, and its forms."""

    def __init__(self, person):
        self.cookie = ''
        status, headers, _ = self.request('GET', '/__dev/as/' + person)
        assert status == 303, person
        self.cookie = headers['set-cookie'].split(';')[0]

    def request(self, method, path, body=None):
        connection = HTTPConnection(HOST, timeout=30)
        try:
            headers = {'Cookie': self.cookie}
            if body is not None:
                headers |= {'Origin': 'http://' + HOST, 'Content-Type': 'application/x-www-form-urlencoded'}
            connection.request(method, path, body, headers)
            answer = connection.getresponse()
            return answer.status, {key.lower(): value for key, value in answer.getheaders()}, answer.read().decode()
        finally:
            connection.close()

    def open(self, path):
        self.status, _, self.page = self.request('GET', path)
        return self.page

    def send(self, path, form=None, **fields):
        form = form or re.search(r'name="_form_id" value="([0-9a-f]{32})"', self.page)[1]
        self.status, headers, page = self.request('POST', path, urlencode({'_form_id': form, **fields}))
        self.target = headers.get('location')
        self.page = page if self.status != 303 else self.open(self.target)
        return self.page

    def text(self):
        return ' '.join(unescape(re.sub(r'<[^>]+>', ' ', self.page.split('<main', 1)[1])).split())


def control(method, path, body=None):
    connection = HTTPConnection(HOST, timeout=30)
    try:
        connection.request(method, '/__test/' + path, body)
        return json.loads(connection.getresponse().read())
    finally:
        connection.close()


def tables():
    return control('GET', 'state')['tables']


def part(page, id):
    """The list item or section with this ID, up to the next one of its kind."""
    return re.search(r'<(li|section)\b[^>]*id="' + id + r'".*?</\1>', page, re.S)[0]


class JourneyTests(unittest.TestCase):
    def setUp(self):
        control('POST', 'reset')
        self.rows = tables()
        self.task = {row['title']: row for row in self.rows['tasks']}

    def test_everybody_sees_their_own_teams_and_nothing_else(self):
        teams = {}
        for row in self.rows['members']:
            teams.setdefault(row['person'], {})[row['team']] = row['role']

        def visit(person):
            browser, own = Person(person['id']), teams[person['id']]
            home = browser.open('/')
            self.assertEqual(browser.status, 200, person)
            self.assertIn(person['name'].split()[0], home)
            works = set(own.values()) != {'guest'}
            for path, status in {'/projects': 200, '/calendar': 200, '/activity': 200, '/people': 200, '/my-tasks': 200 if works else 403,
                                 '/new-date': 200 if works else 403}.items():
                browser.open(path)
                self.assertEqual(browser.status, status, (person['id'], path))
            for team in self.rows['teams']:
                browser.open('/team?id=' + team['id'])
                self.assertEqual(browser.status, 200 if team['id'] in own else 404)
            for project in self.rows['projects'][::3]:
                page = browser.open('/board?project=%d' % project['id'])
                self.assertEqual(browser.status, 200 if project['team'] in own else 404)
                self.assertEqual('New task' in page, own.get(project['team']) in ('admin', 'member'))
                if project['team'] not in own:
                    self.assertNotIn(project['name'], page)
        with ThreadPoolExecutor(8) as pool:
            list(pool.map(visit, self.rows['people']))

    def test_a_task_moves_over_the_board(self):
        task = self.task['Check the pontoon for the boat stage']
        board = '/board?project=%d' % task['project']
        emeka = Person('emeka-strand')
        self.assertIn(task['title'], part(emeka.open(board), 'column-todo'))
        emeka.send(board, task=task['id'], **{'from': 'todo', 'state': 'doing'})
        self.assertEqual((emeka.status, emeka.target), (200, board))
        self.assertIn(task['title'], part(emeka.page, 'column-doing'))
        self.assertIn('Emeka Strand moved Check the pontoon for the boat stage to Doing',
                      self.seen('ravi-menonte', '/activity'))

    def seen(self, person, path):
        browser = Person(person)
        browser.open(path)
        return browser.text()

    def test_two_people_move_the_same_task(self):
        task = self.task['Check the pontoon for the boat stage']
        board = '/board?project=%d' % task['project']
        emeka, gustav = Person('emeka-strand'), Person('gustav-brandt-olsen')
        emeka.open(board), gustav.open(board)
        emeka.send(board, task=task['id'], **{'from': 'todo', 'state': 'doing'})
        gustav.send(board, task=task['id'], **{'from': 'todo', 'state': 'done'})
        self.assertEqual(gustav.status, 409)
        self.assertIn('Somebody else changed this a moment ago', gustav.text())
        self.assertIn(task['title'], part(gustav.page, 'column-doing'))

    def test_a_double_click_saves_once(self):
        task = self.task['Finish the plan for a storm']
        path, emeka = '/task?id=%d' % task['id'], Person('emeka-strand')
        form = re.search(r'name="_form_id" value="(\w+)"', emeka.open(path))[1]
        for _ in range(2):
            emeka.send(path, form, save='comment', text='Only once, please.')
            self.assertEqual(emeka.status, 200)
        self.assertEqual(emeka.page.count('Only once, please.'), 1)

    def test_what_people_write_stays_text(self):
        evil = '<img src=x onerror=alert(1)> "quoted" \'one\' & <script>'
        emeka = Person('emeka-strand')
        emeka.open('/new-task?project=4')
        emeka.send('/new-task?project=4', title=evil, details=evil, priority='high', due='2027-01-09', **{OWNER: ''})
        self.assertEqual(emeka.target, '/board?project=4')
        task = tables()['tasks'][-1]
        self.assertEqual((task['title'], task['details'], task['team'], task[OWNER]), (evil, evil, 'site', None))
        path = '/task?id=%d' % task['id']
        emeka.open(path)
        emeka.send(path, save='comment', text=evil)
        for path in (path, '/board?project=4', '/activity', '/calendar?month=2027-01', '/'):
            page = emeka.open(path)
            self.assertEqual(emeka.status, 200)
            self.assertNotIn('<img', page, path)
            self.assertNotIn('<script', page, path)

    def test_a_wrong_form_keeps_what_was_typed(self):
        emeka = Person('emeka-strand')
        emeka.open('/new-task?project=4')
        emeka.send('/new-task?project=4', title='', details='Keep <this>', priority='high', due='2027-02-31', **{OWNER: 'linnea-croft'})
        self.assertEqual(emeka.status, 422)
        for text in ('Enter title.', 'Enter a real day, or none.', 'Keep &lt;this&gt;', '<option value="linnea-croft" selected>'):
            self.assertIn(text, emeka.page)
        self.assertEqual(len(tables()['tasks']), len(self.rows['tasks']))

    def test_guests_read_and_comment(self):
        task = self.task['Send the site drawing to the harbour office']
        path, ravi = '/task?id=%d' % task['id'], Person('ravi-menonte')
        page = ravi.open(path)
        self.assertIn('Send comment', page)
        self.assertNotIn('Save state', page)
        ravi.send(path, save='comment', text='Thank you.')
        self.assertIn('Thank you.', ravi.page)
        ravi.send(path, save='move', state='done', **{'from': 'review'})
        self.assertEqual(ravi.status, 403)
        self.assertEqual(tables()['tasks'][task['id'] - 1]['state'], 'review')

    def test_an_admin_changes_a_role(self):
        member = next(row for row in self.rows['members'] if (row['team'], row['person']) == ('site', 'emeka-strand'))
        gustav = Person('gustav-brandt-olsen')
        gustav.open('/team?id=site')
        gustav.send('/team?id=site', member=member['id'], role='guest', **{'from': 'member'})
        self.assertEqual(gustav.target, '/team?id=site')
        self.assertNotIn('New task', self.seen('emeka-strand', '/board?project=4'))
        self.assertNotIn('Save role', self.seen('linnea-croft', '/team?id=site'))

    def test_every_name_of_the_package_is_on_a_page(self):
        """Wishes and checks find things by these names, exactly."""
        names = json.loads((APP / 'package/names.json').read_text())
        found = {'links': set(), 'headings': set(), 'labels': set()}
        places = [('hana-novotna-reed', '/my-tasks'), ('linnea-croft', '/my-tasks'), ('chiara-bellweather', '/my-tasks')]
        for path in ('/', '/my-tasks', '/projects', '/board?project=4', '/task?id=22', '/calendar', '/activity', '/people', '/team?id=site',
                     '/new-task?project=4', '/new-project?team=site', '/new-date'):
            places.append(('gustav-brandt-olsen', path))
        if not IS_FIRST:
            places.append(('gustav-brandt-olsen', '/this-week'))
        for person, path in places:
            browser = Person(person)
            page = browser.open(path)
            self.assertEqual(browser.status, 200, path)
            for kind, tags in (('links', 'a'), ('headings', 'h[1-6]'), ('labels', 'label|button')):
                for _, text in re.findall(r'<(' + tags + r')\b[^>]*>(.*?)</\1>', page, re.S):
                    found[kind].add(' '.join(unescape(re.sub(r'<[^>]+>', '', text)).split()))
        for kind in names:
            self.assertEqual(set(names[kind]) - found[kind], set(), kind)

    def test_this_week_is_new_in_release_2_and_has_what_the_persons_teams_do(self):
        # The invented now is Monday, 28 December 2026.
        emeka = Person('emeka-strand')
        page = emeka.open('/this-week')
        self.assertEqual(emeka.status, 404 if IS_FIRST else 200)
        if IS_FIRST:
            return
        days = {day: part(page, 'week-2026-12-' + day) for day in ('28', '29', '30', '31')}
        self.assertIn('Order the cable ramps', days['28'])
        self.assertIn('Order two spare generators', days['29'])
        self.assertIn('>You<', days['29'])
        self.assertIn('Gustav Brandt-Olsen', days['30'])
        self.assertIn('Walk around the harbour', days['31'])
        for other in ('Poster goes to print', 'Finish the poster', 'Label every power box'):
            self.assertNotIn(other, page)
        after = emeka.open('/this-week?from=2027-01-04')
        self.assertIn('Label every power box', part(after, 'week-2027-01-05'))
        self.assertIn('Week of Mon 4 Jan', after)
        # What is no day is this week.
        self.assertIn('Order the cable ramps', emeka.open('/this-week?from=2027-02-31'))

    def test_a_failure_is_never_an_empty_page(self):
        for mode, status in (('failed', 502), ('refused', 403), ('malformed', 502)):
            emeka = Person('emeka-strand')
            connection = HTTPConnection(HOST, timeout=30)
            connection.request('POST', '/__test/fault', json.dumps({'path': ('/v1' if IS_FIRST else '/v2') + '/tasks.list', 'mode': mode}), {'Cookie': emeka.cookie})
            connection.getresponse().read()
            page = emeka.open('/projects')
            self.assertEqual(emeka.status, status, mode)
            self.assertIn('Page unavailable', page)
            self.assertNotIn('0 of 0', page)

    def test_sixty_people_save_at_the_same_time(self):
        """Everybody comments and has their own records; nothing is lost, doubled or in another team."""
        teams = {}
        for row in self.rows['members']:
            teams.setdefault(row['person'], row['team'])

        def work(person):
            browser, team = Person(person), teams[person]
            tasks = [row['id'] for row in self.rows['tasks'] if row['team'] == team]
            for number in range(3):
                path = '/task?id=%d' % tasks[number]
                browser.open(path)
                browser.send(path, save='comment', text=f'{person} says {number}')
                if browser.status != 200 or f'{person} says {number}' not in browser.page:
                    return person, browser.status
        with ThreadPoolExecutor(20) as pool:
            self.assertEqual([bad for bad in pool.map(work, teams) if bad], [])
        said = [(row['author'], row['text'], row['team']) for row in tables()['comments'][len(self.rows['comments']):]]
        self.assertEqual(sorted(said), sorted((person, f'{person} says {number}', team) for person, team in teams.items() for number in range(3)))


if __name__ == '__main__':
    unittest.main()
