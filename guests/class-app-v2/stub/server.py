"""Local development router + data stub. No real sign-in, signatures or VM identity."""
import base64
import hashlib
from html import escape
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import secrets
import threading
import time
from urllib.error import HTTPError, URLError
from urllib.parse import parse_qsl, urlsplit
from urllib.request import Request, build_opener, HTTPRedirectHandler

from data import School, Refused

CONTRACTS = Path(os.environ.get('CONTRACTS_DIR', '/contracts'))
APP_URL = os.environ.get('APP_URL', 'http://app')
TESTING = os.environ.get('CLASSAPP_TEST') == '1'
POLICY = "default-src 'none'; style-src 'self'; img-src 'self'; form-action 'self'; base-uri 'none'; object-src 'none'; worker-src 'none'"


class State:
    def __init__(self):
        self.school = School(CONTRACTS)
        self.sessions, self.forms, self.active = {}, {}, {}
        self.faults = {}
        self.trace = []
        self.lock = threading.RLock()


STATE = State()


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def pairs(query):
    result = {}
    for key, value in parse_qsl(query, keep_blank_values=True, strict_parsing=True):
        if key in result:
            raise Refused()
        result[key] = value
    return result


def form_id(body):
    """The router looks at the form ID alone. Other names may repeat, as a group of checkboxes does."""
    fields = parse_qsl(body, keep_blank_values=True, strict_parsing=True, max_num_fields=1000)
    ids = [value for name, value in fields if name == '_form_id']
    if len(ids) != 1:
        raise Refused()
    return ids[0]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass  # Never log submitted work, passes, cookies or message bodies.

    def reply(self, status, body=b'', content_type='application/json; charset=utf-8', extra=None):
        if not isinstance(body, bytes):
            body = json.dumps(body, ensure_ascii=False, separators=(',', ':')).encode()
        self.send_response(status)
        self.send_header('Content-Type', content_type)
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Connection', 'close')
        self.send_header('X-Content-Type-Options', 'nosniff')
        self.send_header('Referrer-Policy', 'same-origin')
        self.send_header('Content-Security-Policy', POLICY)
        for key, value in (extra or {}).items():
            self.send_header(key, value)
        self.end_headers()
        self.wfile.write(body)

    def raw_body(self):
        if self.headers.get('Transfer-Encoding') or len(self.headers.get_all('Content-Length', [])) > 1:
            raise Refused()
        length = self.headers.get('Content-Length', '0')
        if not re.fullmatch(r'0|[1-9][0-9]*', length) or int(length) > 1024 * 1024:
            raise Refused()
        return self.rfile.read(int(length))

    def do_GET(self): self.dispatch()
    def do_POST(self): self.dispatch()
    def do_PUT(self): self.dispatch()
    def do_DELETE(self): self.dispatch()
    def do_PATCH(self): self.dispatch()
    def do_HEAD(self): self.dispatch()
    def do_OPTIONS(self): self.dispatch()

    def __getattr__(self, name):
        if name.startswith('do_'):
            return self.dispatch
        raise AttributeError(name)

    def dispatch(self):
        try:
            self.handle_request()
        except (Refused, ValueError, UnicodeError, KeyError):
            self.reply(403, {'error': 'refused'})


class DataHandler(Handler):
    def handle_request(self):
        for key in ('X-App-Pass', 'X-App-Form-Id', 'X-App-Step'):
            if len(self.headers.get_all(key, [])) > 1:
                raise Refused()
        token = self.headers.get('X-App-Pass', '')
        with STATE.lock:
            active = STATE.active.get(token)
            if not active or active['expires'] <= time.monotonic():
                raise Refused()
        split = urlsplit(self.path)
        if split.fragment or split.netloc:
            raise Refused()
        query = pairs(split.query)
        for key in ('assignment',):
            if key in query:
                if not re.fullmatch(r'[1-9][0-9]*', query[key]):
                    raise Refused()
                query[key] = int(query[key])
        raw = self.raw_body()
        if self.command == 'GET' and (raw or self.headers.get('X-App-Step') or self.headers.get('X-App-Form-Id')):
            raise Refused()
        step = None
        if self.command != 'GET':
            value = self.headers.get('X-App-Step', '')
            if not active['write'] or self.headers.get('X-App-Form-Id') != active['form'] or not re.fullmatch(r'[1-9][0-9]{0,3}', value) or int(value) > 1000:
                raise Refused()
            step = int(value)
        if raw and self.headers.get_content_type() != 'application/json':
            raise Refused()
        if raw:
            from validation import parse_json
            try:
                body = parse_json(raw.decode())
            except STATE.school.contract_error:
                raise Refused() from None
        else:
            body = None
        person = active['person']
        fault = STATE.faults.get(person, {})
        if fault.get('path') == split.path:
            mode = fault['mode']
            if mode == 'refused':
                raise Refused()
            if mode == 'failed' or (mode == 'write-failed' and self.command != 'GET'):
                self.reply(503, {'error': 'unavailable'}); return
            if mode == 'disconnect':
                self.close_connection = True; return
            if mode == 'malformed':
                self.reply(200, {'unexpected': []}); return
            if mode == 'object-list':
                self.reply(200, {'items': {}}); return
            if mode == 'school-time' and split.path in ('/v1/me', '/v2/me'):
                result = STATE.school.me(person)
                result['now'] = fault['now']
                self.reply(200, result); return
            if TESTING and mode == 'me-names' and split.path in ('/v1/me', '/v2/me'):
                # Names are display data; keep IDs, relationships and saved records unchanged.
                def mark_names(value):
                    if isinstance(value, dict):
                        return {key: '<em>' + item + '</em> & "quote"' if key == 'name'
                                else mark_names(item) for key, item in value.items()}
                    if isinstance(value, list):
                        return [mark_names(item) for item in value]
                    return value
                self.reply(200, mark_names(STATE.school.me(person))); return
            if mode == 'examples':
                operation, _ = STATE.school.operation(self.command, split.path)
                fixture = json.loads((CONTRACTS / 'class-app-v1/examples' / ('valid-' + operation.replace('assignments.schedule', 'assignments.create').replace('.', '-') + '-response.json')).read_text())
                result = fixture['body']
                if split.path.startswith('/v2/'):
                    resource = operation.split('.')[0]
                    if resource in ('assignments', 'messages'):
                        for row in result.get('items', [result]):
                            if resource == 'assignments':
                                row['due_at'] = row.pop('deadline')
                            else:
                                row['teacher_only'] = False
                self.reply(fixture['status'], result); return
        status, result = STATE.school.call(person, self.command, split.path, query, body, active['action'] if active['write'] else None, step)
        if TESTING:
            with STATE.lock:
                STATE.trace.append({'person': person, 'method': self.command, 'path': split.path, 'step': step, 'form': self.headers.get('X-App-Form-Id'), 'forwarded_pass': token == active['pass']})
        if fault.get('path') == split.path and self.command != 'GET':
            if fault.get('mode') == 'write-disconnect':
                self.close_connection = True; return
            if fault.get('mode') == 'write-malformed':
                self.reply(status, {}); return
        self.reply(status, b'' if status == 204 else result)


class RouterHandler(Handler):
    def session(self):
        cookie = SimpleCookie()
        cookie.load(self.headers.get('Cookie', ''))
        sid = cookie['classapp-dev'].value if 'classapp-dev' in cookie else ''
        return sid, STATE.sessions.get(sid)

    def handle_request(self):
        split = urlsplit(self.path)
        if split.path == '/__dev' and self.command == 'GET':
            links = ''.join('<li><a href="/__dev/as/' + escape(p['id']) + '">' + escape(p['name']) + ' · ' + escape(p['role']) + '</a></li>' for p in STATE.school.seed['people'])
            page = '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Development people</title><link rel="stylesheet" href="/__dev.css"><main><h1>Choose a person</h1><p>Development stub only. This is not the real router or data service.</p><ul>' + links + '</ul></main></html>'
            self.reply(200, page.encode(), 'text/html; charset=utf-8'); return
        if split.path == '/__dev.css' and self.command == 'GET':
            self.reply(200, b'body{font:18px/1.6 system-ui;background:#faf9f5;color:#203d35;padding:24px}main{max-width:650px;margin:auto}a{color:#235b45;display:inline-block;padding:8px}a:focus-visible{outline:3px solid #986300}', 'text/css'); return
        if split.path.startswith('/__dev/as/') and self.command == 'GET':
            person = split.path.removeprefix('/__dev/as/')
            if person not in STATE.school.people:
                raise Refused()
            sid = secrets.token_hex(16)
            STATE.sessions[sid] = person
            self.reply(303, b'', extra={'Location': '/', 'Set-Cookie': 'classapp-dev=' + sid + '; Path=/; HttpOnly; SameSite=Strict'}); return
        sid, person = self.session()
        if split.path.startswith('/__test/'):
            if not TESTING:
                raise Refused()
            self.test_endpoint(split, person); return
        if not person and split.path != '/health':
            self.reply(303, b'', extra={'Location': '/__dev'}); return
        if self.command not in ('GET', 'POST') or not re.fullmatch(r'/[A-Za-z0-9_-]*(?:\.css)?', split.path):
            raise Refused()
        raw = self.raw_body()
        form = None
        if self.command == 'POST':
            if self.headers.get_content_type() != 'application/x-www-form-urlencoded' or self.headers.get('Origin') != 'http://' + self.headers.get('Host', '') or self.headers.get('Sec-Fetch-Site', 'same-origin') != 'same-origin':
                raise Refused()
            form = form_id(raw.decode())
            registered = STATE.forms.get(form)
            if not registered or registered[:2] != (sid, person) or registered[2] <= time.monotonic():
                raise Refused()
            encoded = base64.urlsafe_b64encode(raw).decode().rstrip('=')
            action = hashlib.sha256(json.dumps([form, 'POST', self.path, encoded], separators=(',', ':'), ensure_ascii=True).encode()).hexdigest()
        else:
            if raw:
                raise Refused()
            form = secrets.token_hex(16)
            STATE.forms[form] = sid, person, time.monotonic() + 86400
            action = secrets.token_hex(32)
        # Opaque registered development token, deliberately not a signed production pass.
        token = 'v1.' + secrets.token_urlsafe(24) + '.' + secrets.token_urlsafe(32)
        headers = {'X-App-Pass': token, 'X-App-Form-Id': form, 'Connection': 'close'}
        if self.command == 'POST':
            headers['Content-Type'] = 'application/x-www-form-urlencoded'
        with STATE.lock:
            STATE.active[token] = {'person': person, 'form': form, 'action': action, 'write': self.command == 'POST', 'expires': time.monotonic() + 60, 'pass': token}
        try:
            request = Request(APP_URL + self.path, data=raw if self.command == 'POST' else None, headers=headers, method=self.command)
            try:
                response = build_opener(NoRedirect).open(request, timeout=15)
            except HTTPError as error:
                response = error
            with response:
                body = response.read(5 * 1024 * 1024 + 1)
                if len(body) > 5 * 1024 * 1024:
                    raise URLError('oversized page')
                extra = {}
                if response.headers.get('Location'):
                    target = response.headers['Location']
                    if not re.fullmatch(r'/[A-Za-z0-9_-]*(?:\?[a-z]+=[1-9][0-9]*)?', target):
                        raise URLError('unsafe redirect')
                    extra['Location'] = target
                self.reply(response.code, body, response.headers.get('Content-Type', 'text/html'), extra)
        except (URLError, TimeoutError, ConnectionError):
            self.reply(502, b'Page unavailable. We could not confirm whether your changes were saved.', 'text/plain; charset=utf-8')
        finally:
            with STATE.lock:
                STATE.active.pop(token, None)

    def test_endpoint(self, split, person):
        if split.path == '/__test/state' and self.command == 'GET':
            self.reply(200, {'seed': STATE.school.seed, 'trace': STATE.trace}); return
        if split.path == '/__test/reset' and self.command == 'POST':
            school = School(CONTRACTS)
            raw = self.raw_body()
            if raw:
                # This fixture hook changes family links only; all other canonical v2 data stays fixed.
                seed = json.loads(raw)['seed']
                if seed.keys() != school.seed.keys() or any(
                        seed[key] != school.seed[key] for key in seed if key != 'parents'):
                    raise Refused()
                parents = seed['parents']
                pupils = {p['id'] for p in seed['people'] if p['role'] == 'pupil'}
                if not isinstance(parents, list) or len(parents) != len(school.seed['parents']):
                    raise Refused()
                for edited, original in zip(parents, school.seed['parents']):
                    if (not isinstance(edited, dict) or set(edited) != {'person', 'children'}
                            or edited['person'] != original['person'] or not isinstance(edited['children'], list)
                            or not edited['children'] or any(child not in pupils for child in edited['children'])
                            or len(set(edited['children'])) != len(edited['children'])):
                        raise Refused()
                school.seed['parents'] = parents
            STATE.school = school
            STATE.faults.clear()
            STATE.trace.clear()
            self.reply(200, {'reset': True}); return
        if split.path == '/__test/fault' and self.command == 'POST' and person:
            body = json.loads(self.raw_body())
            STATE.faults[person] = body
            self.reply(200, {'set': True}); return
        raise Refused()


if __name__ == '__main__':
    bind = os.environ.get('STUB_BIND', '127.0.0.1')
    data = ThreadingHTTPServer((bind, 9000), DataHandler)
    router = ThreadingHTTPServer((bind, 8080), RouterHandler)
    threading.Thread(target=data.serve_forever, daemon=True).start()
    print('DEVELOPMENT STUB: data on 9000; person picker on 8080/__dev', flush=True)
    router.serve_forever()
