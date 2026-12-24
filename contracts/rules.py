"""Offline contract checks. Runtime services must also enforce the written rules."""

import copy
import json
import re
from collections import Counter
from datetime import datetime
from functools import lru_cache
from pathlib import Path
from urllib.parse import unquote, urlsplit

from jsonschema import Draft202012Validator, FormatChecker
from referencing import Registry, Resource

ROOT = Path(__file__).resolve().parent
FORMATS = {name: f"{name}/schema.json" for name in (
    "class-app-v1", "check", "failure", "pass", "save", "journey", "release", "seed")}


class ContractError(ValueError):
    def __init__(self, code, message):
        self.code = code
        super().__init__(f"{code}: {message}")


def require(condition, code, message):
    if not condition:
        raise ContractError(code, message)


def encoded(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False,
                      separators=(",", ":"), sort_keys=True).encode("utf-8")


def parse_json(text):
    def pairs(items):
        result = {}
        for key, value in items:
            require(key not in result, "json.duplicate", f"duplicate key {key}")
            result[key] = value
        return result

    def invalid_number(value):
        raise ContractError("json.number", f"not a JSON number: {value}")

    try:
        require(len(text.encode("utf-8")) <= 1048576, "json.size", "over 1 MiB")
        result = json.loads(text, object_pairs_hook=pairs, parse_constant=invalid_number)
        encoded(result)
        return result
    except (UnicodeError, RecursionError, json.JSONDecodeError, OverflowError) as error:
        raise ContractError("json.syntax", "invalid UTF-8 JSON") from error
    except ValueError as error:
        if isinstance(error, ContractError):
            raise
        raise ContractError("json.number", "non-finite number") from error


def load_json(path):
    return parse_json(path.read_text(encoding="utf-8"))


CHECKER = FormatChecker()


@CHECKER.checks("date-time", raises=ValueError)
def utc_seconds(value):
    if not isinstance(value, str):
        return True
    datetime.strptime(value, "%Y-%m-%dT%H:%M:%SZ")
    return True


@lru_cache(maxsize=1)
def schemas():
    documents = {p.relative_to(ROOT).as_posix(): load_json(p)
                 for p in ROOT.rglob("*.json") if p.name.endswith("schema.json")}
    for document in documents.values():
        Draft202012Validator.check_schema(document)
    registry = Registry().with_resources(
        (s["$id"], Resource.from_contents(s)) for s in documents.values())
    return documents, registry


def shape(kind, value):
    documents, registry = schemas()
    schema = documents[FORMATS[kind]]
    # Select a known branch so a bad field gets a useful error instead of
    # errors from all the unrelated operations. Unknown operations use oneOf.
    branch = schema
    if isinstance(value, dict) and kind == "class-app-v1":
        key = "refused" if value.get("kind") == "response" and value.get("status") == 403 else (
            f"{value.get('operation')}.{value.get('kind')}")
        branch = schema.get("$defs", {}).get(key, schema)
    if isinstance(value, dict) and kind == "save":
        branch = next((s for s in schema["oneOf"]
                       if s["properties"]["operation"]["const"] == value.get("operation")), schema)
    errors = Draft202012Validator(branch, registry=registry, format_checker=CHECKER).iter_errors(value)
    error = next(errors, None)
    if error:
        raise ContractError(f"schema.{error.validator}", f"{error.json_path}: {error.message[:500]}")


def valid_route(path):
    try:
        decoded = unquote(path, errors="strict")
        parts = urlsplit(decoded)
        # Cut before decoding: an encoded question mark belongs to the path.
        segments = unquote(path.split("?")[0], errors="strict").split("/")
    except (UnicodeError, ValueError) as error:
        raise ContractError("route.local", "invalid encoded path") from error
    require(not parts.scheme and not parts.netloc and decoded.startswith("/")
            and not decoded.startswith("//") and "#" not in decoded
            and not any(c in decoded for c in ("\\", "%"))
            and not any(ord(c) < 32 or ord(c) == 127 for c in decoded)
            and not any(p in (".", "..") for p in segments),
            "route.local", "path must stay on the same origin with no dot segments")


def json_depth(value):
    if isinstance(value, dict):
        return 1 + max((json_depth(v) for v in value.values()), default=0)
    if isinstance(value, list):
        return 1 + max((json_depth(v) for v in value), default=0)
    return 0


def extra_value(value):
    require(len(encoded(value)) <= 4096, "extras.bytes", "value exceeds 4096 UTF-8 bytes")
    require(json_depth(value) <= 16, "extras.depth", "value exceeds 16 container levels")
    pending = [value]
    while pending:
        part = pending.pop()
        if isinstance(part, dict):
            pending.extend(part.values())
        elif isinstance(part, list):
            pending.extend(part)
        elif type(part) in (int, float):
            require(type(part) is int and abs(part) <= 9007199254740991,
                    "extras.number", "numbers must be exact safe integers without decimals or exponents")


def api_rules(value):
    if value["kind"] == "request" and "x-app-step" in value["headers"]:
        require(int(value["headers"]["x-app-step"]) <= 1000,
                "api.step_limit", "save step exceeds 1000")
    body = value["body"]
    if value["operation"].startswith("extras.") and isinstance(body, dict) and "value" in body:
        extra_value(body["value"])


def selectors(step):
    operation, value = next(iter(step.items()))
    if operation == "follow":
        return [value]
    if operation == "submit":
        items = [value["form"]] + [{"label": field["label"]} for field in value["fields"]]
        if "button" in value:
            items.append({"label": value["button"]})
        labels = [(field["label"], encoded(field.get("within"))) for field in value["fields"]]
        require(len(labels) == len(set(labels)), "check.duplicate_label", "duplicate field label")
        return items
    if operation in ("expect_text", "expect_absent"):
        return [value["target"]]
    if operation in ("expect_count", "expect_order"):
        return [value["in"]]
    if operation == "expect_field":
        return [{"label": value["label"]}]
    return []


def record_definitions(names):
    records = names["records"]
    unique((r["name"] for r in records), "check.record_duplicate")
    for record in records:
        pattern = record["key_pattern"]
        require(re.fullmatch(r"(?:[A-Za-z0-9_.-]|\{[a-z][a-z0-9_]{0,31}\})+", pattern),
                "check.record_pattern", "invalid key_pattern")
        fields = re.findall(r"\{([^}]+)\}", pattern)
        require(len(fields) <= 16 and len(fields) == len(set(fields)),
                "check.record_pattern", "key_pattern repeats a parameter or has over 16")
        probe = re.sub(r"\{[^}]+\}", "1", pattern)
        require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*", probe),
                "check.record_pattern", "key_pattern must produce an extra key")
        extra_value(record["example"])
    return {r["name"]: r for r in records}


def record_expectation(value, records):
    require(value["record"] in records, "check.record_unknown", value["record"])
    pattern = records[value["record"]]["key_pattern"]
    fields = set(re.findall(r"\{([^}]+)\}", pattern))
    parameters = value["parameters"]
    require(set(parameters) == fields, "check.record_parameters",
            f"parameters differ: {sorted(set(parameters) ^ fields)}")
    require(all(type(v) is not float for v in parameters.values()),
            "check.record_parameters", "integer parameters cannot have a decimal point or exponent")
    key = re.sub(r"\{([^}]+)\}", lambda match: str(parameters[match[1]]), pattern)
    require(len(key) <= 128, "check.record_key_limit", "expanded record key exceeds 128 characters")
    extra_value(value["equals"])
    return key


def check_rules(value, journey=False):
    baseline = load_json(ROOT / "check/app-names.json")
    vocabulary = {k: set(v) | set(value["names"][k]) for k, v in baseline.items()}
    people = {p["id"] for p in load_json(ROOT / "seed.json")["people"]}
    records = record_definitions(value["names"])
    total = sum(len(s["steps"]) for s in value["scenes"])
    require(total <= 200, "check.steps_limit", "more than 200 steps")
    expectations = 0
    typed = set()
    for scene in value["scenes"]:
        if not journey or value["source"]["kind"] == "seed":
            require(scene["as"] in people, "check.person_unknown", f"unknown person {scene['as']}")
        else:
            require(scene["as"] == value["source"]["person"], "journey.person_mismatch", scene["as"])
        require("open" in scene["steps"][0], "check.first_open", "first step must open a page")
        for step in scene["steps"]:
            op = next(iter(step))
            expectations += op.startswith("expect_")
            if op == "open":
                valid_route(step[op])
            if op == "expect_record":
                record_expectation(step[op], records)
            for target in selectors(step):
                for key, name in target.items():
                    plural = {"link": "links", "heading": "headings", "label": "labels"}.get(key)
                    if plural == "links":
                        require(name in vocabulary[plural] or name in typed, "check.name_unknown",
                                f"{name} is neither in names nor typed by an earlier step")
                    elif plural:
                        require(name in vocabulary[plural], "check.name_unknown", name)
            if op == "submit":
                # Some of these are chosen from a list. Only the page shows which, so the runner refuses them.
                typed.update(field["value"] for field in step[op]["fields"])
    if not journey:
        require(expectations > 0, "check.no_expectation", "check has no expectation")
    elif value["source"]["kind"] == "seed":
        require(value["now"] == load_json(ROOT / "seed.json")["now"],
                "journey.seed_clock", "now differs from seed")


def code_names(check):
    validate("check", check)
    return copy.deepcopy({"version": check["version"], "names": check["names"]})


def unique(values, code):
    seen = set()
    for value in values:
        require(value not in seen, code, f"duplicate {value}")
        seen.add(value)


def seed_rules(seed):
    for key in ("people", "classes", "assignments", "submissions", "messages"):
        unique((r["id"] for r in seed[key]), "seed.duplicate_id")
    people = {p["id"]: p for p in seed["people"]}
    classes = {c["id"]: c for c in seed["classes"]}
    roles = Counter(p["role"] for p in people.values())
    require(roles == {"pupil": 6, "teacher": 2, "parent": 2}, "seed.roles", "expected 2 teachers, 6 pupils, 2 parents")

    def person(identifier, role):
        require(identifier in people and people[identifier]["role"] == role,
                "seed.reference", f"unknown {role} {identifier}")

    membership = {}
    taught_by = {teacher for c in classes.values() for teacher in c["teachers"]}
    require(taught_by == {p["id"] for p in people.values() if p["role"] == "teacher"},
            "seed.teacher_class", "every teacher must teach at least one class")
    for c in classes.values():
        for teacher in c["teachers"]:
            person(teacher, "teacher")
        for pupil in c["pupils"]:
            person(pupil, "pupil")
            require(pupil not in membership, "seed.pupil_class", pupil)
            membership[pupil] = c["id"]
    require(len(membership) == 6, "seed.pupil_class", "every pupil needs one class")
    unique((p["person"] for p in seed["parents"]), "seed.duplicate_id")
    for parent in seed["parents"]:
        person(parent["person"], "parent")
        for child in parent["children"]:
            person(child, "pupil")
    assignments = {a["id"]: a for a in seed["assignments"]}
    for a in assignments.values():
        require(a["class"] in classes, "seed.reference", a["class"])
        require(a["created_by"] in classes[a["class"]]["teachers"], "seed.assignment_teacher", a["created_by"])
        require(a["created_at"] <= seed["now"] and a["created_at"] <= a["deadline"], "seed.time", "assignment time")
    unique(((s["assignment"], s["pupil"]) for s in seed["submissions"]), "seed.duplicate_submission")
    for submission in seed["submissions"]:
        person(submission["pupil"], "pupil")
        require(submission["assignment"] in assignments, "seed.reference", str(submission["assignment"]))
        a = assignments[submission["assignment"]]
        require(membership[submission["pupil"]] == a["class"], "seed.submission_class", submission["pupil"])
        require(a["created_at"] <= submission["submitted_at"] <= seed["now"], "seed.time", "submission time")
    seed_messages(seed, people, membership, classes)
    unique(((e["family"], e["person"], e["key"]) for e in seed["extras"]), "seed.duplicate_extra")
    for extra in seed["extras"]:
        require(extra["person"] in people, "seed.reference", extra["person"])
        extra_value(extra["value"])


def seed_messages(seed, people, membership, classes):
    for message in seed["messages"]:
        pupil = message["about_pupil"]
        require(pupil in membership, "seed.reference", pupil)
        teachers = set(classes[membership[pupil]]["teachers"])
        parents = {p["person"] for p in seed["parents"] if pupil in p["children"]}
        sender, recipient = message["from"], message["to"]
        require(sender in people and recipient in people, "seed.reference", "message participant")
        allowed = (sender == pupil and recipient in teachers) or (
            sender in teachers and recipient in parents | {pupil})
        require(allowed, "seed.message_participants", f"{sender} to {recipient}")
        require(message["sent_at"] <= seed["now"], "seed.time", "message time")


def label_renames(renames):
    labels = load_json(ROOT / "check/app-names.json")["labels"]
    for rename in renames:
        require(rename["from"] in labels, "release.label_unknown", rename["from"])
        require(rename["to"] not in labels, "release.label_not_new", rename["to"])
    # An old text is one of the app and a new one is not, so no text can be on both sides.
    for side in ("from", "to"):
        unique((rename[side] for rename in renames), "release.label_twice")


def release_rules(value):
    require(value["id"] != value["previous"], "release.self_upgrade", "previous equals id")
    for field in ("id", "path"):
        unique((m[field] for m in value["migrations"]), "release.duplicate_migration")
    unique((c["path"] for c in value["owner_checks"]), "release.duplicate_check")
    current = value["data_contract"]["version"]
    require(all(v < current for v in value["data_contract"]["keeps"]),
            "release.keeps", "keeps must contain older contract versions")
    catalog = {o["operation"]: o for o in load_json(ROOT / "class-app-v1/operations.json")}
    for side in ("from", "to"):
        unique(((r[side + "_contract"], r[side]) for r in value["operation_renames"]),
               "release.rename_collision")
    for rename in value["operation_renames"]:
        require(rename["to_contract"] == f"class-app-v{current}" and
                int(rename["from_contract"].split("-v")[1]) < current,
                "release.rename_version", "rename must go from an older contract to this one")
        if rename["from_contract"] == "class-app-v1":
            require(rename["from"] in catalog, "release.rename_unknown", rename["from"])
            require(rename["kind"] == catalog[rename["from"]]["kind"], "release.rename_kind", rename["from"])
        unique([*rename.get("renamed_fields", {}).values(), *rename.get("new_fields", {})], "release.rename_field")
    label_renames(value.get("label_renames", []))
    paths = [value["data_contract"]["schema"]["path"]] + [m["path"] for m in value["migrations"]] + [c["path"] for c in value["owner_checks"]]
    if value["app"]["kind"] == "source":
        paths.append(value["app"]["path"])
    for path in paths:
        require(all(p not in (".", "..") for p in path.split("/")), "release.path", path)


def validate(kind, value):
    if kind == "change":
        return parse_change(value)
    require(kind in FORMATS, "format.unknown", kind)
    limit = 65536 if kind in ("check", "journey") else 1048576
    require(len(encoded(value)) <= limit, "document.size", f"over {limit} bytes")
    shape(kind, value)
    if kind == "class-app-v1":
        api_rules(value)
    elif kind == "pass":
        require(0 < value["expires"] - value["issued_at"] <= 60,
                "pass.lifetime", "expires must be 1 to 60 seconds after issued_at")
    elif kind in ("check", "journey"):
        check_rules(value, journey=kind == "journey")
    elif kind == "failure":
        valid_route(value["observed"]["path"])
    elif kind == "save" and value["operation"] == "extras.put":
        extra_value(value["body"]["value"])
    elif kind == "seed":
        seed_rules(value)
    elif kind == "release":
        release_rules(value)


def marker(line):
    return line in ("CHANGE 1", "SEARCH", "REPLACE", "CONTENT", "END", "DONE") or line.startswith(("FILE ", "NEW "))


def change_path(path):
    require(len(path) <= 240 and re.fullmatch(
        r"(?:pages|lib|public)/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_-]+\.(?:php|css|html)", path),
        "change.path", path)


def payload(lines, position, terminator):
    result = []
    while position < len(lines):
        line = lines[position]
        position += 1
        if line == terminator:
            return "".join(result), position
        if line.startswith("\\\\") or line.startswith("\\") and marker(line[1:]):
            line = line[1:]
        else:
            require(not marker(line), "change.syntax", f"unexpected marker {line}")
        result.append(line + "\n")
    raise ContractError("change.syntax", "truncated block")


def parse_change(text):
    require(len(text.encode("utf-8")) <= 262144, "change.size", "over 256 KiB")
    if text.endswith("\nDONE"):
        text += "\n"
    require("\r" not in text and "\0" not in text and text.endswith("\n"), "change.syntax", "requires LF lines and final LF")
    lines = text.split("\n")[:-1]
    require(lines and lines[0] == "CHANGE 1", "change.syntax", "expected CHANGE 1")
    blocks, position = [], 1
    while position < len(lines) and lines[position] != "DONE":
        directive = lines[position].split(" ", 1)
        require(len(directive) == 2 and directive[0] in ("FILE", "NEW"), "change.syntax", "expected FILE or NEW")
        kind, path = directive
        change_path(path)
        position += 1
        required = "SEARCH" if kind == "FILE" else "CONTENT"
        require(position < len(lines) and lines[position] == required, "change.syntax", f"expected {required}")
        position += 1
        search = ""
        if kind == "FILE":
            search, position = payload(lines, position, "REPLACE")
            # Python counts U+001C to U+001F as white space. Unicode and the Rust side do not.
            require(any(not c.isspace() or c in "\x1c\x1d\x1e\x1f" for c in search), "change.empty_search", "empty or blank-only SEARCH")
        replacement, position = payload(lines, position, "END")
        blocks.append((kind, path, search, replacement))
    require(position == len(lines) - 1 and lines[position] == "DONE", "change.syntax", "truncated change or trailing content")
    require(1 <= len(blocks) <= 32, "change.blocks", "requires 1 to 32 blocks")
    require(len({b[1] for b in blocks}) <= 16, "change.files", "over 16 files")
    require(sum(s.count("\n") + r.count("\n") for _, _, s, r in blocks) <= 2000,
            "change.lines", "over 2000 payload lines")
    return blocks


def replace_once(source, search, replacement):
    require("\r" not in source and "\0" not in source and (not source or source.endswith("\n")),
            "change.source", "source must be LF text with a final LF")
    lines = [line + "\n" for line in source.split("\n")[:-1]]
    needle = [line + "\n" for line in search.split("\n")[:-1]]
    for normalize in (lambda s: s, lambda s: s.rstrip("\n").rstrip(" \t"), lambda s: s.strip(" \t\n")):
        wanted = [normalize(line) for line in needle]
        matches = [i for i in range(len(lines) - len(needle) + 1)
                   if [normalize(line) for line in lines[i:i + len(needle)]] == wanted]
        require(len(matches) <= 1, "change.ambiguous", "ambiguous match")
        if matches:
            start = matches[0]
            return "".join(lines[:start]) + replacement + "".join(lines[start + len(needle):])
    raise ContractError("change.no_match", "no match")


def apply_change(text, files):
    result = dict(files)
    for kind, path, search, replacement in parse_change(text):
        if kind == "NEW":
            require(path not in result, "change.exists", f"{path} already exists")
            result[path] = replacement
        else:
            require(path in result, "change.missing", f"{path} missing")
            result[path] = replace_once(result[path], search, replacement)
    return result
