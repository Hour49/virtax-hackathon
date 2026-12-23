"""In-memory development data. This is not the real data service or doorman."""
import copy
import json
from pathlib import Path
import threading
from validation import Contracts, ContractError


class Refused(Exception):
    pass


class School:
    def __init__(self, contracts):
        self.contracts = Path(contracts)
        self.validate, self.contract_error = Contracts(self.contracts).validate, ContractError
        self.seed = json.loads((self.contracts / 'seed.json').read_text())
        self.seed['version'] = 2
        for assignment in self.seed['assignments']:
            assignment['due_at'] = assignment.pop('deadline')
        for message in self.seed['messages']:
            message['teacher_only'] = False
        self.people = {p['id']: p for p in self.seed['people']}
        self.repeats = {}
        self.lock = threading.RLock()

    def public(self, person, role=False):
        return {key: self.people[person][key] for key in (('id', 'name', 'role') if role else ('id', 'name'))}

    def children(self, person):
        return next((p['children'] for p in self.seed['parents'] if p['person'] == person), [])

    def classes(self, person):
        role = self.people[person]['role']
        if role == 'teacher':
            return [c for c in self.seed['classes'] if person in c['teachers']]
        children = {person} if role == 'pupil' else set(self.children(person))
        return [c for c in self.seed['classes'] if set(c['pupils']) & children]

    def pupils(self, person):
        return {p for c in self.classes(person) for p in c['pupils']} if self.people[person]['role'] == 'teacher' else set(
            [person] if self.people[person]['role'] == 'pupil' else self.children(person))

    def contacts(self, person):
        role = self.people[person]['role']
        pupils = self.pupils(person)
        contacts = []
        for p in self.seed['people']:
            allowed = []
            if role == 'pupil' and any(p['id'] in c['teachers'] for c in self.classes(person)):
                allowed = [person]
            elif role == 'teacher':
                allowed = [p['id']] if p['id'] in pupils else [child for child in self.children(p['id']) if child in pupils]
            if allowed:
                contacts.append({'person': self.public(p['id'], True), 'pupils': allowed})
        return contacts

    def me(self, person):
        pupils = self.pupils(person)
        return {'person': self.public(person, True), 'now': self.seed['now'], 'classes': [
            {'id': c['id'], 'name': c['name'], 'teachers': [self.public(t) for t in c['teachers']],
             'pupils': [self.public(p) for p in c['pupils'] if p in pupils]} for c in self.classes(person)],
            'children': [self.public(p) for p in self.children(person)], 'contacts': self.contacts(person)}

    def operation(self, method, path):
        routes = {'GET': {'me': 'me.get', 'assignments': 'assignments.list', 'submissions': 'submissions.list', 'messages': 'messages.list'},
                  'POST': {r: r + '.create' for r in ('assignments', 'submissions', 'messages')}}
        parts = path.split('/')
        if len(parts) == 3 and parts[1] in ('v1', 'v2') and parts[2] in routes.get(method, {}):
            op = routes[method][parts[2]]
            return ('assignments.schedule' if parts[1] == 'v2' and op == 'assignments.create' else op), {}
        if len(parts) == 5 and parts[1] in ('v1', 'v2') and parts[2] == 'extras' and method in ('GET', 'PUT', 'DELETE'):
            return 'extras.' + {'GET': 'get', 'PUT': 'put', 'DELETE': 'delete'}[method], {'family': parts[3], 'key': parts[4]}
        raise Refused()

    def can_read_message(self, person, message):
        if message['teacher_only']:
            return ((person == message['from'] and self.people[person]['role'] == 'pupil')
                    or (person == message['to'] and self.people[person]['role'] == 'teacher'))
        return person in (message['from'], message['to']) or bool(set(self.children(person)).intersection((message['from'], message['to'])))

    @staticmethod
    def project(version, resource, result):
        result = copy.deepcopy(result)
        if version == 'v1' and resource in ('assignments', 'messages'):
            rows = result['items'] if 'items' in result else [result]
            for row in rows:
                if resource == 'assignments':
                    row['deadline'] = row.pop('due_at')
                else:
                    del row['teacher_only']
        return result

    def call(self, person, method, path, query, body, action=None, step=None):
        with self.lock:
            before = copy.deepcopy(self.seed) if method != 'GET' else None
            try:
                return self._call(person, method, path, query, body, action, step)
            except (Refused, self.contract_error, KeyError, TypeError, ValueError):
                if before is not None:
                    self.seed = before
                raise Refused() from None

    def _call(self, person, method, path, query, body, action, step):
        if person not in self.people:
            raise Refused()
        op, parameters = self.operation(method, path)
        version = path.split('/')[1]
        write = method != 'GET'
        headers = {'x-app-pass': 'v1.ZGV2.' + 'A' * 43}
        if write:
            if not action or type(step) is not int:
                raise Refused()
            headers.update({'x-app-step': str(step), 'x-app-form-id': '0' * 32})
        self.validate('class-app-' + version, {'kind': 'request', 'operation': op, 'parameters': parameters,
                                     'query': query, 'headers': headers, 'body': body})
        classes = {c['id'] for c in self.classes(person)}
        pupils = self.pupils(person)
        role = self.people[person]['role']
        resource = op.split('.')[0]
        body = copy.deepcopy(body)
        if write and version == 'v1':
            if resource == 'assignments':
                body['due_at'] = body.pop('deadline')
            elif resource == 'messages':
                body['teacher_only'] = False
        if resource == 'extras' and parameters['family'] != 'family-steps':
            raise Refused()
        if write:
            if resource == 'assignments' and not (role == 'teacher' and body['class'] in classes and body['due_at'] > self.seed['now']):
                raise Refused()
            if resource == 'submissions' and not (role == 'pupil' and any(a['id'] == body['assignment'] and a['class'] in classes for a in self.seed['assignments'])):
                raise Refused()
            if resource == 'messages' and not any(c['person']['id'] == body['to'] and body['about_pupil'] in c['pupils'] for c in self.contacts(person)):
                raise Refused()
            if resource == 'messages' and body['teacher_only'] and not (role == 'pupil' and self.people[body['to']]['role'] == 'teacher'):
                raise Refused()
            key = person, action, step
            fingerprint = json.dumps([version, op, parameters, body], ensure_ascii=False, sort_keys=True, separators=(',', ':'))
            if key in self.repeats:
                previous, response = self.repeats[key]
                if previous != fingerprint:
                    raise Refused()
                if resource == 'messages' and not self.can_read_message(person, response[1]):
                    raise Refused()
                return response[0], self.project(version, resource, response[1])
            status, result = self.mutate(person, resource, method, parameters, body)
        elif op == 'me.get':
            status, result = 200, self.me(person)
        elif resource == 'extras':
            extra = next((e for e in self.seed['extras'] if (e['family'], e['person'], e['key']) == (parameters['family'], person, parameters['key'])), None)
            status, result = 200, {'found': False} if extra is None else {'found': True, 'value': extra['value']}
        else:
            rows = self.seed[resource]
            if resource == 'assignments':
                rows = [r for r in rows if r['class'] in classes and ('class' not in query or r['class'] == query['class'])]
                rows = sorted(rows, key=lambda r: (r['due_at'], r['id']))
            elif resource == 'submissions':
                rows = [r for r in rows if r['pupil'] in pupils and all(r[k] == v for k, v in query.items())]
                rows = sorted(rows, key=lambda r: (r['assignment'], r['pupil'], r['id']))
            else:
                rows = [r for r in rows if self.can_read_message(person, r) and all(r[k] == v for k, v in query.items())]
                rows = sorted(rows, key=lambda r: (r['sent_at'], r['id']))
            status, result = 200, {'items': rows}
        projected = self.project(version, resource, result)
        self.validate('class-app-' + version, {'kind': 'response', 'operation': op, 'status': status, 'body': projected})
        if len(json.dumps(projected, ensure_ascii=False).encode()) > 5 * 1024 * 1024:
            raise Refused()
        if write:
            self.repeats[key] = fingerprint, copy.deepcopy((status, result))
        return status, projected

    def mutate(self, person, resource, method, parameters, body):
        if resource == 'extras':
            records = self.seed['extras']
            matches = [e for e in records if (e['family'], e['person'], e['key']) == (parameters['family'], person, parameters['key'])]
            if method == 'DELETE':
                for e in matches:
                    records.remove(e)
                return 204, None
            if not matches and sum(e['person'] == person and e['family'] == parameters['family'] for e in records) >= 1000:
                raise Refused()
            if matches:
                matches[0]['value'] = copy.deepcopy(body['value'])
            else:
                records.append(dict(parameters, person=person, value=copy.deepcopy(body['value'])))
            return 200, {'value': body['value']}
        rows = self.seed[resource]
        if resource == 'submissions' and any(r['assignment'] == body['assignment'] and r['pupil'] == person for r in rows):
            raise Refused()
        row = dict(body, id=max((r['id'] for r in rows), default=0) + 1)
        fields = {'assignments': {'created_by': person, 'created_at': self.seed['now']},
                  'submissions': {'pupil': person, 'submitted_at': self.seed['now']},
                  'messages': {'from': person, 'sent_at': self.seed['now']}}
        row.update(fields[resource])
        rows.append(row)
        return 201, row
