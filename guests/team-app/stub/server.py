"""Local development router and data stub. No real sign-in, signatures or VM identity."""
from html import escape
import hashlib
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
from urllib.request import HTTPRedirectHandler, Request, build_opener

from contract import Changed, Refused, Store

PACKAGE = Path(os.environ.get('PACKAGE_DIR', '/package'))
# Release 2 has a contract of its own, and the data of release 1.
DATA_FILE = Path(os.environ.get('DATA_FILE', PACKAGE / 'data.json'))
APP_URL = os.environ.get('APP_URL', 'http://app')
TESTING = os.environ.get('TEAMAPP_TEST') == '1'
POLICY = "default-src 'none'; style-src 'self'; img-src 'self'; form-action 'self'; base-uri 'none'; object-src 'none'; worker-src 'none'"


def new_store():
    return Store(json.loads((PACKAGE / 'contract.json').read_text()), json.loads(DATA_FILE.read_text()))


class State:
    def __init__(self):
        self.store = new_store()
        self.sessions, self.forms, self.active, self.faults, self.trace = {}, {}, {}, {}, []
        self.lock = threading.RLock()


STATE = State()


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def strict_json(raw):
    def once(items):
        if len({key for key, _ in items}) != len(items):
            raise Refused('a field twice')
        return dict(items)

    def never(value):
        raise Refused('number')
    return json.loads(raw, object_pairs_hook=once, parse_constant=never)


def pairs(query):
    items = parse_qsl(query, keep_blank_values=True, strict_parsing=True) if query else []
    if len({key for key, _ in items}) != len(items):
        raise Refused('a filter twice')
    return dict(items)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass  # Never log what people write, passes or cookies.

    def reply(self, status, body=b'', kind='application/json; charset=utf-8', extra=()):
        if not isinstance(body, bytes):
            body = json.dumps(body, ensure_ascii=False, separators=(',', ':')).encode()
        self.send_response(status)
        for key, value in [('Content-Type', kind), ('Content-Length', str(len(body))), ('Cache-Control', 'no-store'), ('Connection', 'close'),
                           ('X-Content-Type-Options', 'nosniff'), ('Referrer-Policy', 'same-origin'), ('Content-Security-Policy', POLICY), *extra]:
            self.send_header(key, value)
        self.end_headers()
        self.wfile.write(body)

    def raw_body(self):
        length = self.headers.get('Content-Length', '0')
        if self.headers.get('Transfer-Encoding') or not re.fullmatch(r'0|[1-9][0-9]{0,7}', length) or int(length) > 1024 * 1024:
            raise Refused('body')
        return self.rfile.read(int(length))

    def dispatch(self):
        try:
            self.handle_request()
        except Changed:
            self.reply(409, {'error': 'changed'})
        except (Refused, ValueError, KeyError, TypeError):
            self.reply(403, {'error': 'refused'})

    do_GET = do_POST = do_PUT = do_DELETE = do_PATCH = do_HEAD = do_OPTIONS = dispatch


class DataHandler(Handler):
    def handle_request(self):
        for key in ('X-App-Pass', 'X-App-Form-Id', 'X-App-Step'):
            if len(self.headers.get_all(key, [])) > 1:
                raise Refused('a header twice')
        active = STATE.active.get(self.headers.get('X-App-Pass', ''))
        if not active or active['expires'] <= time.monotonic():
            raise Refused('pass')
        split = urlsplit(self.path)
        raw, save, step = self.raw_body(), self.command != 'GET', self.headers.get('X-App-Step')
        if save:
            if not active['write'] or self.headers.get('X-App-Form-Id') != active['form'] or not re.fullmatch(r'[1-9][0-9]{0,2}|1000', step or ''):
                raise Refused('form')
        elif raw or step or self.headers.get('X-App-Form-Id'):
            raise Refused('a read saves nothing')
        if raw and self.headers.get_content_type() != 'application/json':
            raise Refused('type')
        fault = STATE.faults.get(active['person'], {})
        if fault.get('path') == split.path:
            if fault['mode'] == 'refused':
                raise Refused('planted')
            if fault['mode'] == 'changed':
                raise Changed()
            if fault['mode'] == 'failed':
                self.reply(503, {'error': 'unavailable'})
                return
            if fault['mode'] == 'malformed':
                self.reply(200, {'items': {}})
                return
        status, answer = STATE.store.call(active['person'], self.command, split.path, pairs(split.query), strict_json(raw.decode()) if raw else None,
                                          (active['action'], int(step)) if save else None)
        if TESTING:
            STATE.trace.append({'person': active['person'], 'method': self.command, 'path': split.path, 'step': step})
        self.reply(status, b'' if status == 204 else answer)


class RouterHandler(Handler):
    def handle_request(self):
        split = urlsplit(self.path)
        if split.path == '/__dev' and self.command == 'GET':
            self.reply(200, self.picker().encode(), 'text/html; charset=utf-8')
            return
        if split.path.startswith('/__dev/as/') and self.command == 'GET':
            person, sid = split.path.removeprefix('/__dev/as/'), secrets.token_hex(16)
            if person not in STATE.store.rows['people']:
                raise Refused('nobody')
            STATE.sessions[sid] = person
            self.reply(303, extra=[('Location', '/'), ('Set-Cookie', 'teamapp-dev=' + sid + '; Path=/; HttpOnly; SameSite=Strict')])
            return
        cookie = SimpleCookie()
        cookie.load(self.headers.get('Cookie', ''))
        sid = cookie['teamapp-dev'].value if 'teamapp-dev' in cookie else ''
        person = STATE.sessions.get(sid)
        if split.path.startswith('/__test/') and TESTING:
            self.test_endpoint(split.path, person)
            return
        if not person and split.path != '/health':
            self.reply(303, extra=[('Location', '/__dev')])
            return
        if self.command not in ('GET', 'POST') or not re.fullmatch(r'/[A-Za-z0-9_-]*(?:\.css)?', split.path):
            raise Refused('address')
        raw = self.raw_body()
        if self.command == 'POST':
            if (self.headers.get_content_type() != 'application/x-www-form-urlencoded'
                    or self.headers.get('Origin') != 'http://' + self.headers.get('Host', '')):
                raise Refused('origin')
            ids = [value for name, value in parse_qsl(raw.decode(), keep_blank_values=True, strict_parsing=True, max_num_fields=1000) if name == '_form_id']
            if len(ids) != 1 or STATE.forms.get(ids[0]) != (sid, person):
                raise Refused('form')
            form, action = ids[0], hashlib.sha256(json.dumps([ids[0], self.path, raw.decode()]).encode()).hexdigest()
        else:
            form, action = secrets.token_hex(16), None
            STATE.forms[form] = sid, person
        # A registered token of the stand-in, on purpose not a signed production pass.
        token = 'v1.' + secrets.token_urlsafe(24) + '.' + secrets.token_urlsafe(32)
        headers = {'X-App-Pass': token, 'X-App-Form-Id': form, 'Connection': 'close'}
        if self.command == 'POST':
            headers['Content-Type'] = 'application/x-www-form-urlencoded'
        STATE.active[token] = {'person': person, 'form': form, 'action': action, 'write': self.command == 'POST', 'expires': time.monotonic() + 60}
        try:
            request = Request(APP_URL + self.path, data=raw if self.command == 'POST' else None, headers=headers, method=self.command)
            try:
                response = build_opener(NoRedirect).open(request, timeout=15)
            except HTTPError as error:
                response = error
            with response:
                body, target = response.read(5 * 1024 * 1024 + 1), response.headers.get('Location')
                if len(body) > 5 * 1024 * 1024 or target and not re.fullmatch(r'/(?!/)[A-Za-z0-9_-]*(?:\?[a-z]+=[A-Za-z0-9-]+)?', target):
                    raise URLError('page')
                self.reply(response.code, body, response.headers.get('Content-Type', 'text/html'), [('Location', target)] if target else [])
        except (URLError, TimeoutError, ConnectionError):
            self.reply(502, b'Page unavailable. We could not confirm whether your changes were saved.', 'text/plain; charset=utf-8')
        finally:
            STATE.active.pop(token, None)

    def picker(self):
        rows, page = STATE.store.rows, ''
        for team in rows['teams'].values():
            page += '<h2>' + escape(team['name']) + '</h2><ul>'
            for one in rows['members'].values():
                if one['team'] == team['id']:
                    page += '<li><a href="/__dev/as/' + escape(one['person']) + '">' + escape(rows['people'][one['person']]['name']) + '</a> ' + escape(one['role']) + '</li>'
            page += '</ul>'
        return ('<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Invented people</title>'
                '<h1>Choose a person</h1><p>All of them are invented. This is a development stub, not the real router or data service.</p>' + page + '</html>')

    def test_endpoint(self, path, person):
        if path == '/__test/state' and self.command == 'GET':
            self.reply(200, {'tables': {name: list(rows.values()) for name, rows in STATE.store.rows.items()}, 'trace': STATE.trace})
        elif path == '/__test/record' and self.command == 'GET' and person:
            asked = pairs(urlsplit(self.path).query)
            place = asked['family'], person, asked['key']
            self.reply(200, {'value': STATE.store.extras[place]} if place in STATE.store.extras else {})
        elif path == '/__test/reset' and self.command == 'POST':
            self.raw_body()
            STATE.store = new_store()
            STATE.faults.clear()
            STATE.trace.clear()
            self.reply(200, {'reset': True})
        elif path == '/__test/fault' and self.command == 'POST' and person:
            STATE.faults[person] = strict_json(self.raw_body().decode())
            self.reply(200, {'set': True})
        else:
            raise Refused('test')


if __name__ == '__main__':
    bind = os.environ.get('STUB_BIND', '127.0.0.1')
    data = ThreadingHTTPServer((bind, int(os.environ.get('DATA_PORT', '9000'))), DataHandler)
    router = ThreadingHTTPServer((bind, int(os.environ.get('ROUTER_PORT', '8080'))), RouterHandler)
    threading.Thread(target=data.serve_forever, daemon=True).start()
    print('DEVELOPMENT STUB: choose a person on /__dev', flush=True)
    router.serve_forever()
