"""Behavior tests for the development stand-in, not evidence about real access."""
import json
from pathlib import Path
import sys
import unittest

APP = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(APP / 'stub'))
from data import School, Refused

CONTRACTS = APP.parents[1] / 'contracts'


class SchoolTests(unittest.TestCase):
    def setUp(self):
        self.school = School(CONTRACTS)

    def read(self, person, resource, query=None):
        return self.school.call(person, 'GET', '/v1/' + resource, query or {}, None)[1]

    def save(self, person, resource, body, action='a', step=1):
        return self.school.call(person, 'POST', '/v1/' + resource, {}, body, action, step)

    def test_contract_me_examples(self):
        for person, filename in [('teacher-1', 'valid-me-get-response.json'), ('pupil-5', 'valid-pupil-two-teachers.json')]:
            example = json.loads((CONTRACTS / 'class-app-v1/examples' / filename).read_text())
            self.assertEqual(self.read(person, 'me'), example['body'])

    def test_people_see_only_their_rosters(self):
        self.assertEqual(len(self.read('teacher-1', 'me')['classes']), 2)
        self.assertEqual([p['id'] for p in self.read('pupil-2', 'me')['classes'][0]['pupils']], ['pupil-2'])
        self.assertEqual([p['id'] for c in self.read('parent-1', 'me')['classes'] for p in c['pupils']], ['pupil-1', 'pupil-5'])
        self.assertNotIn('email', json.dumps(self.read('teacher-1', 'me')))

    def test_message_privacy(self):
        self.assertEqual([m['id'] for m in self.read('parent-1', 'messages')['items']], [4, 5, 6, 1])
        self.assertEqual([m['id'] for m in self.read('teacher-2', 'messages')['items']], [4, 6])
        self.assertNotIn(3, [m['id'] for m in self.read('parent-1', 'messages')['items']])

    def test_allowed_and_refused_writes(self):
        self.save('pupil-5', 'messages', {'to': 'teacher-1', 'about_pupil': 'pupil-5', 'text': 'Hello'})
        self.save('teacher-1', 'messages', {'to': 'parent-1', 'about_pupil': 'pupil-5', 'text': 'Hello'})
        for person, body in [('parent-1', {'to': 'teacher-1', 'about_pupil': 'pupil-1', 'text': 'No'}), ('pupil-1', {'to': 'teacher-2', 'about_pupil': 'pupil-1', 'text': 'No'}), ('teacher-2', {'to': 'parent-2', 'about_pupil': 'pupil-3', 'text': 'No'})]:
            with self.assertRaises(Refused):
                self.save(person, 'messages', body)

    def test_repeated_save_and_changed_content(self):
        body = {'assignment': 5, 'work': 'My work'}
        first = self.save('pupil-1', 'submissions', body)
        self.assertEqual(self.save('pupil-1', 'submissions', body), first)
        with self.assertRaises(Refused):
            self.save('pupil-1', 'submissions', dict(body, work='Changed'))
        with self.assertRaises(Refused):
            self.save('pupil-1', 'submissions', body, action='other')
        self.assertEqual(len(self.read('pupil-1', 'submissions', {'assignment': 5})['items']), 1)

    def test_recheck_permission_before_repeat(self):
        body = {'to': 'pupil-1', 'about_pupil': 'pupil-1', 'text': 'Hello'}
        self.save('teacher-1', 'messages', body)
        self.school.seed['classes'][0]['teachers'] = []
        with self.assertRaises(Refused):
            self.save('teacher-1', 'messages', body)

    def test_filters_never_widen_access(self):
        self.assertEqual(self.read('pupil-1', 'assignments', {'class': 'class-7b'})['items'], [])
        self.assertEqual(self.read('parent-1', 'submissions', {'pupil': 'pupil-2'})['items'], [])
        with self.assertRaises(Refused):
            self.read('pupil-1', 'assignments', {'unknown': 'x'})

    def test_deadlines_and_late_work(self):
        self.assertEqual(self.save('pupil-1', 'submissions', {'assignment': 3, 'work': 'Late'})[1]['submitted_at'], self.school.seed['now'])
        body = {'class': 'class-7a', 'title': 'Task', 'instructions': 'Do it', 'deadline': self.school.seed['now']}
        with self.assertRaises(Refused):
            self.save('teacher-1', 'assignments', body)
        with self.assertRaises(Refused):
            self.save('pupil-5', 'submissions', {'assignment': 5, 'work': 'Wrong class'})

    def test_refused_result_rolls_back_the_mutation(self):
        self.school.seed['assignments'][0]['id'] = 9007199254740991
        before = json.dumps(self.school.seed, sort_keys=True)
        with self.assertRaises(Refused):
            self.save('teacher-1', 'assignments', {'class': 'class-7a', 'title': 'No more IDs',
                'instructions': 'Must not be saved', 'deadline': '2026-12-30T16:00:00Z'})
        self.assertEqual(json.dumps(self.school.seed, sort_keys=True), before)
        self.assertEqual(self.school.repeats, {})

    def test_extras_and_limits(self):
        path = '/v1/extras/family-steps/a'
        self.assertEqual(self.school.call('pupil-1', 'GET', path, {}, None)[1], {'found': False})
        self.school.call('pupil-1', 'PUT', path, {}, {'value': {'done': True}}, 'a', 1)
        self.assertEqual(self.school.call('pupil-1', 'GET', path, {}, None)[1], {'found': True, 'value': {'done': True}})
        self.assertEqual(self.school.call('pupil-2', 'GET', path, {}, None)[1], {'found': False})
        self.assertEqual(self.school.call('pupil-1', 'DELETE', path, {}, None, 'b', 1), (204, None))
        with self.assertRaises(Refused):
            self.school.call('pupil-1', 'PUT', path, {}, {'value': 1.5}, 'c', 1)
        with self.assertRaises(Refused):
            self.school.call('pupil-1', 'GET', '/v1/extras/unknown/a', {}, None)


if __name__ == '__main__':
    unittest.main()
