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

    def test_health_without_identity(self):
        context = self.browser.new_context(java_script_enabled=False)
        result = context.request.get(BASE + '/health')
        self.assertEqual(result.status, 200)
        self.assertEqual(result.json(), {'status': 'ok', 'warmed': sum(1 for folder in ('public', 'pages', 'lib') for _ in (APP / folder).rglob('*.php'))})
        context.close()

    def test_data_endpoint_refuses_unknown_methods_uniformly(self):
        for method in ['GET', 'POST', 'PUT', 'DELETE', 'PATCH', 'OPTIONS', 'TRACE', 'UNKNOWN']:
            response = self.context.request.fetch('http://stub:9000/v1/me', method=method)
            self.assertEqual(response.status, 403, method)
            self.assertEqual(response.json(), {'error': 'refused'}, method)
            self.assertEqual(response.headers['cache-control'], 'no-store')

    def test_all_ten_people_and_role_pages(self):
        for person in self.state()['seed']['people']:
            with self.subTest(person=person['id']):
                self.as_person(person['id'])
                self.assertIn(person['name'], self.page.locator('h1').inner_text())
                for path in ['/assignments', '/messages']:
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
        self.assertIn('Deadline:', row.inner_text())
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
        self.page.get_by_label('Deadline', exact=True).fill('2026-12-30T16:00')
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
                self.assertIn('Your parents can read messages you send to your teachers.', self.page.inner_text('main'))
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

    def marked_seed(self):
        """Use literal markup in each editable text kind, including RCDATA closers."""
        def marked(label):
            return f'</title></textarea><b data-review="{label}">{label}</b> & "quoted"'

        seed = self.state()['seed']
        for person in seed['people']:
            person['name'] = marked(person['id'])
        for group in seed['classes']:
            group['name'] = marked(group['id'])
        assignment = next(a for a in seed['assignments'] if a['id'] == 1)
        assignment.update(title=marked('title'), instructions=marked('instructions'))
        next(s for s in seed['submissions'] if s['id'] == 1)['work'] = marked('work')
        next(m for m in seed['messages'] if m['id'] == 1)['text'] = marked('message')
        self.assertEqual(self.context.request.post(BASE + '/__test/reset', data={'seed': seed}).status, 200)
        return seed

    def assert_literal(self, selector, expected):
        self.assertEqual(self.page.locator(selector).text_content(), expected)
        self.assertEqual(self.page.locator('[data-review]').count(), 0)

    def test_assignment_escapes_title_instructions_and_work_for_every_role(self):
        seed = self.marked_seed()
        assignment = next(a for a in seed['assignments'] if a['id'] == 1)
        work = next(s for s in seed['submissions'] if s['id'] == 1)['work']
        pupil = next(p for p in seed['people'] if p['id'] == 'pupil-1')['name']
        group = next(c for c in seed['classes'] if c['id'] == 'class-7a')['name']
        for person in ('pupil-1', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                self.assertEqual(self.page.goto(BASE + '/assignment?id=1').status, 200)
                self.assert_literal('h1', assignment['title'])
                self.assertEqual(self.page.title(), assignment['title'] + ' · Classroom')
                self.assert_literal('#assignment-1 .eyebrow', 'CLASS ' + group)
                self.assert_literal('#assignment-1 .prose', assignment['instructions'])
                self.assert_literal('#submission-1 .prose', work)
                heading = '#person-pupil-1 h2' if person == 'parent-1' else '#submission-1 h2'
                self.assert_literal(heading, 'Work from ' + pupil)

    def test_assignment_list_escapes_titles_and_classes_for_every_role(self):
        seed = self.marked_seed()
        title = next(a for a in seed['assignments'] if a['id'] == 1)['title']
        group = next(c for c in seed['classes'] if c['id'] == 'class-7a')['name']
        for person in ('pupil-1', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                self.assertEqual(self.page.goto(BASE + '/assignments').status, 200)
                self.assert_literal('#assignment-1 h2 a', title)
                self.assert_literal('#assignment-1 .record-meta span:first-child', 'Class ' + group)
                if person != 'pupil-1':
                    self.assert_literal('.filters a[href="/assignments?class=class-7a"]', 'Class ' + group)

    def test_submissions_escapes_titles_names_classes_and_work(self):
        seed = self.marked_seed()
        title = next(a for a in seed['assignments'] if a['id'] == 1)['title']
        work = next(s for s in seed['submissions'] if s['id'] == 1)['work']
        pupil = next(p for p in seed['people'] if p['id'] == 'pupil-1')['name']
        group = next(c for c in seed['classes'] if c['id'] == 'class-7a')['name']
        self.as_person('teacher-1')
        self.assertEqual(self.page.goto(BASE + '/submissions?assignment=1').status, 200)
        self.assert_literal('.assignment-picker a[aria-current="true"]', 'Class ' + group + ' · ' + title)
        self.assert_literal('#assignment-1 h2', title)
        self.assertIn('Class ' + group + ' · Deadline: ', self.page.locator('#assignment-1 > p').text_content())
        self.assert_literal('caption', 'Hand-ins for class ' + group)
        self.assert_literal('#person-pupil-1 th', pupil)
        self.assert_literal('#submission-1 .prose', work)

    def test_home_escapes_people_and_class_names_for_every_role(self):
        seed = self.marked_seed()
        names = {p['id']: p['name'] for p in seed['people']}
        group = next(c for c in seed['classes'] if c['id'] == 'class-7a')['name']
        for person in ('pupil-1', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                self.assert_literal('h1', 'Hello, ' + names[person] + '.')
                self.assert_literal('.identity strong', names[person])
                if person == 'parent-1':
                    self.assert_literal('#person-pupil-1 h3', names['pupil-1'])
                    self.assert_literal('#person-pupil-1 a', 'Work for ' + names['pupil-1'])
                    self.assert_literal('#person-pupil-1 p', 'Class ' + group)
                else:
                    self.assert_literal('.class-list li:first-child a', 'Class ' + group)
                    self.assert_literal('.class-list li:first-child span', names['teacher-1'])

    def test_messages_escapes_text_and_people_for_every_role(self):
        seed = self.marked_seed()
        names = {p['id']: p['name'] for p in seed['people']}
        message = next(m for m in seed['messages'] if m['id'] == 1)['text']
        for person in ('pupil-1', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                self.assertEqual(self.page.goto(BASE + '/messages').status, 200)
                self.assert_literal('#message-1 .record-meta strong', names['teacher-1'] + ' → ' + names['pupil-1'])
                self.assert_literal('#message-1 .prose', message)
                self.assert_literal('#message-1 p.muted', 'About ' + names['pupil-1'])
                if person != 'parent-1':
                    recipient = 'teacher-1' if person == 'pupil-1' else 'pupil-1'
                    self.assert_literal(f'#to option[value="{recipient}"]', names[recipient])
                    self.assert_literal('#about_pupil option[value="pupil-1"]', names['pupil-1'])

    def test_invalid_assignment_preserves_markup_as_literal_form_values(self):
        title = '\"><b data-review="title">Title</b> & "quoted"'
        instructions = '</textarea><b data-review="instructions">Instructions</b> & "quoted"'
        self.as_person('teacher-1')
        self.page.goto(BASE + '/new-assignment')
        self.page.get_by_label('Class', exact=True).select_option('class-7a')
        self.page.get_by_label('Title', exact=True).fill(title)
        self.page.get_by_label('Instructions', exact=True).fill(instructions)
        self.page.get_by_label('Deadline', exact=True).fill('2026-12-23T12:00')
        with self.page.expect_response(lambda r: r.request.method == 'POST') as saved:
            self.page.get_by_role('button', name='Set assignment', exact=True).click()
        self.assertEqual(saved.value.status, 422)
        self.assertEqual(self.page.get_by_label('Title', exact=True).input_value(), title)
        self.assertEqual(self.page.get_by_label('Instructions', exact=True).input_value(), instructions)
        self.assertEqual(self.page.locator('[data-review]').count(), 0)

    def test_exact_deadline_submission_has_whole_handed_in_badge(self):
        seed = self.state()['seed']
        submission = next(s for s in seed['submissions'] if s['id'] == 11)
        assignment = next(a for a in seed['assignments'] if a['id'] == submission['assignment'])
        self.assertEqual(submission['submitted_at'], assignment['deadline'])
        # Also show the existing exact-deadline record through the parent branch.
        next(p for p in seed['parents'] if p['person'] == 'parent-1')['children'].append('pupil-4')
        self.assertEqual(self.context.request.post(BASE + '/__test/reset', data={'seed': seed}).status, 200)
        for person in ('pupil-4', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                self.assertEqual(self.page.goto(BASE + '/assignment?id=4').status, 200)
                row = '#person-pupil-4' if person == 'parent-1' else '#submission-11'
                self.assertEqual(self.page.locator(row + ' .badge').text_content(), 'Handed in')
        self.as_person('pupil-4')
        self.page.goto(BASE + '/assignments')
        self.assertEqual(self.page.locator('#assignment-4 .badge').text_content(), 'Handed in')
        self.as_person('teacher-1')
        self.page.goto(BASE + '/submissions?assignment=4')
        self.assertEqual(self.page.locator('#person-pupil-4 .badge').text_content(), 'Handed in')

    def test_deadline_equal_to_now_is_not_overdue_and_has_no_late_notice(self):
        seed = self.state()['seed']
        next(a for a in seed['assignments'] if a['id'] == 5)['deadline'] = seed['now']
        self.assertEqual(self.context.request.post(BASE + '/__test/reset', data={'seed': seed}).status, 200)
        self.page.goto(BASE + '/assignment?id=5')
        self.assertEqual(self.page.get_by_role('button', name='Hand in', exact=True).count(), 1)
        self.assertEqual(self.page.locator('main .notice').count(), 0)
        self.assertNotIn('The deadline has passed', self.page.locator('main').text_content())
        self.page.goto(BASE + '/assignments')
        self.assertEqual(self.page.locator('#assignment-5 .badge').text_content(), 'Not handed in')
        self.as_person('parent-1')
        self.page.goto(BASE + '/assignment?id=5')
        self.assertEqual(self.page.locator('#person-pupil-1 .badge').text_content(), 'Not handed in')
        self.as_person('teacher-1')
        self.page.goto(BASE + '/submissions?assignment=5')
        self.assertEqual(self.page.locator('#person-pupil-1 .badge').text_content(), 'Not handed in')

    def test_new_assignment_rejects_deadline_equal_to_now_before_saving(self):
        seed = self.state()['seed']
        self.as_person('teacher-1')
        self.page.goto(BASE + '/new-assignment')
        result = self.post_form('/new-assignment', {'class': 'class-7a', 'title': 'Exactly now',
            'instructions': 'Still needs a future deadline.', 'deadline': seed['now'][:16]})
        self.assertEqual(result.status, 422)
        self.assertIn('href="#deadline"', result.text())
        self.assertIn('id="deadline-error"', result.text())
        state = self.state()
        self.assertEqual(state['seed']['assignments'], seed['assignments'])
        self.assertEqual([t for t in state['trace'] if t['method'] == 'POST'], [])

    def test_menu_links_have_whitespace_in_page_text_for_every_role(self):
        for person in ('pupil-1', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                navigation = self.page.locator('nav[aria-label="Main"]')
                labels = navigation.locator('a').all_text_contents()
                text = navigation.text_content()
                for left, right in zip(labels, labels[1:]):
                    self.assertRegex(text, re.escape(left) + r'\s+' + re.escape(right))

    def test_assignment_class_and_deadline_have_whitespace_in_page_text(self):
        for person in ('pupil-5', 'teacher-1', 'parent-1'):
            with self.subTest(person=person):
                self.as_person(person)
                self.page.goto(BASE + '/assignments')
                rows = self.page.locator('.record-meta').all_text_contents()
                class_7b = [text for text in rows if 'Class 7b' in text]
                self.assertTrue(class_7b)
                for text in class_7b:
                    self.assertRegex(text, r'Class 7b\s+Deadline:')

    def test_form_errors_preserve_values_and_link_fields(self):
        self.as_person('teacher-1')
        self.page.goto(BASE + '/new-assignment')
        result = self.post_form('/new-assignment', {'class': '', 'title': 'Kept title', 'instructions': '', 'deadline': '2026-12-01T10:00'})
        self.assertEqual(result.status, 422)
        text = result.text()
        self.assertIn('Error: New assignment', text)
        self.assertIn('href="#instructions"', text)
        self.assertIn('href="#deadline"', text)
        self.assertIn('value="Kept title"', text)
        self.assertNotIn('Location', result.headers)

    def test_failed_or_refused_reads_are_never_empty_success(self):
        for mode, status in [('refused', 403), ('failed', 502), ('disconnect', 502), ('malformed', 502)]:
            self.fault('/v1/assignments', mode)
            response = self.page.goto(BASE + '/assignments')
            self.assertEqual(response.status, status)
            self.assertIn('Page unavailable', self.page.inner_text('main'))
            self.assertNotIn('No assignments yet', self.page.inner_text('main'))
            self.assertEqual(self.page.locator('[id^="assignment-"]').count(), 0)
        self.fault('/v1/assignments', '')
        self.fault('/v1/submissions', 'failed')
        self.assertEqual(self.page.goto(BASE + '/assignment?id=5').status, 502)
        self.assertEqual(self.page.locator('form').count(), 0)

    def test_failed_save_keeps_work_and_does_not_retry(self):
        self.page.goto(BASE + '/assignment?id=5')
        self.fault('/v1/submissions', 'failed')
        # Failure on the read must also stop the save; now inject only a write failure.
        self.fault('/v1/submissions', 'write-failed')
        self.page.get_by_label('Work', exact=True).fill('Please keep my answer')
        self.page.get_by_role('button', name='Hand in', exact=True).click()
        self.assertIn('could not confirm whether your changes were saved', self.page.inner_text('main'))
        self.assertEqual(self.page.get_by_label('Work', exact=True).input_value(), 'Please keep my answer')
        self.assertEqual(len([s for s in self.state()['seed']['submissions'] if s['assignment'] == 5]), 0)

    def test_interrupted_or_malformed_save_is_an_unknown_outcome(self):
        for mode in ['write-disconnect', 'write-malformed']:
            self.context.request.post(BASE + '/__test/reset')
            self.page.goto(BASE + '/assignment?id=5')
            self.fault('/v1/submissions', mode)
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
        self.fault('/v1/me', 'examples')
        response = self.page.goto(BASE + '/')
        self.assertEqual(response.status, 200)
        self.assertIn('23 Dec 2026, 12:00 UTC', self.page.inner_text('main'))
        self.fault('/v1/assignments', 'examples')
        self.assertEqual(self.page.goto(BASE + '/assignments').status, 200)
        self.assertEqual(self.page.locator('[id^="assignment-"]').count(), 8)

    def test_accessible_pages_keyboard_and_screenshots(self):
        pages = {'pupil-1': ['/', '/assignments', '/assignment?id=5', '/assignment?id=6', '/messages'],
                 'teacher-1': ['/', '/assignments', '/assignment?id=5', '/submissions?assignment=1', '/new-assignment', '/messages'],
                 'parent-1': ['/', '/assignments', '/assignment?id=5', '/messages']}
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
