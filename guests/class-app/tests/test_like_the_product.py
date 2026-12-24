"""The stand-in takes what our router and data service take. Otherwise right code would fail here."""
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import sys
import threading
import unittest

APP = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(APP / 'stub'))
os.environ['CONTRACTS_DIR'] = str(APP.parents[1] / 'contracts')
import server
from data import School, Refused

FORM = 'a' * 32


class FormTests(unittest.TestCase):
    """A form goes through the router's handler to an app that only remembers what it got."""

    def setUp(self):
        self.came = came = []

        class App(BaseHTTPRequestHandler):
            def do_POST(self):
                came.append(self.rfile.read(int(self.headers['Content-Length'])))
                self.send_response(200)
                self.send_header('Content-Length', '0')
                self.end_headers()

            def log_message(self, *args):
                pass

        server.STATE = server.State()
        server.STATE.sessions['ana'] = 'pupil-1'
        server.STATE.forms[FORM] = 'ana', 'pupil-1', float('inf')
        self.servers = [ThreadingHTTPServer(('127.0.0.1', 0), handler) for handler in (App, server.RouterHandler)]
        for one in self.servers:
            threading.Thread(target=one.serve_forever, daemon=True).start()
        self.app_url, server.APP_URL = server.APP_URL, 'http://127.0.0.1:%d' % self.servers[0].server_port

    def tearDown(self):
        server.APP_URL = self.app_url
        for one in self.servers:
            one.shutdown()
            one.server_close()

    def send(self, body):
        host = '127.0.0.1:%d' % self.servers[1].server_port
        connection = HTTPConnection(host, timeout=5)
        try:
            connection.request('POST', '/steps', body, {'Origin': 'http://' + host, 'Cookie': 'classapp-dev=ana',
                               'Content-Type': 'application/x-www-form-urlencoded'})
            return connection.getresponse().status
        finally:
            connection.close()

    def test_a_group_of_checkboxes_arrives_whole_and_in_order(self):
        body = '_form_id=' + FORM + '&day=tue&note=x&day=mon&day=tue'
        self.assertEqual(self.send(body), 200)
        self.assertEqual(self.came, [body.encode()])

    def test_the_form_id_still_has_to_be_there_once(self):
        for body in ('day=mon', '_form_id=' + FORM + '&_form_id=' + FORM,
                     '_form_id=' + FORM + '&%5Fform_id=' + 'b' * 32, '_form_id=' + 'b' * 32):
            self.assertEqual(self.send(body), 403, body)
        self.assertEqual(self.came, [])

    def test_a_form_has_at_most_a_thousand_fields(self):
        fields = '_form_id=' + FORM + '&day=mon' * 999
        self.assertEqual(self.send(fields), 200)
        self.assertEqual(self.send(fields + '&day=mon'), 403)
        self.assertEqual(len(self.came), 1)


class RecordTests(unittest.TestCase):
    def setUp(self):
        self.school = School(APP.parents[1] / 'contracts')
        self.saves = 0

    def get(self, person, family, key='a'):
        return self.school.call(person, 'GET', '/v1/extras/' + family + '/' + key, {}, None)[1]

    def put(self, person, family, key, value):
        self.saves += 1
        self.school.call(person, 'PUT', '/v1/extras/' + family + '/' + key, {}, {'value': value},
                         'action-%d' % self.saves, 1)

    def test_every_wish_keeps_its_own_records_for_each_person(self):
        for family, value in (('family-steps', 1), ('family-9f2c', 2)):
            self.put('pupil-1', family, 'a', value)
        self.assertEqual(self.get('pupil-1', 'family-steps'), {'found': True, 'value': 1})
        self.assertEqual(self.get('pupil-1', 'family-9f2c'), {'found': True, 'value': 2})
        self.assertEqual(self.get('pupil-2', 'family-9f2c'), {'found': False})
        self.assertEqual(self.get('pupil-1', 'another'), {'found': False})

    def test_every_wish_has_the_limits_of_the_real_store(self):
        self.school.seed['extras'] = [{'family': 'family-9f2c', 'person': 'pupil-1', 'key': 'k%d' % n, 'value': 0}
                                      for n in range(1000)]
        with self.assertRaises(Refused):
            self.put('pupil-1', 'family-9f2c', 'one-more', 0)
        self.put('pupil-1', 'family-9f2c', 'k7', 1)
        self.put('pupil-1', 'another', 'a', 0)
        self.put('pupil-2', 'family-9f2c', 'a', 0)
        for value in (1.5, 'x' * 4096):
            with self.assertRaises(Refused):
                self.put('pupil-2', 'family-9f2c', 'a', value)

    def test_a_name_that_no_wish_can_have_is_refused(self):
        for family in ('Family', 'a%2Fb', '-a', 'a' * 65, ''):
            with self.subTest(family=family), self.assertRaises(Refused):
                self.get('pupil-1', family)


if __name__ == '__main__':
    unittest.main()
