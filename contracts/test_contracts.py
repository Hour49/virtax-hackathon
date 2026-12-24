"""Behavior tests for the formats, independent of the runtime crates."""

import copy
import json
import unittest
from pathlib import Path

from rules import ContractError, apply_change, code_names, load_json, validate

ROOT = Path(__file__).resolve().parent


class ContractTests(unittest.TestCase):
    def example(self, kind, name):
        return load_json(ROOT / kind / "examples" / f"{name}.json")

    def rejected(self, kind, value, code):
        with self.assertRaises(ContractError) as error:
            validate(kind, value)
        self.assertEqual(error.exception.code, code)

    def test_examples(self):
        cases = load_json(ROOT / "examples.json")
        listed = {case["file"] for case in cases}
        on_disk = {p.relative_to(ROOT).as_posix() for p in ROOT.glob("*/examples/*") if p.is_file()}
        self.assertEqual(listed, on_disk)
        self.assertEqual(len(listed), len(cases))
        counts = {}
        for case in cases:
            counts.setdefault(case["format"], [0, 0])["error" in case] += 1
            with self.subTest(file=case["file"]):
                path = ROOT / case["file"]
                value = path.read_text(encoding="utf-8") if case["format"] == "change" else load_json(path)
                if "error" in case:
                    with self.assertRaises(ContractError) as error:
                        validate(case["format"], value)
                    self.assertEqual(error.exception.code, case["error"])
                    self.assertIn(case["reason"], str(error.exception))
                else:
                    validate(case["format"], value)
        self.assertEqual(set(counts), {"class-app-v1", "check", "failure", "change",
                                       "pass", "save", "journey", "release", "seed"})
        for kind, (valid, invalid) in counts.items():
            with self.subTest(format=kind):
                self.assertGreaterEqual(valid, 2)
                self.assertGreaterEqual(invalid, 3)

    def test_shared_routes_in_checks_and_journeys(self):
        cases = load_json(ROOT / "route-examples.json")
        self.assertTrue(any(case["valid"] for case in cases))
        self.assertTrue(any(not case["valid"] for case in cases))
        self.assertEqual(len({case["path"] for case in cases}), len(cases))
        for case in cases:
            for kind, example in (("check", "valid-teacher"), ("journey", "valid-seed")):
                with self.subTest(path=case["path"], format=kind, reason=case["reason"]):
                    value = self.example(kind, example)
                    value["scenes"][0]["steps"][0]["open"] = case["path"]
                    if case["valid"]:
                        validate(kind, value)
                    else:
                        with self.assertRaises(ContractError):
                            validate(kind, value)

    def test_examples_select_declared_links_directly(self):
        seen = 0
        for path in (ROOT / "check/examples").glob("*.json"):
            value = load_json(path)
            for scene in value.get("scenes", []):
                for step in scene.get("steps", []):
                    expectation = step.get("expect_text", {})
                    text = expectation.get("contains")
                    if text in value.get("names", {}).get("links", []):
                        with self.subTest(file=path.name, link=text):
                            self.assertEqual(expectation["target"], {"link": text})
                        seen += 1
        self.assertGreater(seen, 0)

    def test_code_prompt_gets_only_names(self):
        check = self.example("check", "valid-teacher")
        exported = code_names(check)
        self.assertEqual(set(exported), {"version", "names"})
        self.assertNotIn("scenes", json.dumps(exported))
        self.assertNotIn("Ana", json.dumps(exported))
        exported["names"]["headings"].append("Changed")
        self.assertNotIn("Changed", check["names"]["headings"])

    def test_new_label_must_be_declared(self):
        check = self.example("check", "valid-pupil")
        submit = next(s["submit"] for s in check["scenes"][0]["steps"] if "submit" in s)
        submit["fields"][0]["label"] = "Undeclared"
        self.rejected("check", check, "check.name_unknown")

    def named_record_check(self):
        value = self.example("check", "valid-pupil")
        value["names"]["records"] = [{"name": "step", "key_pattern": "assignment-{assignment}.step-{n}",
                                      "meaning": "Whether this task step is done.", "example": {"done": False}}]
        value["scenes"][0]["steps"] = [
            {"open": "/assignments?id=5"},
            {"expect_field": {"label": "Done", "value": "on"}},
            {"expect_record": {"record": "step", "parameters": {"assignment": 5, "n": 1},
                               "equals": {"done": True}}}]
        return value

    def test_record_names_reach_code_without_family_or_expectation(self):
        value = self.named_record_check()
        validate("check", value)
        exported = code_names(value)
        self.assertEqual(exported["names"]["records"][0]["example"], {"done": False})
        self.assertNotIn("family", json.dumps(value))
        self.assertNotIn("equals", json.dumps(exported))

    def test_named_record_parameters_must_match_pattern(self):
        value = self.named_record_check()
        value["scenes"][0]["steps"][2]["expect_record"]["parameters"].pop("n")
        self.rejected("check", value, "check.record_parameters")

    def test_record_names_are_unique_and_references_must_exist(self):
        value = self.named_record_check()
        value["names"]["records"].append(copy.deepcopy(value["names"]["records"][0]))
        self.rejected("check", value, "check.record_duplicate")
        value = self.named_record_check()
        value["scenes"][0]["steps"][2]["expect_record"]["record"] = "unknown"
        self.rejected("check", value, "check.record_unknown")

    def test_field_expectations_require_declared_labels(self):
        value = self.named_record_check()
        value["scenes"][0]["steps"][1]["expect_field"]["label"] = "Hidden answer"
        self.rejected("check", value, "check.name_unknown")

    def test_repeated_things_are_told_apart_by_their_item(self):
        steps = ["Choose a plant near your window.", "Draw its leaves and label the shapes."]
        within = [{"item": step} for step in steps] + [{"data_id": "assignment-5"}]
        value = self.named_record_check()
        value["names"]["links"] = ["Open"]
        value["scenes"][0]["steps"] = [
            {"open": "/"},
            {"follow": {"link": "Open", "within": within[2]}},
            {"submit": {"form": {"label": "Save step", "within": within[0]},
                        "fields": [{"label": "Done", "within": w, "value": "on"} for w in within[:2]]}},
            {"expect_field": {"label": "Done", "within": within[1], "value": "on"}},
            {"expect_text": {"target": {"link": "Open", "within": within[0]}, "contains": "Open"}}]
        validate("check", value)
        # Text from the test data is an expectation, so the code writer never sees it.
        self.assertNotIn("Choose a plant", json.dumps(code_names(value)))

        fields = value["scenes"][0]["steps"][2]["submit"]["fields"]
        fields[1]["within"] = fields[0]["within"]
        self.rejected("check", value, "check.duplicate_label")

    def test_a_name_inside_an_item_must_be_declared_too(self):
        value = self.named_record_check()
        value["scenes"][0]["steps"][1]["expect_field"] = {
            "label": "Hidden answer", "within": {"item": "Choose a plant"}, "value": "on"}
        self.rejected("check", value, "check.name_unknown")

    def test_a_link_can_have_a_text_that_an_earlier_step_typed(self):
        title = "Grow a bean in a jar"
        value = self.example("check", "valid-typed-title")
        # The title is no name, so the code writer never sees it.
        self.assertNotIn(title, json.dumps(code_names(value)))
        teacher, pupil = value["scenes"]

        def check(*scenes):
            return {**value, "scenes": [{**scene, "steps": steps} for scene, steps in scenes]}

        make, look = teacher["steps"], pupil["steps"]
        page = look[:1]
        targets = ({"follow": {"link": title}}, {"follow": {"link": title, "within": {"item": title}}},
                   {"expect_text": {"target": {"link": title}, "contains": "bean"}},
                   {"expect_absent": {"target": {"link": title}, "text": "Toma"}})
        for step in targets:
            with self.subTest(step=step):
                # In a later scene of somebody else, and further down in the same one.
                validate("check", check((teacher, make), (pupil, page + [step] + look[2:])))
                validate("check", check((teacher, make + page + [step] + look[2:])))
                self.rejected("check", check((pupil, page + [step] + look[2:]), (teacher, make)),
                              "check.name_unknown")
                self.rejected("check", check((teacher, page + [step] + make + look[2:])),
                              "check.name_unknown")
                # A text that only another check typed.
                self.rejected("check", check((pupil, page + [step] + look[2:])), "check.name_unknown")
        for text in ("Grow a bean", title + "s", title.lower(), "Grow a  bean in a jar"):
            with self.subTest(text=text):
                wrong = check((teacher, make), (pupil, page + [{"follow": {"link": text}}] + look[2:]))
                self.rejected("check", wrong, "check.name_unknown")
        # Only a link. The code writer has to know the other names.
        for step in ({"expect_text": {"target": {"heading": title}, "contains": "bean"}},
                     {"expect_field": {"label": title, "value": ""}}):
            with self.subTest(step=step):
                self.rejected("check", check((teacher, make), (pupil, page + [step])), "check.name_unknown")

    def test_a_journey_keeps_the_links_of_its_check(self):
        check = self.example("check", "valid-typed-title")
        scenes = [{**scene, "steps": [step for step in scene["steps"] if not next(iter(step)).startswith("expect_")]}
                  for scene in check["scenes"]]
        journey = {**self.example("journey", "valid-seed"), "names": check["names"], "scenes": scenes}
        validate("journey", journey)
        self.rejected("journey", {**journey, "scenes": scenes[::-1]}, "check.name_unknown")

    def test_the_kind_of_list_is_not_part_of_a_check(self):
        for step in ({"expect_count": {"in": {"page": True}, "items": "rows", "exactly": 1}},
                     {"expect_order": {"in": {"page": True}, "items": "rows", "texts": ["Ana"]}}):
            with self.subTest(step=step):
                value = self.example("check", "valid-teacher")
                value["scenes"][0]["steps"] = [{"open": "/"}, step]
                self.rejected("check", value, "schema.oneOf")
                next(iter(step.values())).pop("items")
                validate("check", value)

    def test_ambiguous_and_missing_targets_have_distinct_reasons(self):
        value = self.example("failure", "valid-link")
        for reason in ("ambiguous_target", "not_found"):
            value["reason"] = reason
            validate("failure", value)
        value["reason"] = "expected two pupils"
        self.rejected("failure", value, "schema.enum")

    def test_expectations_are_required(self):
        check = self.example("check", "valid-teacher")
        check["scenes"][0]["steps"] = [{"open": "/"}]
        self.rejected("check", check, "check.no_expectation")

    def test_real_journey_cannot_change_person(self):
        journey = self.example("journey", "valid-person")
        journey["scenes"][0]["as"] = "pupil-2"
        self.rejected("journey", journey, "journey.person_mismatch")

    def test_pass_lifetime_is_bounded(self):
        value = self.example("pass", "valid-current")
        value["expires"] = value["issued_at"] + 61
        self.rejected("pass", value, "pass.lifetime")

    def test_teacher_can_find_parent_message_recipients(self):
        value = self.example("class-app-v1", "valid-me-get-response")
        self.assertIn("contacts", value["body"])
        contacts = value["body"]["contacts"]
        self.assertIn({"person": {"id": "parent-1", "name": "Iona Mără", "role": "parent"},
                       "pupils": ["pupil-1", "pupil-5"]}, contacts)

    def test_routes_reject_invalid_utf8_and_encoded_controls(self):
        for route in ("/%ff", "/%09bad", "/%2fother.test", "/%2e%2e/manage"):
            with self.subTest(route=route):
                check = self.example("check", "valid-teacher")
                check["scenes"][0]["steps"][0]["open"] = route
                self.rejected("check", check, "route.local")

    def test_seed_has_consecutive_and_separate_misses(self):
        seed = load_json(ROOT / "seed.json")
        validate("seed", seed)
        due = sorted((a for a in seed["assignments"]
                      if a["class"] == "class-7a" and a["deadline"] < seed["now"]),
                     key=lambda a: (a["deadline"], a["id"]))
        def missed(pupil):
            return [not any(s["pupil"] == pupil and s["assignment"] == a["id"]
                            and s["submitted_at"] <= a["deadline"]
                            for s in seed["submissions"]) for a in due]
        self.assertEqual(missed("pupil-1"), [False, False, True, True])
        self.assertEqual(missed("pupil-2"), [True, False, True, False])
        self.assertEqual(missed("pupil-3"), [False, False, False, True])
        self.assertEqual(missed("pupil-4"), [True, False, False, False])

    def test_seed_preserves_other_hard_cases(self):
        seed = load_json(ROOT / "seed.json")
        self.assertEqual(seed["now"], "2026-12-23T12:00:00Z")
        deadlines = [a["deadline"] for a in seed["assignments"]]
        self.assertLess(len(set(deadlines)), len(deadlines))
        self.assertTrue(any(len(a["title"]) > 200 for a in seed["assignments"]))
        self.assertTrue(any("<script>" in m["text"] for m in seed["messages"]))
        names = " ".join(p["name"] for p in seed["people"])
        self.assertIn("'", names)
        self.assertTrue(any(ord(c) > 127 for c in names))
        self.assertFalse(any("2026-12-21" <= a["deadline"] < "2026-12-28"
                             for a in seed["assignments"] if a["class"] == "class-7b"))
        self.assertEqual(seed["parents"][0]["children"], ["pupil-1", "pupil-5"])

    def test_seed_supports_shared_teaching_and_both_recipients(self):
        seed = load_json(ROOT / "seed.json")
        for classroom in seed["classes"]:
            self.assertIn("teachers", classroom)
        shared = set(seed["classes"][0]["teachers"]) & set(seed["classes"][1]["teachers"])
        self.assertIn("teacher-1", shared)
        self.assertEqual({m["to"] for m in seed["messages"] if m["from"] == "pupil-5"},
                         {"teacher-1", "teacher-2"})
        self.assertEqual({a["created_by"] for a in seed["assignments"] if a["id"] in (1, 2, 3)},
                         {"teacher-1"})
        self.assertEqual({a["class"] for a in seed["assignments"] if a["id"] in (5, 6)},
                         {"class-7a"})
        self.assertTrue(any(a["instructions"].count(".") >= 2 for a in seed["assignments"]))
        parents = {p["id"] for p in seed["people"] if p["role"] == "parent"}
        self.assertTrue(any(m["to"] in parents for m in seed["messages"]))

    def test_the_demo_school_changes_only_what_no_check_names(self):
        """An update tests on a copy of the live data, with checks that name the first school's rows."""
        first, demo = (load_json(ROOT / name) for name in ("seed.json", "demo-school.json"))
        validate("seed", demo)
        changed = {(5, "title"), (5, "deadline"), (6, "deadline")}
        found = {(old["id"], field)
                 for old, new in zip(first["assignments"], demo["assignments"], strict=True)
                 for field in old | new if old.get(field) != new.get(field)}
        self.assertEqual(found, changed)
        old = len(first["messages"])
        self.assertEqual(demo["messages"][:old], first["messages"])
        self.assertEqual([m["id"] for m in demo["messages"][old:]], [7, 8, 9, 10, 11])
        self.assertEqual(demo["extras"], [], "small records come from using a wish")
        for part in set(first) - {"assignments", "messages", "extras"}:
            self.assertEqual(demo[part], first[part], part)

    def test_the_demo_school_has_no_test_data_on_the_first_screen(self):
        demo = load_json(ROOT / "demo-school.json")
        self.assertLessEqual(max(len(a["title"]) for a in demo["assignments"]), 40)
        # The owner's checks look for this message, so it stays. A list begins with the oldest one.
        odd = [m for m in demo["messages"] if "<" in m["text"]]
        self.assertEqual([m["id"] for m in odd], [1])
        ana = sorted((m for m in demo["messages"] if "pupil-1" in (m["from"], m["to"])),
                     key=lambda m: (m["sent_at"], m["id"]))
        self.assertEqual([m["id"] for m in ana], [7, 8, 9, 10, 1])

    def test_only_ana_has_missed_two_in_a_row_until_the_end_of_january(self):
        """The live app has the real time, and a deadline that passes changes who is on the teacher's list."""
        def listed(name, now):
            school, found = load_json(ROOT / name), set()
            for group in school["classes"]:
                due = sorted((a for a in school["assignments"]
                              if a["class"] == group["id"] and a["deadline"] < now),
                             key=lambda a: (a["deadline"], a["id"]))
                for pupil in group["pupils"]:
                    missed = [not any(s["pupil"] == pupil and s["assignment"] == a["id"]
                                      and s["submitted_at"] <= a["deadline"]
                                      for s in school["submissions"]) for a in due]
                    if any(one and two for one, two in zip(missed, missed[1:])):
                        found.add(pupil)
            return found

        first_day, last_moment = "2026-12-23T12:00:00Z", "2027-01-29T16:00:00Z"
        deadlines = {a["deadline"] for a in load_json(ROOT / "demo-school.json")["assignments"]}
        after = {d.replace(":00Z", ":01Z") for d in deadlines if first_day < d < last_moment}
        self.assertTrue(after)
        for now in {first_day, last_moment} | after:
            self.assertEqual(listed("demo-school.json", now), {"pupil-1"}, now)
        # Why there is a school for the demo at all.
        self.assertEqual(listed("seed.json", "2026-12-24T16:00:01Z"),
                         {"pupil-1", "pupil-2", "pupil-3", "pupil-4"})

    def test_duplicate_json_keys_are_rejected(self):
        from rules import parse_json
        with self.assertRaisesRegex(ContractError, "duplicate key"):
            parse_json('{"version":1,"version":2}')

    def test_non_json_numbers_are_rejected(self):
        from rules import parse_json
        with self.assertRaises(ContractError):
            parse_json('{"value":NaN}')

    def patch(self, search, replacement):
        return f"CHANGE 1\nFILE pages/home.php\nSEARCH\n{search}REPLACE\n{replacement}END\nDONE\n"

    def test_matching_ladder(self):
        for source in ["  old();\n", "  old();  \n", "\told();\n"]:
            with self.subTest(source=source):
                result = apply_change(self.patch("  old();\n", "new();\n"),
                                      {"pages/home.php": source})
                self.assertEqual(result["pages/home.php"], "new();\n")

    def test_ambiguous_match_never_uses_a_looser_rule(self):
        with self.assertRaisesRegex(ContractError, "ambiguous"):
            apply_change(self.patch("old();\n", "new();\n"),
                         {"pages/home.php": "old();\nold();\n"})

    def test_failed_second_block_leaves_input_unchanged(self):
        first = self.patch("old();\n", "new();\n").removesuffix("DONE\n")
        patch = first + "FILE pages/other.php\nSEARCH\nmissing\nREPLACE\nx\nEND\nDONE\n"
        files = {"pages/home.php": "old();\n", "pages/other.php": "keep\n"}
        before = copy.deepcopy(files)
        with self.assertRaisesRegex(ContractError, "no match"):
            apply_change(patch, files)
        self.assertEqual(files, before)

    def test_new_file_must_not_exist(self):
        patch = "CHANGE 1\nNEW pages/summary.php\nCONTENT\n<?php\nEND\nDONE\n"
        self.assertEqual(apply_change(patch, {})["pages/summary.php"], "<?php\n")
        with self.assertRaisesRegex(ContractError, "already exists"):
            apply_change(patch, {"pages/summary.php": "old\n"})

    def test_only_lf_defines_a_search_line(self):
        with self.assertRaisesRegex(ContractError, "no match"):
            apply_change(self.patch("next();\n", "replacement();\n"),
                         {"pages/home.php": "old();\u2028next();\n"})

    def test_only_the_line_break_after_done_may_be_missing(self):
        patch = self.patch("old();\n", "new();\n")
        for reply in (patch, patch.removesuffix("\n")):
            self.assertEqual(apply_change(reply, {"pages/home.php": "old();\n"}),
                             {"pages/home.php": "new();\n"})
        for reply in (patch.removesuffix("DONE\n"), patch.removesuffix("\nDONE\n"), patch + "\n",
                      patch.removesuffix("\n") + " "):
            with self.assertRaisesRegex(ContractError, "change.syntax"):
                apply_change(reply, {"pages/home.php": "old();\n"})

    def test_only_unicode_white_space_is_a_blank_search(self):
        separator = self.patch("\x1c\n", "new\n")
        self.assertEqual(apply_change(separator, {"pages/home.php": "\x1c\n"})["pages/home.php"], "new\n")
        for blank in " \t\v\f\x85\xa0\u2028\u3000":
            self.rejected("change", self.patch(blank + "\n", "new\n"), "change.empty_search")

    def test_change_literal_markers_are_escaped(self):
        patch = self.patch("\\END\n", "\\\\END\n")
        self.assertEqual(apply_change(patch, {"pages/home.php": "END\n"})
                         ["pages/home.php"], "\\END\n")

    def test_a_backslash_that_escapes_nothing_is_an_ordinary_character(self):
        patch = self.patch("old();\n", "\\App\\run();\n\\\\server\n\\\n")
        self.assertEqual(apply_change(patch, {"pages/home.php": "old();\n"})
                         ["pages/home.php"], "\\App\\run();\n\\server\n\\\n")

    def test_extras_limit_counts_utf8_bytes(self):
        value = self.example("class-app-v1", "valid-extra-write")
        value["body"]["value"] = "é" * 2048
        self.rejected("class-app-v1", value, "extras.bytes")

    def test_extra_numbers_have_a_shared_exact_encoding(self):
        for number in (1.0, 1.5, 9007199254740992, -9007199254740992):
            with self.subTest(number=number):
                value = self.example("class-app-v1", "valid-extra-write")
                value["body"]["value"] = {"count": number}
                self.rejected("class-app-v1", value, "extras.number")

    def test_catalog_matches_api_operations_and_fixtures(self):
        from rules import schemas
        documents, _ = schemas()
        definitions = documents["class-app-v1/schema.json"]["$defs"]
        catalog = load_json(ROOT / "class-app-v1/operations.json")
        keys = set()
        fixtures = [load_json(ROOT / case["file"]) for case in load_json(ROOT / "examples.json")
                    if case["format"] == "class-app-v1" and "error" not in case]
        self.assertEqual(len(catalog), 10)
        self.assertEqual(len({(o["method"], o["path"]) for o in catalog}), 10)
        for operation in catalog:
            for kind in ("request", "response"):
                key = f"{operation['operation']}.{kind}"
                keys.add(key)
                self.assertEqual(operation[kind].split("#/$defs/")[1], key)
                self.assertIn(key, definitions)
                self.assertTrue(any(f["kind"] == kind and f["operation"] == operation["operation"]
                                    and f.get("status") != 403 for f in fixtures))
        self.assertEqual(set(definitions), keys | {"refused"})

    def test_release_renames_are_one_to_one(self):
        value = self.example("release", "valid-upgrade")
        rename = copy.deepcopy(value["operation_renames"][0])
        rename["from"] = "submissions.list"
        value["operation_renames"].append(rename)
        self.rejected("release", value, "release.rename_collision")

    def test_release_renames_name_each_field_once(self):
        def upgrade(**fields):
            value = self.example("release", "valid-renamed-fields")
            value["operation_renames"][0].update(fields)
            return value
        validate("release", upgrade())
        self.rejected("release", upgrade(renamed_fields={"a": "c", "b": "c"}), "release.rename_field")
        self.rejected("release", upgrade(renamed_fields={"a": "c"}, new_fields={"c": 1}), "release.rename_field")
        self.rejected("release", upgrade(renamed_fields={"Text": "words"}), "schema.pattern")

    def test_a_label_gets_one_new_text_that_the_app_does_not_have(self):
        def renames(*entries):
            value = self.example("release", "valid-renamed-label")
            read = {"reviewed_by": "owner-1", "reviewed_at": "2026-12-23T12:00:00Z"}
            value["label_renames"] = [{"from": old, "to": new, **read} for old, new in entries]
            return value
        validate("release", renames(("Title", "Headline"), ("Hand in", "Give it in")))
        for code, *entries in (
                ("release.label_twice", ("Title", "Headline"), ("Title", "Name")),
                ("release.label_twice", ("Title", "Headline"), ("Work", "Headline")),
                ("release.label_unknown", ("Subject", "Headline")),
                ("release.label_unknown", ("title", "Headline")),
                # A link and a heading of the app, and no label.
                ("release.label_unknown", ("Assignments", "Tasks")),
                ("release.label_not_new", ("Title", "Class")),
                ("release.label_not_new", ("Title", "Headline"), ("Work", "Hand in"))):
            with self.subTest(entries=entries):
                self.rejected("release", renames(*entries), code)
        # On both sides. It is a chain, a circle or no change, and which rule says so does not matter.
        for entries in ((("Title", "Headline"), ("Headline", "Name")), (("Title", "Work"), ("Work", "Title")),
                        (("Title", "Title"),)):
            with self.subTest(entries=entries), self.assertRaises(ContractError):
                validate("release", renames(*entries))

    def test_a_release_without_renamed_labels_does_not_mention_them(self):
        value = self.example("release", "valid-renamed-label")
        self.assertTrue(value.pop("label_renames"))
        validate("release", value)
        # Otherwise the same release could be written in several ways, and each has another hash.
        self.rejected("release", {**value, "label_renames": []}, "schema.minItems")
        self.rejected("release", {**value, "label_renames": None}, "schema.type")


if __name__ == "__main__":
    unittest.main()
