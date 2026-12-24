"""V2 behavior and old-client privacy against the actual in-memory data boundary."""
import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'stub'))
from data import School, Refused

CONTRACTS = Path(__file__).resolve().parents[3] / 'contracts'


class ReleaseTwoTests(unittest.TestCase):
    def setUp(self):
        self.school = School(CONTRACTS)

    def read(self, person, resource, version=2, query=None):
        try:
            return self.school.call(person, 'GET', f'/v{version}/{resource}', query or {}, None)[1]
        except Refused:
            self.fail(f'Authorized v{version} read was refused: {resource}')

    def save(self, body, resource='messages', person='pupil-5', version=2, action='new'):
        return self.school.call(person, 'POST', f'/v{version}/{resource}', {}, body, action, 1)

    def private_message(self):
        body = {'to': 'teacher-1', 'about_pupil': 'pupil-5', 'text': 'A private question', 'teacher_only': True}
        try:
            return body, self.save(body)[1]
        except Refused:
            self.fail('V2 pupil-to-teacher private message must be accepted')

    def test_due_time_migration_and_both_write_directions(self):
        v2 = self.read('teacher-1', 'assignments')['items']
        self.assertEqual(v2[0]['due_at'], '2026-12-14T16:00:00Z')
        self.assertNotIn('deadline', v2[0])
        self.assertNotIn('deadline', self.school.seed['assignments'][0])
        body = {'class': 'class-7a', 'title': 'Next observation', 'instructions': 'Look carefully.', 'due_at': '2026-12-30T15:04:59Z'}
        created = self.save(body, 'assignments', 'teacher-1')[1]
        old = self.read('pupil-1', 'assignments', 1)['items'][-1]
        self.assertEqual(old['deadline'], '2026-12-30T15:04:59Z')
        self.assertEqual(old['id'], created['id'])
        self.assertNotIn('due_at', old)
        old_body = dict(body)
        old_body['deadline'] = old_body.pop('due_at')
        old_created = self.save(old_body, 'assignments', 'teacher-1', 1, 'old-client')[1]
        self.assertEqual(self.read('teacher-1', 'assignments')['items'][-1]['id'], old_created['id'])
        self.assertNotIn('due_at', old_created)

    def test_private_message_never_reaches_other_people_in_either_version(self):
        _, message = self.private_message()
        for version in (1, 2):
            for person in self.school.people:
                for query in ({}, {'about_pupil': 'pupil-5'}, {'about_pupil': 'pupil-1'}):
                    with self.subTest(version=version, person=person, query=query):
                        rows = self.read(person, 'messages', version, query)['items']
                        expected = person in ('pupil-5', 'teacher-1') and query.get('about_pupil', 'pupil-5') == 'pupil-5'
                        self.assertEqual(message['id'] in [r['id'] for r in rows], expected)
                        self.assertEqual('A private question' in str(rows), expected)
                        if version == 1:
                            self.assertTrue(all('teacher_only' not in r for r in rows))

    def test_old_messages_remain_shared_and_old_writes_get_false(self):
        self.assertTrue(all(m['teacher_only'] is False for m in self.read('parent-1', 'messages')['items']))
        body = {'to': 'teacher-2', 'about_pupil': 'pupil-5', 'text': 'An ordinary question'}
        row = self.save(body, version=1)[1]
        self.assertNotIn('teacher_only', row)
        new_row = next(m for m in self.read('parent-1', 'messages')['items'] if m['id'] == row['id'])
        self.assertIs(new_row['teacher_only'], False)

    def test_invalid_visibility_never_saves_or_defaults_to_shared(self):
        body = {'to': 'teacher-1', 'about_pupil': 'pupil-5', 'text': 'Keep private'}
        for value in (None, 0, 1, 'true', 'false', [], {}):
            with self.subTest(value=value), self.assertRaises(Refused):
                self.save(dict(body, teacher_only=value))
        with self.assertRaises(Refused):
            self.save(body)
        with self.assertRaises(Refused):
            self.save(dict(body, teacher_only=True), version=1)
        for sender, to in [('teacher-1', 'pupil-5'), ('teacher-1', 'parent-1'), ('parent-1', 'teacher-1'), ('pupil-5', 'teacher-99')]:
            with self.subTest(sender=sender, to=to), self.assertRaises(Refused):
                self.save(dict(body, to=to, teacher_only=True), person=sender)
        self.assertEqual(len(self.school.seed['messages']), 6)

    def test_due_time_validation_is_strict_and_atomic(self):
        body = {'class': 'class-7a', 'title': 'Next', 'instructions': 'Look.'}
        before = copy.deepcopy(self.school.seed)
        for value in (None, '', '2026-12-31', '2026-12-31T12:00:00+00:00', '2026-12-31T12:00:00.0Z', '2026-12-31T24:00:00Z', '2027-02-29T12:00:00Z', '2026-12-23T12:00:00Z'):
            with self.subTest(value=value), self.assertRaises(Refused):
                self.save(dict(body, due_at=value), 'assignments', 'teacher-1')
        with self.assertRaises(Refused):
            self.save(dict(body, due_at='2026-12-30T12:00:00Z', deadline='2026-12-30T12:00:00Z'), 'assignments', 'teacher-1')
        self.assertEqual(self.school.seed, before)

    def test_private_repeat_rechecks_permission_and_preserves_visibility(self):
        body, row = self.private_message()
        self.assertEqual(self.save(body)[1], row)
        with self.assertRaises(Refused):
            self.save(dict(body, teacher_only=False))
        self.school.seed['classes'][1]['teachers'] = ['teacher-2']
        with self.assertRaises(Refused):
            self.save(body)

    def test_message_replay_is_bound_to_the_sender(self):
        body = {'to': 'parent-1', 'about_pupil': 'pupil-5', 'text': 'A shared update', 'teacher_only': False}
        first = self.save(body, person='teacher-1', action='same-form')[1]
        second = self.save(body, person='teacher-2', action='same-form')[1]
        self.assertNotEqual(first['id'], second['id'])
        self.assertEqual((first['from'], second['from']), ('teacher-1', 'teacher-2'))
        self.assertEqual(self.save(body, person='teacher-1', action='same-form')[1], first)
        self.assertEqual(self.save(body, person='teacher-2', action='same-form')[1], second)
        self.assertEqual(len(self.school.seed['messages']), 8)

    def test_privacy_switch_off_is_detected(self):
        _, row = self.private_message()
        self.assertNotIn(row['id'], [m['id'] for m in self.read('parent-1', 'messages', 1)['items']])
        # Deliberately disable the single read-policy decision in this test only.
        original = self.school.can_read_message
        self.school.can_read_message = lambda person, message: True
        try:
            for version in (1, 2):
                self.assertIn(row['id'], [m['id'] for m in self.read('parent-1', 'messages', version)['items']])
        finally:
            self.school.can_read_message = original

    def test_non_ascii_dates_refuse_without_poisoning_either_version(self):
        for version in (1, 2):
            key = 'deadline' if version == 1 else 'due_at'
            before = copy.deepcopy(self.school.seed)
            with self.subTest(version=version), self.assertRaises(Refused):
                self.save({'class': 'class-7a', 'title': 'Invalid date', 'instructions': 'Must not save.',
                           key: '２０２０-01-01T00:00:00Z'}, 'assignments', 'teacher-1', version)
            self.assertEqual(self.school.seed, before)

    def test_decimal_ids_refuse_without_poisoning_either_version(self):
        for version in (1, 2):
            before = copy.deepcopy(self.school.seed)
            with self.subTest(version=version), self.assertRaises(Refused):
                self.save({'assignment': 5.0, 'work': 'Decimal ID'}, 'submissions', 'pupil-1', version)
            self.assertEqual(self.school.seed, before)


if __name__ == '__main__':
    unittest.main(verbosity=2)
