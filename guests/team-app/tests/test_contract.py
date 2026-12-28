"""The rules of package/contract.json, in the stand-in. The real data service has its own tests."""
import copy
import json
import os
from pathlib import Path
import sys
import unittest

FIRST = Path(__file__).resolve().parents[1]
# TEAM_APP is the folder of another release, for ../../team-app-v2/test.
APP = Path(os.environ.get('TEAM_APP', FIRST))
sys.path.insert(0, str(FIRST / 'stub'))
from contract import BadContract, Changed, Refused, Store
import make_data

CONTRACT = json.loads((APP / 'package/contract.json').read_text())
DATA = json.loads((FIRST / 'package/data.json').read_text())
# Release 2 has another name for it.
OWNER = 'owner' if 'owner' in CONTRACT['tables']['tasks']['fields'] else 'assignee'
ADDRESS = '/v%d/' % CONTRACT['contract']
# Gustav is an admin of "site", Emeka a member, Ravi a guest. Vera is an admin of "press". Zofia is a member of both.
SITE_TASK = next(row for row in DATA['tables']['tasks'] if row['title'] == 'Check the pontoon for the boat stage')
PRESS_TASK = next(row for row in DATA['tables']['tasks'] if row['title'] == 'Finish the poster')


class ContractTests(unittest.TestCase):
    def setUp(self):
        self.store, self.saves = Store(copy.deepcopy(CONTRACT), copy.deepcopy(DATA)), 0

    def read(self, person, name, **query):
        return self.store.call(person, 'GET', ADDRESS + name, query, None)[1].get('items')

    def save(self, person, name, body, key=None):
        self.saves += 1
        return self.store.call(person, 'POST', ADDRESS + name, {}, body, key or ('form', self.saves))[1]

    def refused(self, *args, **kwargs):
        before = copy.deepcopy(self.store.rows)
        with self.assertRaises(Refused):
            self.save(*args, **kwargs)
        self.assertEqual(self.store.rows, before)

    def move(self, task, to='doing', seen=None):
        return {'id': task['id'], 'from': seen or task['state'], 'state': to}

    def test_every_list_holds_only_rows_of_the_persons_teams(self):
        for person, teams in (('emeka-strand', {'site'}), ('ravi-menonte', {'site'}), ('zofia-klimt', {'site', 'press'})):
            for name, read in CONTRACT['reads'].items():
                with self.subTest(person=person, name=name):
                    expected = [row for row in DATA['tables'][read['from']] if row['team'] in teams]
                    items = self.read(person, name)
                    self.assertEqual({row['id'] for row in items}, {row['id'] for row in expected})
                    self.assertTrue(items)

    def test_a_filter_never_shows_more(self):
        self.assertEqual(self.read('emeka-strand', 'tasks.list', team='press'), [])
        self.assertEqual(self.read('emeka-strand', 'tasks.list', id=str(PRESS_TASK['id'])), [])
        self.assertEqual(self.read('emeka-strand', 'comments.list', task=str(PRESS_TASK['id'])), [])
        for query in ({'title': 'x'}, {'id': '0'}, {'id': '1 or 1'}, {'project': '01'}, {'team': 'None'}):
            with self.subTest(query), self.assertRaises(Refused):
                self.read('emeka-strand', 'tasks.list', **query)

    def test_a_member_moves_a_task_and_it_is_in_the_activity(self):
        row = self.save('emeka-strand', 'tasks.move', self.move(SITE_TASK))
        self.assertEqual((row['state'], row['changed_by'], row['title']), ('doing', 'emeka-strand', SITE_TASK['title']))
        last = self.read('ravi-menonte', 'activity.list')[-1]
        self.assertEqual((last['task'], last['person'], last['what'], last['to']), (SITE_TASK['id'], 'emeka-strand', 'moved', 'doing'))

    def test_guests_and_other_teams_can_not_change_a_task(self):
        for person in ('ravi-menonte', 'vera-lockridge'):
            self.refused(person, 'tasks.move', self.move(SITE_TASK))
            self.refused(person, 'tasks.assign', {'id': SITE_TASK['id'], 'from': SITE_TASK['assignee'], OWNER: None})
            self.refused(person, 'tasks.create', {'project': SITE_TASK['project'], 'title': 'x', 'details': '', 'priority': 'low', OWNER: None, 'due': None})

    def test_guests_comment_in_their_team_only(self):
        self.assertEqual(self.save('ravi-menonte', 'comments.create', {'task': SITE_TASK['id'], 'text': 'Good.'})['author'], 'ravi-menonte')
        self.refused('ravi-menonte', 'comments.create', {'task': PRESS_TASK['id'], 'text': 'Good.'})

    def test_what_somebody_else_did_is_never_overwritten_unseen(self):
        self.save('emeka-strand', 'tasks.move', self.move(SITE_TASK))
        with self.assertRaises(Changed):
            self.save('gustav-brandt-olsen', 'tasks.move', self.move(SITE_TASK, 'review'))
        self.assertEqual(self.store.rows['tasks'][SITE_TASK['id']]['state'], 'doing')
        # Without the right nobody learns that the task has moved.
        self.refused('vera-lockridge', 'tasks.move', self.move(SITE_TASK, 'review'))

    def test_the_team_of_a_new_row_comes_from_its_parent(self):
        body = {'project': SITE_TASK['project'], 'title': 'New', 'details': '', 'priority': 'low', OWNER: 'zofia-klimt', 'due': None}
        self.assertEqual(self.save('emeka-strand', 'tasks.create', body)['team'], 'site')
        self.refused('emeka-strand', 'tasks.create', body | {'team': 'press'})
        for owner in ('vera-lockridge', 'ravi-menonte', 'nobody'):
            self.refused('emeka-strand', 'tasks.create', body | {OWNER: owner})

    def test_missing_unknown_and_wrong_fields_are_refused(self):
        body = {'team': 'site', 'title': 'Walk', 'day': '2027-01-05', 'kind': 'meeting'}
        self.save('emeka-strand', 'dates.create', body)
        for change in ({'day': '2027-02-30'}, {'day': None}, {'kind': 'party'}, {'title': ''}, {'title': 'x' * 201}, {'created_by': 'vera-lockridge'}):
            self.refused('emeka-strand', 'dates.create', body | change)
        self.refused('emeka-strand', 'dates.create', {'team': 'site', 'title': 'Walk'})

    def test_only_admins_give_roles_and_never_to_themselves(self):
        member = {row['person']: row for row in DATA['tables']['members'] if row['team'] == 'site'}
        body = {'id': member['emeka-strand']['id'], 'from': 'member', 'role': 'guest'}
        self.refused('linnea-croft', 'members.role', body)
        self.refused('vera-lockridge', 'members.role', body)
        self.refused('gustav-brandt-olsen', 'members.role', {'id': member['gustav-brandt-olsen']['id'], 'from': 'admin', 'role': 'member'})
        self.save('gustav-brandt-olsen', 'members.role', body)
        self.refused('emeka-strand', 'tasks.move', self.move(SITE_TASK))

    def test_the_same_save_twice_is_there_once(self):
        body = {'task': SITE_TASK['id'], 'text': 'Once.'}
        first = self.save('emeka-strand', 'comments.create', body, key=('form', 'a'))
        self.assertEqual(self.save('emeka-strand', 'comments.create', body, key=('form', 'a')), first)
        self.assertEqual([row['text'] for row in self.read('emeka-strand', 'comments.list')].count('Once.'), 1)
        self.refused('emeka-strand', 'comments.create', body | {'text': 'Twice.'}, key=('form', 'a'))
        self.assertNotEqual(self.save('linnea-croft', 'comments.create', body, key=('form', 'a'))['id'], first['id'])

    def test_fifty_new_rows_a_day_and_moves_do_not_count(self):
        for number in range(30):
            self.save('emeka-strand', 'tasks.move', {'id': SITE_TASK['id'], 'from': ['todo', 'doing'][number % 2], 'state': ['doing', 'todo'][number % 2]})
        for number in range(50):
            self.save('emeka-strand', 'comments.create', {'task': SITE_TASK['id'], 'text': str(number)})
        self.refused('emeka-strand', 'comments.create', {'task': SITE_TASK['id'], 'text': 'one more'})
        self.save('linnea-croft', 'comments.create', {'task': SITE_TASK['id'], 'text': 'somebody else'})

    def test_small_records_belong_to_one_person_and_one_wish(self):
        self.store.call('emeka-strand', 'PUT', ADDRESS + 'extras/family-a/k', {}, {'value': 1}, 's1')
        self.assertEqual(self.store.call('emeka-strand', 'GET', ADDRESS + 'extras/family-a/k', {}, None)[1], {'found': True, 'value': 1})
        self.assertEqual(self.store.call('linnea-croft', 'GET', ADDRESS + 'extras/family-a/k', {}, None)[1], {'found': False})
        self.assertEqual(self.store.call('emeka-strand', 'GET', ADDRESS + 'extras/family-b/k', {}, None)[1], {'found': False})

    def test_a_contract_with_a_hole_is_refused(self):
        def no_right(contract): del contract['writes']['tasks.move']['who']
        def empty_right(contract): contract['reads']['tasks.list']['who'] = []
        def field_left_out(contract): del contract['writes']['tasks.create']['set']['team']
        def chosen_twice(contract): contract['writes']['tasks.create']['input'].append('team')
        def unknown(contract): contract['writes']['tasks.move']['sql'] = 'drop table'
        for hole in (no_right, empty_right, field_left_out, chosen_twice, unknown):
            contract = copy.deepcopy(CONTRACT)
            hole(contract)
            with self.subTest(hole.__name__), self.assertRaises(BadContract):
                Store(contract, copy.deepcopy(DATA))

    def with_notes(self, **changes):
        """The same app with notes that belong to one person."""
        contract = copy.deepcopy(CONTRACT)
        contract['tables']['notes'] = {'id': 'number', 'fields': {
            'owner': {'type': 'ref', 'to': 'people'}, 'at': {'type': 'time'}, 'until': {'type': 'time', 'optional': True}}}
        contract['writes']['notes.create'] = {'insert': 'notes', 'input': ['until'], 'who': {'person': ['owner']},
                                              'must': [{'later': ['input.until', 'now']}], 'set': {'owner': 'person', 'at': 'now'}} | changes
        return Store(contract, copy.deepcopy(DATA))

    def test_everybody_can_make_rows_of_their_own(self):
        self.store = self.with_notes()
        self.assertEqual(self.save('ravi-menonte', 'notes.create', {'until': None})['owner'], 'ravi-menonte')
        self.save('ravi-menonte', 'notes.create', {'until': '2027-01-01T00:00:00Z'})
        self.refused('ravi-menonte', 'notes.create', {'until': '2026-01-01T00:00:00Z'})
        with self.assertRaises(BadContract):
            self.with_notes(input=['until', 'owner'], set={'at': 'now'})
        contract = copy.deepcopy(CONTRACT)
        contract['writes']['comments.create']['who'] = {'person': ['author']}
        with self.assertRaises(BadContract):
            Store(contract, copy.deepcopy(DATA))

    def test_the_data_is_what_its_script_makes(self):
        self.assertEqual(make_data.make(), DATA)


if __name__ == '__main__':
    unittest.main()
