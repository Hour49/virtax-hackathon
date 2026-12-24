"""Validate only the app's public contracts; never discover unrelated schemas."""
import json
from datetime import datetime
from pathlib import Path
import re

from jsonschema import Draft202012Validator, FormatChecker, ValidationError, validators
from referencing import Registry, Resource


class ContractError(ValueError):
    pass


FORMATS = FormatChecker()
StrictValidator = validators.extend(Draft202012Validator, type_checker=Draft202012Validator.TYPE_CHECKER.redefine(
    'integer', lambda checker, value: type(value) is int))


@FORMATS.checks('date-time', raises=ValueError)
def utc_timestamp(value):
    if isinstance(value, str):
        if not re.fullmatch(r'[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z', value):
            return False
        datetime.strptime(value, '%Y-%m-%dT%H:%M:%SZ')
    return True


def parse_json(raw):
    def object_pairs(items):
        value = {}
        for key, item in items:
            if key in value:
                raise ContractError('Duplicate JSON member')
            value[key] = item
        return value

    def nonfinite(value):
        raise ContractError('Invalid JSON number')

    try:
        return json.loads(raw, object_pairs_hook=object_pairs, parse_constant=nonfinite)
    except (ValueError, RecursionError) as error:
        raise ContractError('Invalid JSON') from error


def extra_value(value, depth=0):
    if isinstance(value, (dict, list)):
        if depth >= 16:
            raise ContractError('Extra nesting limit')
        for item in (value.values() if isinstance(value, dict) else value):
            extra_value(item, depth + 1)
    elif type(value) in (int, float) and (type(value) is not int or abs(value) > 9007199254740991):
        raise ContractError('Extra numbers must be safe integers')


class Contracts:
    def __init__(self, directory):
        directory = Path(directory)
        self.schemas = {'class-app-v1': json.loads((directory / 'class-app-v1/schema.json').read_text())}
        self.schemas['class-app-v2'] = json.loads(Path(__file__).with_name('schema-v2.json').read_text())
        common = json.loads((directory / 'common.schema.json').read_text())
        self.registry = Registry().with_resources((s['$id'], Resource.from_contents(s)) for s in [common, *self.schemas.values()])

    def validate(self, version, envelope):
        schema = self.schemas[version]
        branch = envelope['operation'] + '.' + envelope['kind']
        validator = StrictValidator(schema, registry=self.registry, format_checker=FORMATS)
        try:
            validator.evolve(schema={'$ref': schema['$id'] + '#/$defs/' + branch}).validate(envelope)
        except ValidationError as error:
            raise ContractError('Invalid contract data') from error
        if envelope['kind'] == 'request' and int(envelope['headers'].get('x-app-step', '1')) > 1000:
            raise ContractError('Save step limit')
        body = envelope['body']
        if envelope['operation'].startswith('extras.') and isinstance(body, dict) and 'value' in body:
            extra_value(body['value'])
            if len(json.dumps(body['value'], ensure_ascii=False, separators=(',', ':')).encode()) > 4096:
                raise ContractError('Extra size limit')
