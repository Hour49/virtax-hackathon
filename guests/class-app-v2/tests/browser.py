"""Real server and form checks in Chromium with page JavaScript disabled."""
import json
import os
from pathlib import Path
import re
import unittest
from urllib.parse import urlencode
from playwright.sync_api import sync_playwright

APP = Path(__file__).resolve().parents[1]
BASE = os.environ.get('BASE_URL', 'http://stub:8080')
SCREENSHOTS = Path('/screenshots')


class BrowserTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.playwright = sync_playwright().start()
        cls.browser = cls.playwright.chromium.launch(executable_path='/usr/bin/chromium', args=['--no-sandbox'])

    @classmethod
    def tearDownClass(cls):
        cls.browser.close()
        cls.playwright.stop()

    def setUp(self):
        self.context = self.browser.new_context(java_script_enabled=False, viewport={'width': 1280, 'height': 900})
        self.context.set_default_timeout(7000)
        self.page = self.context.new_page()
        self.context.request.post(BASE + '/__test/reset')
        self.as_person('pupil-1')

    def tearDown(self):
        if self._outcome.result.errors or self._outcome.result.failures:
            for test, detail in self._outcome.result.errors + self._outcome.result.failures:
                if test is self:
                    print(detail, flush=True)
        self.context.close()

    def as_person(self, person):
        response = self.page.goto(BASE + '/__dev/as/' + person)
        self.assertEqual(response.status, 200)
        return self.page

    def state(self):
        return self.context.request.get(BASE + '/__test/state').json()

    def fault(self, path, mode):
        self.context.request.post(BASE + '/__test/fault', data={'path': path, 'mode': mode})

    def post_form(self, path, fields, form=None):
        if form is None:
            form = self.page.locator('input[name="_form_id"]').input_value()
        return self.context.request.post(BASE + path, data=urlencode({'_form_id': form, **fields}),
            headers={'Origin': BASE, 'Content-Type': 'application/x-www-form-urlencoded'}, max_redirects=0)

    def assert_literal(self, selector, text):
        element = self.page.locator(selector)
        self.assertEqual(element.text_content().strip(), text)
        self.assertEqual(element.locator('em, img, script, [onerror]').count(), 0)

    def school_time(self, now):
        response = self.context.request.post(BASE + '/__test/fault', data={
            'path': '/v2/me', 'mode': 'school-time', 'now': now})
        self.assertEqual(response.status, 200)

    def test_health_without_identity(self):
        context = self.browser.new_context(java_script_enabled=False)
        result = context.request.get(BASE + '/health')
        self.assertEqual(result.status, 200)
        self.assertEqual(result.json(), {'status': 'ok', 'warmed': sum(1 for folder in ('public', 'pages', 'lib') for _ in (APP / folder).rglob('*.php'))})
        context.close()

    def test_data_endpoint_refuses_unknown_methods_uniformly(self):
        for method in ['GET', 'POST', 'PUT', 'DELETE', 'PATCH', 'OPTIONS', 'TRACE', 'UNKNOWN']:
            response = self.context.request.fetch('http://stub:9000/v2/me', method=method)
            self.assertEqual(response.status, 403, method)
            self.assertEqual(response.json(), {'error': 'refused'}, method)
            self.assertEqual(response.headers['cache-control'], 'no-store')

    def test_all_ten_people_and_role_pages(self):
        for person in self.state()['seed']['people']:
            with self.subTest(person=person['id']):
                self.as_person(person['id'])
                self.assertIn(person['name'], self.page.locator('h1').inner_text())
                for path in ['/assignments', '/upcoming', '/messages']:
                    self.assertEqual(self.page.goto(BASE + path).status, 200)
                for path in ['/new-assignment', '/submissions']:
                    self.assertEqual(self.page.goto(BASE + path).status, 200 if person['role'] == 'teacher' else 403)
                self.page.goto(BASE + '/assignments')
                titles = self.page.locator('[id^="assignment-"]').all_inner_texts()
                expected = 8 if person['id'] in ['teacher-1', 'parent-1'] else 2 if person['id'] in ['teacher-2', 'pupil-5', 'pupil-6'] else 6
                self.assertEqual(len(titles), expected)

    def test_assignment_id_contains_the_whole_row(self):
        self.page.goto(BASE + '/assignments')
        row = self.page.locator('#assignment-5')
        self.assertEqual(row.evaluate('(node) => node.tagName'), 'LI')
        self.assertIn('Class 7a', row.inner_text())
        self.assertIn('Due date and time:', row.inner_text())
        self.assertIn('Not handed in', row.inner_text())
        self.assertEqual(row.locator('a').count(), 1)
        row.locator('a').click()
        self.assertIn('/assignment?id=5', self.page.url)

    def test_hand_in_accepts_16384_characters_with_line_breaks(self):
        work = ('x' * 1023 + '\n') * 16
        self.page.goto(BASE + '/assignment?id=5')
        self.page.get_by_label('Work', exact=True).fill(work)
        with self.page.expect_response(lambda r: r.request.method == 'POST') as saved:
            self.page.get_by_role('button', name='Hand in', exact=True).click()
        self.assertEqual(saved.value.status, 303)
        submission = next(s for s in self.state()['seed']['submissions'] if s['assignment'] == 5)
        self.assertEqual(submission['work'], work)

    def test_parent_sees_each_child_in_one_class(self):
        seed = self.state()['seed']
        seed['parents'][0]['children'].append('pupil-2')
        reset = self.context.request.post(BASE + '/__test/reset', data={'seed': seed})
        self.assertEqual(reset.status, 200)
        self.as_person('parent-1')
        self.page.goto(BASE + '/assignment?id=1')
        self.assertIn('Ana Mără', self.page.locator('#person-pupil-1').inner_text())
        self.assertIn('Handed in', self.page.locator('#person-pupil-1').inner_text())
        self.assertIn("Dorian O'Vale", self.page.locator('#person-pupil-2').inner_text())
        self.assertIn('Not handed in', self.page.locator('#person-pupil-2').inner_text())
        self.assertEqual(self.page.locator('#person-pupil-5').count(), 0)
        for width in (390, 1280):
            self.page.set_viewport_size({'width': width, 'height': 900})
            self.assertTrue(self.page.evaluate('document.documentElement.scrollWidth <= innerWidth'))
            self.page.screenshot(path=str(SCREENSHOTS / f'parent-two-children-{width}.png'), full_page=True)

    def test_pupil_hand_in_and_identical_repeat(self):
        self.page.goto(BASE + '/assignment?id=5')
        form = self.page.locator('input[name="_form_id"]').input_value()
        self.page.get_by_label('Work', exact=True).fill("A leaf's edge is green.\nMy second line.")
        with self.page.expect_response(lambda r: r.request.method == 'POST') as saved:
            self.page.get_by_role('button', name='Hand in', exact=True).click()
        self.assertEqual(saved.value.request.header_value('origin'), BASE)
        self.assertEqual(saved.value.status, 303)
        self.assertIn('Handed in', self.page.locator('main').inner_text())
        self.assertEqual(self.page.locator('textarea').count(), 0)
        repeat = self.context.request.post(BASE + '/assignment?id=5', data=saved.value.request.post_data, headers={'Origin': BASE, 'Content-Type': 'application/x-www-form-urlencoded'}, max_redirects=0)
        self.assertEqual(repeat.status, 303)
        rows = [s for s in self.state()['seed']['submissions'] if s['assignment'] == 5 and s['pupil'] == 'pupil-1']
        self.assertEqual(len(rows), 1)

    def test_late_hand_in(self):
        self.page.goto(BASE + '/assignment?id=3')
        self.assertIn('You can still hand in', self.page.inner_text('main'))
        self.page.get_by_label('Work', exact=True).fill('My late answer')
        self.page.get_by_role('button', name='Hand in', exact=True).click()
        self.assertIn('Handed in late', self.page.inner_text('main'))

    def test_teacher_assignment_and_class_overview(self):
        self.as_person('teacher-1')
        self.page.goto(BASE + '/new-assignment')
        self.page.get_by_label('Class', exact=True).select_option(label='7b')
        self.page.get_by_label('Title', exact=True).fill('A new observation')
        self.page.get_by_label('Instructions', exact=True).fill('Look. Write. Discuss.')
        self.page.get_by_label('Due date and time', exact=True).fill('2026-12-30T16:00')
        with self.page.expect_response(lambda r: r.request.method == 'POST') as saved:
            self.page.get_by_role('button', name='Set assignment', exact=True).click()
        self.assertEqual(saved.value.status, 303)
        self.assertIn('A new observation', self.page.inner_text('main'))
        self.page.goto(BASE + '/submissions?assignment=1')
        self.assertIn("Dorian O'Vale", self.page.inner_text('main'))
        self.assertIn('Handed in late', self.page.inner_text('#person-pupil-4'))
        self.assertIn('Not handed in', self.page.inner_text('#person-pupil-2'))
        self.assertEqual(self.page.locator('tbody tr').count(), 4)

    def test_messages_each_sender_role_and_parent_notice(self):
        for person, to, pupil in [('pupil-5', 'Toma Brin', 'Lina Mără'), ('teacher-1', 'Iona Mără', 'Ana Mără')]:
            self.as_person(person)
            self.page.goto(BASE + '/messages')
            if person.startswith('pupil'):
                self.assertIn('Only you and the receiving teacher can read it.', self.page.inner_text('main'))
                self.assertIn('Your parents can read messages you send to your teachers unless', self.page.locator('.notice').inner_text())
            self.page.get_by_label('Recipient', exact=True).select_option(label=to)
            self.page.get_by_label('Pupil', exact=True).select_option(label=pupil)
            self.page.get_by_label('Message', exact=True).fill('A kind message from ' + person)
            with self.page.expect_response(lambda r: r.request.method == 'POST') as saved:
                self.page.get_by_role('button', name='Send message', exact=True).click()
            self.assertEqual(saved.value.status, 303)
            self.assertIn('A kind message from ' + person, self.page.inner_text('main'))
        self.as_person('parent-1')
        self.page.goto(BASE + '/messages')
        self.assertEqual(self.page.locator('form').count(), 0)
        self.assertIn('A kind message from pupil-5', self.page.inner_text('main'))
        self.assertIn('A kind message from teacher-1', self.page.inner_text('main'))
        self.assertNotIn('The next task has six short steps.', self.page.inner_text('main'))

    def test_private_message_form_and_visibility(self):
        self.as_person('pupil-5')
        self.page.goto(BASE + '/messages')
        self.page.get_by_label('Recipient', exact=True).select_option('teacher-1')
        self.page.get_by_label('Pupil', exact=True).select_option('pupil-5')
        self.page.get_by_label('Message', exact=True).fill('Please keep this between us.')
        self.page.get_by_label('Only for the teacher', exact=True).check()
        self.page.get_by_role('button', name='Send message', exact=True).click()
        self.assertIn('Only for the teacher', self.page.locator('ol.messages').inner_text())
        for person, visible in [('teacher-1', True), ('teacher-2', False), ('parent-1', False), ('pupil-6', False)]:
            self.as_person(person)
            self.page.goto(BASE + '/messages')
            self.assertEqual('Please keep this between us.' in self.page.inner_text('main'), visible)

    def test_private_message_errors_preserve_choice_and_text(self):
        self.page.goto(BASE + '/messages')
        self.page.get_by_label('Recipient', exact=True).select_option('teacher-1')
        self.page.get_by_label('Pupil', exact=True).select_option('pupil-1')
        self.page.get_by_label('Message', exact=True).fill('Please keep my private draft.')
        self.page.get_by_label('Only for the teacher', exact=True).check()
        self.fault('/v2/messages', 'write-failed')
        self.page.get_by_role('button', name='Send message', exact=True).click()
        self.assertTrue(self.page.get_by_label('Only for the teacher', exact=True).is_checked())
        self.assertEqual(self.page.get_by_label('Message', exact=True).input_value(), 'Please keep my private draft.')
        self.assertIn('could not confirm', self.page.inner_text('main'))

    def test_pupil_invalid_privacy_value_never_saves_a_shared_message(self):
        self.page.goto(BASE + '/messages')
        before = self.state()
        for value in ('0', 'yes'):
            with self.subTest(value=value):
                result = self.post_form('/messages', {'to': 'teacher-1', 'about_pupil': 'pupil-1',
                    'text': 'This must never become shared.', 'teacher_only': value})
                self.assertEqual(result.status, 422)
                self.assertIn('id="teacher_only-error"', result.text())
                self.assertNotIn('location', result.headers)
                after = self.state()
                self.assertEqual(after['seed']['messages'], before['seed']['messages'])
                self.assertEqual([row for row in after['trace'] if row['method'] == 'POST'], [])

    def test_teacher_cannot_post_any_privacy_field(self):
        self.as_person('teacher-1')
        self.page.goto(BASE + '/messages')
        before = self.state()['seed']['messages']
        # 0/yes would produce 422 without the teacher guard; 1 would reach this write fault.
        self.fault('/v2/messages', 'write-failed')
        for value in ('0', 'yes', '1'):
            with self.subTest(value=value):
                result = self.post_form('/messages', {'to': 'pupil-1', 'about_pupil': 'pupil-1',
                    'text': 'A teacher cannot choose pupil privacy.', 'teacher_only': value})
                self.assertEqual(result.status, 403)
                self.assertNotIn('location', result.headers)
                state = self.state()
                self.assertEqual(state['seed']['messages'], before)
                self.assertEqual([row for row in state['trace'] if row['method'] == 'POST'], [])

    def test_exact_due_submission_has_the_whole_on_time_badge(self):
        seed = self.state()['seed']
        work = next(row for row in seed['submissions'] if row['id'] == 11)
        assignment = next(row for row in seed['assignments'] if row['id'] == work['assignment'])
        self.assertEqual(work['submitted_at'], assignment['due_at'])
        self.as_person('pupil-4')
        self.page.goto(BASE + '/assignment?id=4')
        self.assert_literal('#submission-11 .badge', 'Handed in')
        self.assert_literal('.due-panel .badge', 'Handed in')
        self.page.goto(BASE + '/assignments')
        self.assert_literal('#assignment-4 .badge', 'Handed in')
        self.as_person('teacher-1')
        self.page.goto(BASE + '/submissions?assignment=4')
        self.assert_literal('#person-pupil-4 .badge', 'Handed in')

    def test_due_equal_to_school_time_is_not_overdue(self):
        self.school_time('2026-12-24T16:00:00Z')
        self.page.goto(BASE + '/assignment?id=5')
        self.assert_literal('.due-panel .badge', 'Not handed in')
        self.assertEqual(self.page.locator('.hand-in-panel .notice').count(), 0)
        self.assertEqual(self.page.get_by_role('button', name='Hand in', exact=True).count(), 1)
        self.school_time('2026-12-24T16:00:01Z')
        self.page.goto(BASE + '/assignment?id=5')
        self.assert_literal('.due-panel .badge', 'Not handed in · overdue')
        self.assert_literal('.hand-in-panel .notice', 'The due date and time has passed. You can still hand in your work.')

    def test_new_assignment_due_equal_to_school_time_is_a_form_error(self):
        self.as_person('teacher-1')
        # The data clock remains earlier, so only the form's comparison can refuse this deadline.
        self.school_time('2026-12-24T16:00:00Z')
        self.page.goto(BASE + '/new-assignment')
        before = self.state()['seed']['assignments']
        result = self.post_form('/new-assignment', {'class': 'class-7a', 'title': 'Due right now',
            'instructions': 'Do not save this assignment.', 'due_at': '2026-12-24T16:00'})
        self.assertEqual(result.status, 422)
        self.assertIn('id="due_at-error"', result.text())
        self.assertIn('Enter a due date and time after 24 Dec 2026, 16:00 UTC.', result.text())
        self.assertNotIn('location', result.headers)
        state = self.state()
        self.assertEqual(state['seed']['assignments'], before)
        self.assertEqual([row for row in state['trace'] if row['method'] == 'POST'], [])

    def test_upcoming_scoped_work_and_boundary(self):
        for person, ids in [('pupil-1', ['assignment-5', 'assignment-6']),
                            ('pupil-5', ['assignment-8']),
                            ('parent-1', ['assignment-5', 'assignment-6', 'assignment-8']),
                            ('teacher-2', ['assignment-8'])]:
            self.as_person(person)
            self.assertEqual(self.page.goto(BASE + '/upcoming').status, 200)
            self.assertEqual(self.page.locator('li[id^="assignment-"]').evaluate_all('(nodes) => nodes.map(n => n.id)'), ids)
        self.as_person('teacher-1')
        self.fault('/v2/assignments', 'failed')
        self.assertEqual(self.page.goto(BASE + '/upcoming').status, 502)
        self.assertNotIn('No upcoming work', self.page.inner_text('main'))
        self.fault('/v2/assignments', '')
        self.page.goto(BASE + '/new-assignment')
        self.assertEqual(self.post_form('/upcoming', {}).status, 405)

    def test_upcoming_uses_api_time_and_has_an_empty_state(self):
        # A fixed school clock proves this page does not use the app's wall clock.
        self.context.request.post(BASE + '/__test/fault', data={
            'path': '/v2/me', 'mode': 'school-time', 'now': '2026-12-24T16:00:00Z'})
        self.page.goto(BASE + '/upcoming')
        self.assertEqual(self.page.locator('li[id^="assignment-"]').count(), 2)
        self.assertNotIn('overdue', self.page.inner_text('main'))
        self.context.request.post(BASE + '/__test/fault', data={
            'path': '/v2/me', 'mode': 'school-time', 'now': '2026-12-24T16:00:01Z'})
        self.page.goto(BASE + '/upcoming')
        self.assertEqual(self.page.locator('li[id^="assignment-"]').count(), 0)
        self.assertEqual(self.page.get_by_role('heading', name='No upcoming work').count(), 1)
        self.page.get_by_role('link', name='View all assignments').click()
        self.assertEqual(self.page.locator('[id^="assignment-"]').count(), 6)

    def test_object_in_place_of_list_is_unavailable_not_empty(self):
        for resource in ('assignments', 'submissions'):
            self.fault('/v2/' + resource, 'object-list')
            self.assertEqual(self.page.goto(BASE + '/upcoming').status, 502)
            self.assertIn('Page unavailable', self.page.inner_text('main'))
            self.assertNotIn('No upcoming work', self.page.inner_text('main'))
            self.fault('/v2/' + resource, '')

    def test_escaping_and_no_active_content(self):
        self.page.goto(BASE + '/messages')
        self.assertIn("<script>alert('hello')</script>", self.page.inner_text('#message-1'))
        self.assertEqual(self.page.locator('script, [style], [onclick], [onsubmit]').count(), 0)
        self.assertIn('&lt;script&gt;', self.page.content())
        self.as_person('pupil-2')
        self.assertIn("Dorian O'Vale", self.page.inner_text('h1'))
        self.page.goto(BASE + '/messages')
        self.page.get_by_label('Recipient', exact=True).select_option(label='Mira Lumen')
        self.page.get_by_label('Pupil', exact=True).select_option(label="Dorian O'Vale")
        self.page.get_by_label('Message', exact=True).fill('<img src=x onerror=alert(1)> & "quote"')
        self.page.get_by_role('button', name='Send message', exact=True).click()
        self.assertEqual(self.page.locator('img, script, [onerror]').count(), 0)
        self.assertIn('<img src=x onerror=alert(1)> & "quote"', self.page.inner_text('main'))

    def test_assignment_and_message_text_is_literal_for_every_role(self):
        title = '<em>Field notes</em> </title><img src=x onerror=alert(1)> & "double" \'single\''
        instructions = '<em>Look carefully</em> & "read"\nThen compare leaves.'
        work = '<em>My answer</em> & "work"\n<img src=x onerror=alert(1)>'
        message = '<em>My question</em> & "message"\n<img src=x onerror=alert(1)>'
        self.as_person('teacher-1')
        self.page.goto(BASE + '/new-assignment')
        result = self.post_form('/new-assignment', {'class': 'class-7a', 'title': title,
            'instructions': instructions, 'due_at': '2026-12-30T16:00'})
        self.assertEqual(result.status, 303)
        assignment = self.state()['seed']['assignments'][-1]['id']
        self.as_person('pupil-1')
        self.page.goto(BASE + f'/assignment?id={assignment}')
        self.assertEqual(self.post_form(f'/assignment?id={assignment}', {'work': work}).status, 303)
        submission = self.state()['seed']['submissions'][-1]['id']
        self.page.goto(BASE + '/messages')
        self.assertEqual(self.post_form('/messages', {'to': 'teacher-1', 'about_pupil': 'pupil-1',
            'text': message}).status, 303)
        message_id = self.state()['seed']['messages'][-1]['id']
        for person in ('pupil-1', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                self.assertEqual(self.page.goto(BASE + f'/assignment?id={assignment}').status, 200)
                self.assert_literal('h1', title)
                self.assertEqual(self.page.title(), title + ' · Classroom')
                self.assert_literal('.instructions-panel .prose', instructions)
                self.assert_literal(f'#submission-{submission} .prose', work)
                for route in ('/assignments', '/upcoming'):
                    self.page.goto(BASE + route)
                    self.assert_literal(f'#assignment-{assignment} h2 a', title)
                self.page.goto(BASE + '/messages')
                self.assert_literal(f'#message-{message_id} .prose', message)
        self.as_person('teacher-1')
        self.page.goto(BASE + f'/submissions?assignment={assignment}')
        self.assert_literal(f'.assignment-picker a[href="/submissions?assignment={assignment}"]', 'Class 7a · ' + title)
        self.assert_literal(f'#assignment-{assignment} h2', title)
        self.assert_literal(f'#submission-{submission} .prose', work)

    def test_person_and_class_names_are_literal_on_every_render_path(self):
        seed = self.state()['seed']
        names = {row['id']: '<em>' + row['name'] + '</em> & "quote"' for row in seed['people'] + seed['classes']}
        for person in ('pupil-1', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                self.fault('/v2/me', 'me-names')
                self.assertEqual(self.page.goto(BASE + '/').status, 200)
                self.assert_literal('.identity strong', names[person])
                self.assert_literal('h1', 'Hello, ' + names[person] + '.')
                if person == 'parent-1':
                    self.assert_literal('#person-pupil-1 h3', names['pupil-1'])
                    self.assert_literal('#person-pupil-1 a', 'Work for ' + names['pupil-1'])
                    self.assert_literal('#person-pupil-1 p', 'Class ' + names['class-7a'])
                else:
                    self.assert_literal('.class-list li:first-child a', 'Class ' + names['class-7a'])
                    self.assert_literal('.class-list li:first-child span', names['teacher-1'])
                self.page.goto(BASE + '/assignment?id=1')
                self.assert_literal('.assignment-heading .eyebrow', 'CLASS ' + names['class-7a'])
                prefix = '#person-pupil-1' if person == 'parent-1' else '#submission-1'
                self.assert_literal(prefix + ' h2', 'Work from ' + names['pupil-1'])
                self.page.goto(BASE + '/assignments')
                self.assert_literal('#assignment-1 .record-meta span:first-child', 'Class ' + names['class-7a'])
                if person != 'pupil-1':
                    self.assert_literal('.filters a[href="/assignments?class=class-7a"]', 'Class ' + names['class-7a'])
                self.page.goto(BASE + '/upcoming')
                self.assert_literal('#assignment-5 .eyebrow', 'CLASS ' + names['class-7a'])
                self.page.goto(BASE + '/messages')
                sender_recipient = self.page.locator('#message-1 strong')
                self.assertEqual(' '.join(sender_recipient.text_content().split()), names['teacher-1'] + ' → ' + names['pupil-1'])
                self.assertEqual(sender_recipient.locator('em').count(), 0)
                self.assert_literal('#message-1 .muted', 'About ' + names['pupil-1'])
                if person != 'parent-1':
                    recipient = 'teacher-1' if person == 'pupil-1' else 'pupil-1'
                    self.assert_literal(f'#to option[value="{recipient}"]', names[recipient])
                    self.assert_literal('#about_pupil option[value="pupil-1"]', names['pupil-1'])
        self.as_person('teacher-1')
        self.page.goto(BASE + '/submissions?assignment=1')
        self.assert_literal('#person-pupil-1 th', names['pupil-1'])
        self.assert_literal('caption', 'Hand-ins for class ' + names['class-7a'])
        self.assert_literal('#assignment-1 > p', 'Class ' + names['class-7a'] + ' · Due date and time: 14 Dec 2026, 16:00 UTC')
        self.assert_literal('.assignment-picker a[href="/submissions?assignment=1"]', 'Class ' + names['class-7a'] + ' · Observe the winter sky')
        self.page.goto(BASE + '/new-assignment')
        self.assert_literal('#class option[value="class-7a"]', names['class-7a'])

    def test_invalid_form_redisplays_markup_as_literal_input(self):
        self.as_person('teacher-1')
        self.page.goto(BASE + '/new-assignment')
        title = '<em>Title</em> & "quote" \'apostrophe\''
        instructions = '</textarea><img src=x onerror=alert(1)> & "draft"'
        result = self.post_form('/new-assignment', {'class': 'class-7a', 'title': title,
            'instructions': instructions, 'due_at': '2026-12-01T10:00'})
        self.assertEqual(result.status, 422)
        self.page.set_content(result.text())
        self.assertEqual(self.page.get_by_label('Title', exact=True).input_value(), title)
        self.assertEqual(self.page.get_by_label('Instructions', exact=True).input_value(), instructions)
        self.assertEqual(self.page.locator('img, em, script, [onerror]').count(), 0)

    def test_parent_home_names_only_shared_messages(self):
        self.as_person('parent-1')
        card = self.page.locator('.summary-grid .panel').filter(has=self.page.get_by_role('heading', name='Messages to read'))
        self.assertEqual(card.locator('p:last-child').text_content(), 'Your conversations and your child’s shared messages.')

    def test_neighbouring_menu_and_assignment_text_has_whitespace(self):
        for person in ('pupil-1', 'teacher-1', 'parent-1'):
            self.as_person(person)
            nav = self.page.locator('nav[aria-label="Main"]')
            labels = nav.locator('a').all_text_contents()
            text = nav.text_content()
            for left, right in zip(labels, labels[1:]):
                self.assertRegex(text, re.escape(left) + r'\s+' + re.escape(right))
        self.page.goto(BASE + '/assignments')
        self.assertRegex(self.page.locator('#assignment-8 .record-meta').text_content(), r'Class 7b\s+Due date and time:')

    def test_form_errors_preserve_values_and_link_fields(self):
        self.as_person('teacher-1')
        self.page.goto(BASE + '/new-assignment')
        result = self.post_form('/new-assignment', {'class': '', 'title': 'Kept title', 'instructions': '', 'due_at': '2026-12-01T10:00'})
        self.assertEqual(result.status, 422)
        text = result.text()
        self.assertIn('Error: New assignment', text)
        self.assertIn('href="#instructions"', text)
        self.assertIn('href="#due_at"', text)
        self.assertIn('value="Kept title"', text)
        self.assertNotIn('Location', result.headers)

    def test_failed_or_refused_reads_are_never_empty_success(self):
        for mode, status in [('refused', 403), ('failed', 502), ('disconnect', 502), ('malformed', 502)]:
            self.fault('/v2/assignments', mode)
            response = self.page.goto(BASE + '/assignments')
            self.assertEqual(response.status, status)
            self.assertIn('Page unavailable', self.page.inner_text('main'))
            self.assertNotIn('No assignments yet', self.page.inner_text('main'))
            self.assertEqual(self.page.locator('[id^="assignment-"]').count(), 0)
        self.fault('/v2/assignments', '')
        self.fault('/v2/submissions', 'failed')
        self.assertEqual(self.page.goto(BASE + '/assignment?id=5').status, 502)
        self.assertEqual(self.page.locator('form').count(), 0)

    def test_failed_save_keeps_work_and_does_not_retry(self):
        self.page.goto(BASE + '/assignment?id=5')
        self.fault('/v2/submissions', 'failed')
        # Failure on the read must also stop the save; now inject only a write failure.
        self.fault('/v2/submissions', 'write-failed')
        self.page.get_by_label('Work', exact=True).fill('Please keep my answer')
        self.page.get_by_role('button', name='Hand in', exact=True).click()
        self.assertIn('could not confirm whether your changes were saved', self.page.inner_text('main'))
        self.assertEqual(self.page.get_by_label('Work', exact=True).input_value(), 'Please keep my answer')
        self.assertEqual(len([s for s in self.state()['seed']['submissions'] if s['assignment'] == 5]), 0)

    def test_interrupted_or_malformed_save_is_an_unknown_outcome(self):
        for mode in ['write-disconnect', 'write-malformed']:
            self.context.request.post(BASE + '/__test/reset')
            self.page.goto(BASE + '/assignment?id=5')
            self.fault('/v2/submissions', mode)
            self.page.get_by_label('Work', exact=True).fill('Saved, but the reply failed')
            with self.page.expect_response(lambda r: r.request.method == 'POST') as saved:
                self.page.get_by_role('button', name='Hand in', exact=True).click()
            self.assertEqual(saved.value.status, 502)
            self.assertIn('could not confirm whether your changes were saved', self.page.inner_text('main'))
            self.assertEqual(self.page.get_by_label('Work', exact=True).input_value(), 'Saved, but the reply failed')
            self.assertEqual(len([s for s in self.state()['seed']['submissions'] if s['assignment'] == 5]), 1)
            self.assertEqual(len([t for t in self.state()['trace'] if t['method'] == 'POST']), 1)
            self.page.goto(BASE + '/assignment?id=5')
            self.assertIn('Saved, but the reply failed', self.page.inner_text('main'))
            self.assertEqual(self.page.locator('form').count(), 0)

    def test_router_form_binding_and_header_stripping(self):
        self.page.goto(BASE + '/assignment?id=5')
        form = self.page.locator('input[name="_form_id"]').input_value()
        result = self.context.request.post(BASE + '/assignment?id=5', data=urlencode({'_form_id': form, 'work': 'bad'}), headers={'Content-Type': 'application/x-www-form-urlencoded', 'Origin': 'http://other.test'})
        self.assertEqual(result.status, 403)
        result = self.post_form('/assignment?id=5', {'work': 'bad'}, '0' * 32)
        self.assertEqual(result.status, 403)
        self.as_person('pupil-2')
        self.assertEqual(self.post_form('/assignment?id=5', {'work': 'bad'}, form).status, 403)
        spoof = self.context.request.get(BASE + '/messages', headers={'X-App-Pass': 'pretend-teacher', 'X-App-Form-Id': '0' * 32, 'X-App-Step': '1'})
        self.assertEqual(spoof.status, 200)
        self.assertIn("Dorian O&#039;Vale", spoof.text())
        self.assertTrue(all(t['forwarded_pass'] for t in self.state()['trace']))
        self.assertTrue(all(t['step'] is None and t['form'] is None for t in self.state()['trace'] if t['method'] == 'GET'))

    def test_real_contract_examples_render(self):
        self.as_person('teacher-1')
        self.fault('/v2/me', 'examples')
        response = self.page.goto(BASE + '/')
        self.assertEqual(response.status, 200)
        self.assertIn('23 Dec 2026, 12:00 UTC', self.page.inner_text('main'))
        self.fault('/v2/assignments', 'examples')
        self.assertEqual(self.page.goto(BASE + '/assignments').status, 200)
        self.assertEqual(self.page.locator('[id^="assignment-"]').count(), 8)

    def test_accessible_pages_keyboard_and_screenshots(self):
        pages = {'pupil-1': ['/', '/assignments', '/upcoming', '/assignment?id=5', '/assignment?id=6', '/messages'],
                 'teacher-1': ['/', '/assignments', '/upcoming', '/assignment?id=5', '/submissions?assignment=1', '/new-assignment', '/messages'],
                 'parent-1': ['/', '/assignments', '/upcoming', '/assignment?id=5', '/messages']}
        SCREENSHOTS.mkdir(exist_ok=True)
        for person, routes in pages.items():
            self.as_person(person)
            for width in [390, 1280]:
                self.page.set_viewport_size({'width': width, 'height': 900})
                for route in routes:
                    with self.subTest(person=person, width=width, route=route):
                        response = self.page.goto(BASE + route)
                        self.assertEqual(response.status, 200)
                        self.assertEqual(self.page.locator('main').count(), 1)
                        self.assertEqual(self.page.locator('h1').count(), 1)
                        self.assertEqual(self.page.locator('[style], script').count(), 0)
                        self.assertIn("style-src 'self'", response.headers['content-security-policy'])
                        # DevTools evaluation inspects layout; JavaScript is disabled for the page.
                        self.assertTrue(self.page.evaluate('document.documentElement.scrollWidth <= innerWidth'))
                        ids = self.page.locator('[id]').evaluate_all('(nodes) => nodes.map(n => n.id)')
                        self.assertEqual(len(ids), len(set(ids)))
                        for control in self.page.locator('input:not([type=hidden]), textarea, select').all():
                            self.assertEqual(self.page.locator('label[for="' + control.get_attribute('id') + '"]').count(), 1)
                        for form in self.page.locator('form').all():
                            self.assertEqual(form.get_attribute('method'), 'post')
                            self.assertRegex(form.locator('input[name="_form_id"]').input_value(), '^[a-f0-9]{32}$')
                        self.page.keyboard.press('Tab')
                        self.assertEqual(self.page.locator(':focus').inner_text(), 'Skip to content')
                        self.assertEqual(self.page.locator(':focus').evaluate('(n) => getComputedStyle(n).outlineStyle'), 'solid')
                        self.page.keyboard.press('Enter')
                        self.assertEqual(self.page.locator(':focus').get_attribute('id'), 'main')
                        if width == 390 and self.page.locator('caption').count():
                            self.assertGreater(self.page.locator('caption').bounding_box()['width'], 300)
                        # Capture the default view after checking the keyboard focus state.
                        self.page.goto(BASE + route)
                        name = person.split('-')[0] + '-' + (route.strip('/') or 'home').replace('?', '-').replace('=', '-')
                        self.page.screenshot(path=str(SCREENSHOTS / f'{name}-{width}.png'), full_page=True)
        self.page.set_viewport_size({'width': 320, 'height': 800})
        self.as_person('teacher-1')
        for route in ['/new-assignment', '/submissions?assignment=1', '/assignment?id=5']:
            self.page.goto(BASE + route)
            self.assertTrue(self.page.evaluate('document.documentElement.scrollWidth <= innerWidth'))


if __name__ == '__main__':
    unittest.main(verbosity=2)
