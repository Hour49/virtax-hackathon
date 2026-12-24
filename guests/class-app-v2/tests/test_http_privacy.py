"""Exercise the data HTTP handler, without the PHP app filtering responses."""
from http.client import HTTPConnection
from http.server import ThreadingHTTPServer
import json
import os
from pathlib import Path
import sys
import threading
import unittest

APP = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(APP / 'stub'))
os.environ['CONTRACTS_DIR'] = str(APP.parents[1] / 'contracts')
import server


class HttpPrivacyTests(unittest.TestCase):
    def setUp(self):
        server.STATE = server.State()
        self.http = ThreadingHTTPServer(('127.0.0.1', 0), server.DataHandler)
        self.thread = threading.Thread(target=self.http.serve_forever, daemon=True)
        self.thread.start()

    def tearDown(self):
        self.http.shutdown()
        self.http.server_close()
        self.thread.join()

    def request(self, person, path, body=None):
        token = 'development-test-' + person
        server.STATE.active[token] = {'person': person, 'expires': float('inf'),
            'write': body is not None, 'form': 'a' * 32, 'action': person, 'pass': token}
        headers = {'X-App-Pass': token}
        if body is not None:
            headers.update({'X-App-Form-Id': 'a' * 32, 'X-App-Step': '1', 'Content-Type': 'application/json'})
        connection = HTTPConnection(*self.http.server_address, timeout=5)
        try:
            connection.request('GET' if body is None else 'POST', path,
                               body=None if body is None else json.dumps(body), headers=headers)
            response = connection.getresponse()
            return response.status, json.loads(response.read()), dict(response.getheaders())
        finally:
            connection.close()

    def test_v2_private_write_never_leaks_in_v1_or_v2_http_responses(self):
        status, created, _ = self.request('pupil-5', '/v2/messages', {
            'to': 'teacher-1', 'about_pupil': 'pupil-5', 'text': 'Private over HTTP', 'teacher_only': True})
        self.assertEqual(status, 201)
        for version in (1, 2):
            for person in server.STATE.school.people:
                with self.subTest(version=version, person=person):
                    status, result, headers = self.request(person, f'/v{version}/messages?about_pupil=pupil-5')
                    self.assertEqual(status, 200)
                    self.assertEqual(headers['Cache-Control'], 'no-store')
                    visible = person in ('pupil-5', 'teacher-1')
                    self.assertEqual(created['id'] in [m['id'] for m in result['items']], visible)
                    self.assertEqual('Private over HTTP' in json.dumps(result), visible)
                    if version == 1:
                        self.assertNotIn('teacher_only', json.dumps(result))

    def test_v1_cannot_write_privacy_fields_and_malformed_queries_are_uniform(self):
        status, result, headers = self.request('pupil-5', '/v1/messages', {
            'to': 'teacher-1', 'about_pupil': 'pupil-5', 'text': 'No downgrade', 'teacher_only': True})
        self.assertEqual((status, result), (403, {'error': 'refused'}))
        self.assertEqual(headers['Cache-Control'], 'no-store')
        for path in ('/v2/messages?teacher_only=false',
                     '/v1/messages?about_pupil=pupil-5&about_pupil=pupil-1', '/v3/messages'):
            status, result, _ = self.request('parent-1', path)
            self.assertEqual((status, result), (403, {'error': 'refused'}))


if __name__ == '__main__':
    unittest.main(verbosity=2)
