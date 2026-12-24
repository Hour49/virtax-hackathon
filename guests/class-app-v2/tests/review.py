"""Review regressions exercised through disposable Apache and the data stub."""
from html import unescape
import http.cookiejar
import json
from pathlib import Path
import re
import subprocess
import sys
import unittest
from urllib.error import HTTPError
from urllib.parse import urlencode
from urllib.request import build_opener, HTTPCookieProcessor, HTTPRedirectHandler, Request

APP_CONTAINER, BASE = sys.argv[1:3]
APP = Path(__file__).resolve().parents[1]


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


class ReviewTests(unittest.TestCase):
    def setUp(self):
        self.files = []
        self.opener = build_opener(HTTPCookieProcessor(http.cookiejar.CookieJar()), NoRedirect)
        self.request('/__test/reset', method='POST')
        self.request('/__dev/as/pupil-1')

    def tearDown(self):
        for path in self.files:
            subprocess.run(['docker', 'exec', APP_CONTAINER, 'php', '-r', 'unlink($argv[1]);', path], check=True)

    def request(self, path, body=None, method='GET', headers=None):
        request = Request(BASE + path, data=body, method=method, headers=headers or {})
        try:
            response = self.opener.open(request, timeout=15)
        except HTTPError as error:
            response = error
        with response:
            return response.status, response.read().decode(), response.headers

    def page(self, name, handler, label='Review page'):
        source = "<?php\nreturn ['menu'=>" + json.dumps(label) + ", 'roles'=>['pupil','teacher','parent'], 'order'=>90,\n"
        source += "'handler'=>static function (DataApi $api, array $me): string {\n" + handler + "\nreturn 'Review page';\n}];\n"
        self.install(name, source)

    def install(self, name, source):
        self.assertRegex(name, r'^[A-Za-z0-9_-]+$')
        path = '/var/www/html/pages/' + name + '.php'
        self.files.append(path)
        subprocess.run(['docker', 'exec', '-i', APP_CONTAINER, 'php', '-r',
                        'file_put_contents($argv[1], stream_get_contents(STDIN));', path], input=source, text=True, check=True)

    def post(self, path, fields=None):
        status, page, _ = self.request(path)
        self.assertEqual(status, 200, page)
        form = re.search(r'name="_form_id" value="([a-f0-9]{32})"', page)
        self.assertIsNotNone(form, page)
        body = urlencode({'_form_id': form.group(1), **(fields or {})}).encode()
        return self.request(path, body, 'POST', {'Origin': BASE, 'Content-Type': 'application/x-www-form-urlencoded'})

    def result(self, body):
        match = re.search(r'<pre id="result">(.*?)</pre>', body, re.S)
        self.assertIsNotNone(match, body)
        return json.loads(unescape(match.group(1)))

    def test_extras_round_trip_distinguishes_null_and_missing(self):
        self.page('review-extras', '''
if ($_SERVER['REQUEST_METHOD'] === 'POST') {
    $before = $api->extra('family-steps', 'review-record');
    $savedNull = $api->saveExtra('family-steps', 'review-record', null);
    $readNull = $api->extra('family-steps', 'review-record');
    $savedObject = $api->saveExtra('family-steps', 'review-record', ['done'=>true]);
    $readObject = $api->extra('family-steps', 'review-record');
    $api->deleteExtra('family-steps', 'review-record');
    $after = $api->extra('family-steps', 'review-record');
    $api->deleteExtra('family-steps', 'review-record');
    echo '<pre id="result">' . h(json_encode([$before,$savedNull,$readNull,$savedObject,$readObject,$after])) . '</pre>';
} else {
    form_start('/review-extras');
    echo '<button>Save</button></form>';
}
''')
        status, body, _ = self.post('/review-extras')
        self.assertEqual(status, 200, body)
        self.assertEqual(self.result(body), [{'found': False}, {'value': None}, {'found': True, 'value': None},
                                           {'value': {'done': True}}, {'found': True, 'value': {'done': True}}, {'found': False}])
        trace = json.loads(self.request('/__test/state')[1])['trace']
        writes = [row for row in trace if row['method'] != 'GET']
        self.assertEqual([row['method'] for row in writes], ['PUT', 'PUT', 'DELETE', 'DELETE'])
        self.assertEqual([row['step'] for row in writes], [1, 2, 3, 4])
        self.assertEqual(len({row['form'] for row in writes}), 1)
        self.assertTrue(all(row['path'].startswith('/v2/extras/') for row in writes))

    def test_extras_path_segments_are_encoded(self):
        path = '/v2/extras/family%2Fsteps/one%3Ftwo%23three'
        self.request('/__test/fault', json.dumps({'path': path, 'mode': 'examples'}).encode(), 'POST')
        self.page('review-encoding', '''
$value = $api->extra('family/steps', 'one?two#three');
echo '<pre id="result">' . h(json_encode($value)) . '</pre>';
''')
        status, body, _ = self.request('/review-encoding')
        expected = json.loads((APP.parents[1] / 'contracts/class-app-v1/examples/valid-extras-get-response.json').read_text())['body']
        self.assertEqual(status, 200, body)
        self.assertEqual(self.result(body), expected)

    def test_page_names_allow_uppercase_digits_and_underscore(self):
        self.page('Week2_notes', "echo '<h1>Week two notes</h1>';", 'Week two notes')
        status, body, _ = self.request('/Week2_notes')
        self.assertEqual(status, 200, body)
        self.assertIn('<h1>Week two notes</h1>', body)
        self.assertIn('href="/Week2_notes"', body)
        self.assertIn('Week two notes', self.request('/')[1])

    def test_bad_page_does_not_break_other_pages(self):
        cases = {
            'bad-syntax': '<?php return [;',
            'bad-duplicate': '<?php function h($value) {} return [];',
            'aaa-assignment-conflict': '<?php function find_assignment() {} return [];',
            'aaa-message-conflict': '<?php function render_message() {} return [];',
            'aaa-upcoming-conflict': '<?php function upcoming_assignments() {} return [];',
            'bad-metadata': '<?php return "not a page";',
            'bad-load': '<?php echo "PRIVATE LOAD OUTPUT"; throw new RuntimeException("PRIVATE LOAD MESSAGE");',
        }
        for name, source in cases.items():
            with self.subTest(page=name):
                self.install(name, source)
                try:
                    status, body, _ = self.request('/')
                    self.assertEqual(status, 200, body)
                    self.assertIn('Hello, Ana', body)
                    self.assertNotIn('href="/' + name + '"', body)
                    self.assertNotIn('PRIVATE LOAD', body)
                    if name.startswith('aaa-'):
                        for route in ('/assignment?id=5', '/messages', '/upcoming'):
                            self.assertEqual(self.request(route)[0], 200, route)
                    failed_status, failed_body, _ = self.request('/' + name)
                    self.assertGreaterEqual(failed_status, 500)
                    self.assertIn('Page unavailable', failed_body)
                    self.assertNotIn('PRIVATE LOAD', failed_body)
                    self.assertGreaterEqual(self.request('/health')[0], 500)
                finally:
                    path = self.files.pop()
                    subprocess.run(['docker', 'exec', APP_CONTAINER, 'php', '-r', 'unlink($argv[1]);', path], check=True)


    def test_broken_libraries_only_disable_their_dependent_pages(self):
        modules = [('assignment-detail', '/assignment?id=5', 'find_assignment'),
                   ('message-view', '/messages', 'render_message'),
                   ('upcoming', '/upcoming', 'upcoming_assignments')]
        routes = ('/', '/assignments', '/assignment?id=5', '/messages', '/upcoming',
                  '/new-assignment', '/submissions?assignment=1')
        self.request('/__dev/as/teacher-1')
        for module, dependent, function in modules:
            for exception, source in [
                ('ParseError', "<?php throw new RuntimeException('PRIVATE LIBRARY TEXT') syntax error;"),
                ('RuntimeException', "<?php echo 'PRIVATE LIBRARY TEXT'; throw new RuntimeException('PRIVATE LIBRARY TEXT');"),
            ]:
                with self.subTest(module=module, exception=exception):
                    path = '/var/www/html/lib/' + module + '.php'
                    original = subprocess.check_output(['docker', 'exec', APP_CONTAINER, 'cat', path], text=True)
                    try:
                        self.write_library(path, source)
                        for route in routes:
                            status, body, _ = self.request(route)
                            self.assertEqual(status, 502 if route == dependent else 200, (module, route, body))
                            self.assertNotIn('PRIVATE LIBRARY TEXT', body)
                        self.assertEqual(self.request('/health')[0], 503)
                        # Even when a helper cannot load, an added page must not claim its names.
                        self.install('aaa-library-shadow', '<?php function ' + function + '() {} '
                                     + "return ['menu'=>'Shadow','roles'=>['teacher'],'order'=>50,"
                                     + "'handler'=>static fn()=> 'Shadow'];")
                        self.assertEqual(self.request('/aaa-library-shadow')[0], 502)
                        self.assertEqual(self.request('/')[0], 200)
                        logs = subprocess.check_output(['docker', 'logs', APP_CONTAINER], stderr=subprocess.STDOUT, text=True)
                        self.assertRegex(logs, exception + r'[^\n]*' + re.escape(module) + r'\.php:\d+')
                        self.assertNotIn('PRIVATE LIBRARY TEXT', logs)
                    finally:
                        self.write_library(path, original)
                        if self.files and self.files[-1].endswith('/aaa-library-shadow.php'):
                            temporary = self.files.pop()
                            subprocess.run(['docker', 'exec', APP_CONTAINER, 'php', '-r', 'unlink($argv[1]);', temporary], check=True)
                    self.assertEqual(self.request(dependent)[0], 200)
                    self.assertEqual(self.request('/health')[0], 200)

    def write_library(self, path, source):
        subprocess.run(['docker', 'exec', '-i', APP_CONTAINER, 'php', '-r',
                        '$p=$argv[1]; $mtime=filemtime($p); file_put_contents($p, stream_get_contents(STDIN)); touch($p,$mtime+2);',
                        path], input=source, text=True, check=True)

    def test_unexpected_error_is_logged_without_its_message(self):
        self.page('review-log', "throw new RuntimeException('PRIVATE PUPIL TEXT FOR LOG TEST');")
        status, body, _ = self.request('/review-log')
        self.assertEqual(status, 502)
        self.assertNotIn('PRIVATE PUPIL TEXT', body)
        logs = subprocess.check_output(['docker', 'logs', APP_CONTAINER], stderr=subprocess.STDOUT, text=True)
        self.assertRegex(logs, r'RuntimeException[^\n]*review-log\.php[^\n]*\b4\b')
        self.assertNotIn('PRIVATE PUPIL TEXT FOR LOG TEST', logs)

    def test_unexpected_error_text_is_hidden_even_after_error_status(self):
        for status in (403, 422):
            name = 'review-status-' + str(status)
            self.page(name, f"http_response_code({status}); throw new RuntimeException('PRIVATE STATUS MESSAGE');")
            code, body, _ = self.request('/' + name)
            self.assertEqual(code, 502)
            self.assertIn('We could not load this page. Please try opening it again.', body)
            self.assertNotIn('PRIVATE STATUS MESSAGE', body)

    def test_only_page_error_can_show_its_message(self):
        self.page('review-notice', "throw new PageError('This is a safe instruction.', 422);")
        code, body, _ = self.request('/review-notice')
        self.assertEqual(code, 422)
        self.assertIn('This is a safe instruction.', body)

    def test_readme_page_example_runs(self):
        readme = (APP / 'README.md').read_text()
        examples = re.findall(r'```php\n(.*?)```', readme, re.S)
        self.assertEqual(len(examples), 1, 'README needs one complete minimal PHP page')
        self.install('readme-example', examples[0])
        status, body, _ = self.request('/readme-example')
        self.assertEqual(status, 200, body)
        self.assertIn('<h1>', body)
        self.assertIn('href="/readme-example"', body)


if __name__ == '__main__':
    unittest.main(argv=[sys.argv[0], *sys.argv[3:]], verbosity=2)
