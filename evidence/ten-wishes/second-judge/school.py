"""The test school as its people see it: sign in, open pages, fill in forms. Nothing here knows a verdict."""
import copy
import http.client
import json
import re
from html.parser import HTMLParser
from urllib.parse import urlencode

VOID = {'meta', 'link', 'input', 'br', 'hr', 'img'}


class Node:
    def __init__(self, tag, attrs=(), parent=None):
        self.tag, self.attrs, self.parent, self.children = tag, dict(attrs), parent, []

    def all(self, tag=None, **attrs):
        for child in self.children:
            if isinstance(child, Node):
                if (tag is None or child.tag == tag) and all(child.attrs.get(k.rstrip('_')) == v for k, v in attrs.items()):
                    yield child
                yield from child.all(tag, **attrs)

    def one(self, tag=None, **attrs):
        return next(self.all(tag, **attrs), None)

    def raw(self):
        return ''.join(c if isinstance(c, str) else c.raw() for c in self.children)

    def lines(self):
        """The text as a person reads it: one line for each block."""
        out = ['']

        def walk(node):
            for c in node.children:
                if isinstance(c, str):
                    out[-1] += c
                    continue
                block = c.tag in ('p', 'li', 'h1', 'h2', 'h3', 'tr', 'section', 'form', 'div', 'ul', 'ol', 'a', 'button', 'label', 'br', 'summary', 'caption')
                if block: out.append('')
                if c.tag == 'input' and c.attrs.get('type') == 'checkbox': out[-1] += '[x] ' if 'checked' in c.attrs else '[ ] '
                if c.tag in ('td', 'th'): out[-1] += ' | '
                walk(c)
                if block: out.append('')
        walk(self)
        return [re.sub(r'[ \t]+', ' ', x).strip() for x in out if x.strip()]


class Tree(HTMLParser):
    def __init__(self, text):
        super().__init__(convert_charrefs=True)
        self.root = self.at = Node('root')
        self.feed(text)
        self.close()

    def handle_starttag(self, tag, attrs):
        node = Node(tag, attrs, self.at)
        self.at.children.append(node)
        if tag not in VOID: self.at = node

    def handle_endtag(self, tag):
        node = self.at
        while node and node.tag != tag: node = node.parent
        if node and node.parent: self.at = node.parent

    def handle_data(self, data):
        self.at.children.append(data)


class Page:
    def __init__(self, status, location, html):
        self.status, self.location, self.html = status, location, html
        self.root = Tree(html).root
        self.main = self.root.one('main') or self.root

    def lines(self): return self.main.lines()
    def text(self): return '\n'.join(self.lines())
    def menu(self): return [(a.raw().strip(), a.attrs['href']) for a in self.root.one('nav').all('a')]
    def links(self): return [(' '.join(a.raw().split()), a.attrs.get('href')) for a in self.main.all('a')]

    def forms(self):
        """Each form as the browser would send it without a change, and its buttons."""
        found = []
        for form in self.main.all('form'):
            fields = {}
            for node in form.all():
                name = node.attrs.get('name')
                if not name: continue
                if node.tag == 'input' and (node.attrs.get('type') != 'checkbox' or 'checked' in node.attrs):
                    fields[name] = node.attrs.get('value', '')
                elif node.tag == 'textarea':
                    fields[name] = re.sub(r'\A\n', '', node.raw())
                elif node.tag == 'select':
                    fields[name] = next((o.attrs.get('value', '') for o in node.all('option') if 'selected' in o.attrs), '')
            buttons = [(b.raw().strip(), b.attrs.get('name'), b.attrs.get('value', '')) for b in form.all('button')]
            found.append({'action': form.attrs['action'], 'fields': fields, 'buttons': buttons})
        return found


class Person:
    def __init__(self, school, who):
        self.school, self.who = school, who
        answer = school.send('GET', '/__dev/as/' + who)
        self.cookie = answer[2]['Set-Cookie'].split(';')[0]

    def request(self, method, path, body=None):
        headers = {'Cookie': self.cookie}
        if method == 'POST':
            headers |= {'Origin': 'http://' + self.school.address, 'Content-Type': 'application/x-www-form-urlencoded'}
        status, html, got = self.school.send(method, path, body, headers)
        return Page(status, got.get('Location'), html)

    def open(self, path): return self.request('GET', path)

    def press(self, form, changes=None, button=None):
        """Sends a form and goes where the answer points, as a browser does."""
        fields = {k: v for k, v in (form['fields'] | (changes or {})).items() if v is not None}
        for text, name, value in form['buttons']:
            if button == text and name: fields[name] = value
        if button and button not in [b[0] for b in form['buttons']]: raise LookupError(button)
        answer = self.request('POST', form['action'], urlencode({k: v.replace('\n', '\r\n') for k, v in fields.items()}).encode())
        answer.first = answer.status
        if answer.status == 303:
            to = self.open(answer.location)
            to.first, to.sent_to = 303, answer.location
            return to
        return answer


class School:
    def __init__(self, address, seed):
        self.address, self.seed = address, seed

    def send(self, method, path, body=None, headers=None):
        connection = http.client.HTTPConnection(self.address, timeout=30)
        connection.request(method, path, body, headers or {})
        answer = connection.getresponse()
        text = answer.read().decode()
        result = answer.status, text, dict(answer.getheaders())
        connection.close()
        return result

    def reset(self, change=None):
        """A fresh school, with the frozen test data or with a change to it."""
        seed = copy.deepcopy(self.seed)
        if change: change(seed)
        status, text, _ = self.send('POST', '/__test/reset', json.dumps({'seed': seed}).encode())
        if status != 200: raise RuntimeError('reset: ' + str(status) + ' ' + text)

    def data(self): return json.loads(self.send('GET', '/__test/state')[1])['seed']
    def sign_in(self, who): return Person(self, who)
