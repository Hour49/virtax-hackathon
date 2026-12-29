"""Runs any contract in the format of docs/specs/10-contract-format.md, in memory. This is not the real data service.

It checks a contract when it loads it, and knows no app: not one table or role is named here.
"""
import copy
from datetime import datetime, timedelta
import json
import re
import threading

NAME = re.compile(r'[a-z][a-z_]{0,39}')
WORD = re.compile(r'[a-z0-9][a-z0-9-]{0,63}')
FAMILY = re.compile(r'[a-z0-9][a-z0-9-]{0,63}')
KEY = re.compile(r'[A-Za-z0-9][A-Za-z0-9_.-]{0,127}')
WHOLE = 9007199254740991
FIELD_KEYS = {'text': {'min', 'max'}, 'whole': {'min', 'max'}, 'yes_no': set(), 'day': set(), 'time': set(),
              'one_of': {'values'}, 'ref': {'to'}}


class Refused(Exception):
    """Always the same 403. The reason is only for tests."""


class Changed(Exception):
    """409: the row has another value by now than the one the person saw."""


class BadContract(ValueError):
    pass


def need(true, reason):
    if not true:
        raise Refused(reason)


def is_time(value, shape='%Y-%m-%dT%H:%M:%SZ'):
    try:
        return isinstance(value, str) and datetime.strptime(value, shape).strftime(shape) == value and len(value) in (10, 20)
    except ValueError:
        return False


def size(row, fields):
    return sum(len(row[name].encode()) for name, field in fields.items() if field['type'] == 'text' and row[name] is not None)


class Store:
    """One contract, its data and the rule for each operation."""

    def __init__(self, contract, data):
        self.contract, self.now = contract, data['now']
        self.tables, self.scope = contract['tables'], contract['scope']
        self.check_contract()
        self.rows, self.extras, self.repeats = {}, {}, {}
        self.lock = threading.RLock()
        self.load(data)

    # The contract itself

    def check_contract(self):
        def right(true, reason):
            if not true:
                raise BadContract(reason)

        def only(item, must, may=()):
            right(isinstance(item, dict) and set(must) <= set(item) <= set(must) | set(may), 'fields of ' + json.dumps(item)[:120])

        only(self.contract, ['version', 'app', 'contract', 'scope', 'me', 'tables', 'reads', 'writes'])
        only(self.scope, ['table', 'person', 'group', 'role'])
        for name, table in self.tables.items():
            right(NAME.fullmatch(name), name)
            only(table, ['id', 'fields'], ['unique'])
            right(table['id'] in ('word', 'number') and 'id' not in table['fields'], name)
            for key, field in table['fields'].items():
                right(NAME.fullmatch(key) and field.get('type') in FIELD_KEYS, name + '.' + key)
                only(field, {'type'} | FIELD_KEYS[field['type']], ['optional', 'was'])
                right('was' not in field or NAME.fullmatch(field['was']) and field['was'] not in table['fields'], name + '.' + key)
                right(field['type'] != 'ref' or field['to'] in self.tables, name + '.' + key)
            for fields in table.get('unique', []):
                right(set(fields) <= set(table['fields']), name + ': unique')
        right(self.tables['people']['id'] == 'word' and 'name' in self.tables['people']['fields'], 'people')
        for name, read in self.contract['reads'].items():
            only(read, ['from', 'show', 'who', 'filters', 'order', 'too_long'], ['with', 'newest_rows'])
            fields = set(self.tables[read['from']]['fields'])
            right(read['who'] and set(read['show']) <= fields and set(read['filters']) <= fields | {'id'}, name)
            right(read['order'][-1] == 'id' and set(read['order'][:-1]) <= fields and read['too_long'] in ('newest', 'refuse'), name)
        for name, write in self.contract['writes'].items():
            kind = 'insert' if 'insert' in write else 'update'
            only(write, [kind, 'input', 'who', 'set'], ['must', 'also'] + (['saw'] if kind == 'update' else []))
            table = self.tables[write[kind]]
            named = list(write['input']) + list(write['set'])
            right(write['who'] and len(named) == len(set(named)) and set(named) <= set(table['fields']), name)
            if kind == 'insert':
                right(table['id'] == 'number' and set(named) == set(table['fields']), name + ': every field once')
                for rule in write['who'] if isinstance(write['who'], list) else [write['who']]:
                    for field in rule.get('person', []):
                        right(write['set'].get(field) == 'person' and not self.has_group(table), name + ': rows of their own')
                right('person' in write['set'].values() and 'now' in write['set'].values(), name + ': who and when')
            if 'also' in write:
                only(write['also'], ['insert', 'set'])
                right(set(write['also']['set']) == set(self.tables[write['also']['insert']]['fields']), name + ': also')

    def has_group(self, table):
        groups = self.tables[self.scope['table']]['fields'][self.scope['group']]['to']
        return any(field['type'] == 'ref' and field['to'] == groups for field in table['fields'].values())

    def load(self, data):
        for name, table in self.tables.items():
            self.rows[name] = {}
            # The data of the release before this one: a field with another name keeps its value.
            older = {field['was']: key for key, field in table['fields'].items() if 'was' in field}
            for row in data['tables'].get(name, []):
                row = {older.get(key, key): value for key, value in row.items()}
                if set(row) != {'id'} | set(table['fields']) or row['id'] in self.rows[name]:
                    raise BadContract(f'{name}: {row}')
                self.rows[name][row['id']] = row
        for name, table in self.tables.items():
            for row in self.rows[name].values():
                if not self.is_id(name, row['id']):
                    raise BadContract(f'{name}: {row["id"]}')
                try:
                    for key, field in table['fields'].items():
                        self.check_value(field, row[key])
                    self.check_unique(name, row)
                except Refused as error:
                    raise BadContract(f'{name} {row["id"]}: {error}') from None

    # Values

    def is_id(self, table, value):
        if self.tables[table]['id'] == 'number':
            return type(value) is int and 0 < value <= WHOLE
        return isinstance(value, str) and bool(WORD.fullmatch(value))

    def check_value(self, field, value, has_to_exist=True):
        if value is None:
            need(field.get('optional'), 'null')
            return
        kind = field['type']
        need({'text': lambda: isinstance(value, str) and field['min'] <= len(value.encode()) <= field['max'] and '\0' not in value,
              'whole': lambda: type(value) is int and field['min'] <= value <= field['max'],
              'yes_no': lambda: type(value) is bool,
              'day': lambda: is_time(value, '%Y-%m-%d'),
              'time': lambda: is_time(value),
              'one_of': lambda: value in field['values'],
              'ref': lambda: self.is_id(field['to'], value) and (not has_to_exist or value in self.rows[field['to']])}[kind](), 'value of type ' + kind)

    def asked_for(self, field, text):
        """A filter as it stands in an address. A ref to nothing is fine: it finds nothing."""
        kind = field['type']
        need(kind not in ('text', 'time'), 'nobody can ask for a text or a time')
        value = text
        if kind == 'whole' or kind == 'ref' and self.tables[field['to']]['id'] == 'number':
            need(re.fullmatch(r'0|-?[1-9][0-9]{0,15}', text), 'number')
            value = int(text)
        elif kind == 'yes_no':
            need(text in ('true', 'false'), 'yes or no')
            value = text == 'true'
        self.check_value(field, value, has_to_exist=False)
        return value

    def check_unique(self, name, row):
        for fields in self.tables[name].get('unique', []):
            for other in self.rows[name].values():
                need(other['id'] == row['id'] or any(other[key] != row[key] for key in fields), 'unique')

    def value(self, source, person, body, row, table):
        """person, now, a fixed value, input.field, row.field, or one step along a ref."""
        if isinstance(source, dict):
            return source['is']
        if source in ('person', 'now'):
            return person if source == 'person' else self.now
        start, field, *step = source.split('.')
        value = (body if start == 'input' else row)[field]
        if step and value is not None:
            target = self.tables[table]['fields'][field]['to']
            need(self.is_id(target, value) and value in self.rows[target], 'no such row')
            value = self.rows[target][value][step[0]]
        return value

    # Rights

    def roles(self, person, group):
        scope = self.scope
        return {row[scope['role']] for row in self.rows[scope['table']].values()
                if row[scope['person']] == person and row[scope['group']] == group}

    def allowed(self, who, person, body, row, table):
        for rule in who if isinstance(who, list) else [who]:
            if 'group' in rule:
                if self.roles(person, self.value(rule['group'], person, body, row, table)) & set(rule['roles']):
                    return True
            # In an insert there is no row yet. check_contract() has seen that these fields are set to this person.
            elif row is None or any(row[field] == person for field in rule['person']):
                return True
        return False

    # Operations

    def me(self, person):
        shown, scope = self.contract['me'], self.scope
        groups = self.tables[scope['table']]['fields'][scope['group']]['to']
        mine = [row for row in self.rows[scope['table']].values() if row[scope['person']] == person]
        return {'person': {'id': person} | {key: self.rows['people'][person][key] for key in shown['person']}, 'now': self.now,
                'groups': [{'id': row[scope['group']]} | {key: self.rows[groups][row[scope['group']]][key] for key in shown['group']}
                           | {'role': row[scope['role']]} for row in sorted(mine, key=lambda row: row[scope['group']])]}

    def read(self, person, name, query):
        read = self.contract['reads'].get(name)
        need(read and set(query) <= set(read['filters']), 'unknown read or filter')
        table = read['from']
        fields = self.tables[table]['fields']
        wanted = {}
        for key, text in query.items():
            wanted[key] = self.asked_for({'type': 'ref', 'to': table} if key == 'id' else fields[key], text)
        rows = [row for row in self.rows[table].values() if all(row[key] == value for key, value in wanted.items())
                and self.allowed(read['who'], person, {}, row, table)]
        most, space, kept = min(read.get('newest_rows', 1000), 1000), 409600, []
        for row in sorted(rows, key=lambda row: row['id'], reverse=True):
            space -= size(row, fields)
            if len(kept) == most or space < 0:
                need(read['too_long'] == 'newest', 'too long')
                break
            kept.append(row)
        kept.sort(key=lambda row: tuple((row[key] is None, '' if row[key] is None else row[key]) for key in read['order']))
        items = []
        for row in kept:
            item = {'id': row['id']} | {key: row[key] for key in read['show']}
            for key, shown in read.get('with', {}).items():
                if row[key] is not None:
                    other = self.rows[fields[key]['to']][row[key]]
                    item[key] = {'id': row[key]} | {field: other[field] for field in shown}
            items.append(item)
        return {'items': items}

    def write(self, person, name, body, key):
        write = self.contract['writes'].get(name)
        need(write and isinstance(body, dict), 'unknown write')
        update = 'update' in write
        table = write['update'] if update else write['insert']
        fields = self.tables[table]['fields']
        need(set(body) == set(write['input']) | ({'id'} if update else set()) | ({'from'} if 'saw' in write else set()), 'fields')
        before = None
        if update:
            need(self.is_id(table, body['id']) and body['id'] in self.rows[table], 'no such row')
            before = self.rows[table][body['id']]
        need(self.allowed(write['who'], person, body, before, table), 'no right')
        print_of_it = json.dumps([name, body], sort_keys=True)
        if key in self.repeats:
            need(self.repeats[key][0] == print_of_it, 'another save with this number')
            return copy.deepcopy(self.repeats[key][1])
        for field in write['input']:
            self.check_value(fields[field], body[field])
        if 'saw' in write:
            self.check_value(fields[write['saw']], body['from'], has_to_exist=False)
            if before[write['saw']] != body['from']:
                raise Changed()
        for rule in write.get('must', []):
            get = lambda source: self.value(source, person, body, before, table)
            if 'member' in rule:
                one = get(rule['member'])
                need(one is None or self.roles(one, get(rule['of'])) & set(rule['roles']), 'must: member')
            elif 'not_me' in rule:
                need(get(rule['not_me']) != person, 'must: not me')
            else:
                late, early = map(get, rule['later'])
                need(late is None or early is None or late > early, 'must: later')
        row = dict(before) if update else {'id': max(self.rows[table], default=0) + 1}
        row |= {field: body[field] for field in write['input']}
        row |= {field: self.value(source, person, body, before, table) for field, source in write['set'].items()}
        for field, rule in fields.items():
            self.check_value(rule, row[field])
        self.check_unique(table, row)
        if not update:
            self.check_day(table, write, person, row)
        new = [(table, row)]
        if 'also' in write:
            other = write['also']['insert']
            extra = {'id': max(self.rows[other], default=0) + 1}
            extra |= {field: self.value(source, person, body, row, table) for field, source in write['also']['set'].items()}
            for field, rule in self.tables[other]['fields'].items():
                # The new row is not stored yet, so a ref to it can't be looked up.
                if not (rule['type'] == 'ref' and rule['to'] == table and extra[field] == row['id']):
                    self.check_value(rule, extra[field])
            new.append((other, extra))
        for place, one in new:
            self.rows[place][one['id']] = one
        answer = (200 if update else 201, {'id': row['id']} | {field: row[field] for field in fields})
        self.repeats[key] = print_of_it, answer
        return copy.deepcopy(answer)

    def check_day(self, table, write, person, row):
        mine = next(field for field, source in write['set'].items() if source == 'person')
        when = next(field for field, source in write['set'].items() if source == 'now')
        since = (datetime.strptime(self.now, '%Y-%m-%dT%H:%M:%SZ') - timedelta(days=1)).strftime('%Y-%m-%dT%H:%M:%SZ')
        rows = [one for one in self.rows[table].values() if one[mine] == person and one[when] > since] + [row]
        need(len(rows) <= 50 and sum(size(one, self.tables[table]['fields']) for one in rows) <= 73728, 'too much in one day')

    def extra(self, person, method, family, key, body, save_key):
        need(FAMILY.fullmatch(family) and KEY.fullmatch(key), 'name')
        place = family, person, key
        if method == 'GET':
            return 200, {'found': True, 'value': self.extras[place]} if place in self.extras else {'found': False}
        print_of_it = json.dumps([method, family, key, body], sort_keys=True)
        if save_key in self.repeats:
            need(self.repeats[save_key][0] == print_of_it, 'another save with this number')
            return self.repeats[save_key][1]
        if method == 'PUT':
            need(isinstance(body, dict) and set(body) == {'value'} and not has_fraction(body['value'])
                 and len(json.dumps(body['value'], ensure_ascii=False, separators=(',', ':')).encode()) <= 4096, 'value')
            need(place in self.extras or sum(one[:2] == place[:2] for one in self.extras) < 1000, 'too many')
            self.extras[place] = body['value']
            answer = 200, {'value': body['value']}
        else:
            need(body is None, 'body')
            self.extras.pop(place, None)
            answer = 204, None
        self.repeats[save_key] = print_of_it, answer
        return answer

    def call(self, person, method, path, query, body, save_key=None):
        """The one door: (status, answer), or Refused, or Changed. save_key names the save of this person."""
        with self.lock:
            need(person in self.rows['people'], 'nobody')
            need((save_key is None) == (method == 'GET'), 'a save needs its number, and a read has none')
            save_key = (person, save_key)
            parts = path.split('/')
            need(len(parts) in (3, 5) and parts[:2] == ['', 'v%d' % self.contract['contract']], 'address')
            if len(parts) == 5:
                need(parts[2] == 'extras' and method in ('GET', 'PUT', 'DELETE') and not query, 'address')
                return self.extra(person, method, parts[3], parts[4], body, save_key)
            if method == 'GET':
                need(body is None, 'body')
                if parts[2] == 'me.get':
                    need(not query, 'filter')
                    return 200, self.me(person)
                return 200, self.read(person, parts[2], query)
            need(method == 'POST' and not query, 'method')
            return self.write(person, parts[2], body, save_key)


def has_fraction(value):
    if isinstance(value, float):
        return True
    if isinstance(value, dict):
        return any(map(has_fraction, value.values()))
    return isinstance(value, list) and any(map(has_fraction, value))
