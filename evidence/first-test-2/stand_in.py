"""Stand-in for the check runner of crates/checks (#27). It runs the checks of the counted result from start to end. Throwaway.

It follows contracts/check/README.md. shortcut: no limits on page size and nesting, odd addresses are not refused, and line breaks inside
`pre` and `textarea` count as spaces when they are part of a longer text.
Use it only on pages from invented test data. The real runner repeats the runs later (see CHECK_RUNNER in ft2.py).
"""
import json
import re
from urllib.parse import urldefrag, urlencode, urljoin

import requests
from bs4 import BeautifulSoup, NavigableString

import rules

INLINE = set("a abbr b bdi bdo cite code data dfn em i kbd mark q s samp small span strong sub sup time u var wbr".split())
UNSEEN = set("head script style template noscript iframe datalist".split())
BUTTONS = ("submit", "image", "button", "reset")


class Fail(Exception):
    """A failed step. Its text is one of the reasons in contracts/failure."""


def one(found):
    if len(found) != 1:
        raise Fail("ambiguous_target" if found else "not_found")
    return found[0]


def unseen(el):
    return (el.name in UNSEEN or el.has_attr("hidden") or el.name == "dialog" and not el.has_attr("open")
            or el.name == "input" and el.get("type", "").lower() == "hidden")


def squash(text):
    return re.sub(r"[ \t\n\r\f]+", " ", text).strip(" ")


def text(el, skip=()):
    out = []

    def walk(node):
        for child in node.children:
            if isinstance(child, NavigableString):
                if type(child) is NavigableString:  # comments and script text are subclasses
                    out.append(str(child))
            elif not unseen(child) and child.name not in skip:
                gap = "" if child.name in INLINE else " "
                out.append(gap)
                walk(child)
                out.append(gap)
    walk(el)
    return squash("".join(out))


def is_item(el):
    return el.name == "li" or el.name == "tr" and el.find("td", recursive=False) is not None


def holds(place, el):
    """Is `el` this place, or inside it? By identity: bs4 calls two equal elements the same."""
    return el is place or any(parent is place for parent in el.parents)


class Page:
    def __init__(self, path, status, html):
        self.path, self.status, self.dom = path, status, BeautifulSoup(html, "html5lib")

    def all(self, place, *names):
        return [e for e in self.dom.find_all(list(names)) if holds(place, e) and not any(unseen(p) for p in (e, *e.parents))]

    def place(self, within):
        if within is None:
            return self.dom
        if "data_id" in within:
            return self.element(within)
        hits = [e for e in self.all(self.dom, "li", "tr") if is_item(e) and within["item"] in text(e)]
        return one([e for e in hits if not any(o is not e and holds(e, o) for o in hits)])

    def items(self, place):
        found = [e for e in self.all(place, "li", "tr") if is_item(e) and e is not place]
        return [e for e in found if not any(o is not e and holds(o, e) for o in found)]

    def controls(self, label, place, fields=True, buttons=True):
        """Fields and buttons with this name. A radio group is the list of its buttons."""
        found = []
        if fields:
            for name in self.all(self.dom, "label"):
                if text(name, skip=("select", "textarea", "button")) != label:
                    continue
                inputs = [e for e in self.all(self.dom, "input", "select", "textarea")
                          if (e.get("id") == name["for"] if name.has_attr("for") else holds(name, e))]
                found += [e for e in inputs[:1] if e.get("type", "").lower() not in (*BUTTONS, "radio") and not any(e is f for f in found)]
            for group in self.all(self.dom, "fieldset"):
                legend = group.find("legend", recursive=False)
                if legend and text(legend) == label:
                    radios = [e for e in self.all(group, "input") if e.get("type", "").lower() == "radio" and e.find_parent("fieldset") is group]
                    found += [[e for e in radios if e.get("name") == name] for name in dict.fromkeys(e.get("name") for e in radios)]
        if buttons:
            found += [e for e in self.all(self.dom, "button", "input")
                      if (e.get("type", "submit").lower() == "submit" if e.name == "button" else e.get("type", "").lower() == "submit")
                      and (text(e) if e.name == "button" else squash(e.get("value", "Submit"))) == label]
        return [c for c in found if c and holds(place, c[0] if isinstance(c, list) else c)]

    def element(self, selector):
        place = self.place(selector.get("within"))
        if "page" in selector:
            return one(self.all(self.dom, "main"))
        if "data_id" in selector:
            return one([e for e in self.dom.find_all(id=selector["data_id"]) if not any(unseen(p) for p in (e, *e.parents))])
        if "link" in selector:
            return one([a for a in self.all(place, "a") if a.has_attr("href") and text(a) == selector["link"]])
        if "heading" in selector:
            first = lambda s: s.find(re.compile(r"^h[1-6]$"), recursive=False)
            return one([s for s in self.all(self.dom, "section", "main") if first(s) and text(first(s)) == selector["heading"]])
        return one(self.controls(selector["label"], place))

    def option_name(self, radio):
        return next((text(n, skip=("select", "textarea", "button")) for n in self.all(self.dom, "label")
                     if (n["for"] == radio.get("id") if n.has_attr("for") else holds(n, radio))), "")

    def value(self, control):
        if isinstance(control, list):
            return next((self.option_name(r) for r in reversed(control) if r.has_attr("checked")), "")
        if control.name == "select":
            if control.has_attr("multiple"):
                raise Fail("invalid_field_value")
            options = control.find_all("option")
            marked = [o for o in options if o.has_attr("selected")] or [o for o in options if not o.has_attr("disabled")][:1]
            return text(marked[-1]) if marked else ""
        if control.name == "textarea":
            return control.get_text()
        if control.get("type", "").lower() == "checkbox":
            return "on" if control.has_attr("checked") else ""
        return control.get("value", "")

    def form(self, selector):
        element = self.element(selector)
        if "label" in selector:
            element = element[0] if isinstance(element, list) else element
            owner = self.dom.find_all("form", id=element["form"]) if element.has_attr("form") else list(filter(None, [element.find_parent("form")]))
            return one(owner), element
        return (element if element.name == "form" else one(self.all(element, "form"))), None

    def filled(self, step):
        """The address and the pairs a browser would send for this `submit` step."""
        form, named = self.form(step["form"])
        mine = [e for e in self.dom.find_all(["input", "select", "textarea", "button"])
                if (e["form"] == form.get("id") if e.has_attr("form") else holds(form, e))]
        inside = lambda c: any(e is (c[0] if isinstance(c, list) else c) for e in mine)
        wanted = {}
        for entry in step["fields"]:
            control = one([c for c in self.controls(entry["label"], self.place(entry.get("within")), buttons=False) if inside(c)])
            key = id(control[0] if isinstance(control, list) else control)
            rules.require(key not in wanted, "check.control_twice", f"two entries set the field {entry['label']}")
            wanted[key] = self.choose(control, entry["value"])
        is_submit = lambda e: e.get("type", "submit" if e.name == "button" else "").lower() == "submit"
        if "button" in step:
            pressed = one([b for b in self.controls(step["button"], self.dom, fields=False) if inside(b)])
        else:
            pressed = named if named is not None and is_submit(named) else one([e for e in mine if e.name in ("button", "input") and is_submit(e)])
        if form.get("method", "get").lower() != "post" or pressed.has_attr("disabled"):
            raise Fail("request_failed")
        picked = {key for keys in wanted.values() if isinstance(keys, set) for key in keys}
        groups = {id(r) for key, value in wanted.items() if isinstance(value, set) for r in self.siblings(mine, key)}
        pairs = []
        for e in mine:
            kind = e.get("type", "").lower()
            if not e.get("name") or e.has_attr("disabled") or kind in ("file", "button", "reset"):
                continue
            if e.name == "button" or kind in ("submit", "image"):
                value = e.get("value", "") if e is pressed else None
            elif kind == "radio":
                on = id(e) in picked if id(e) in groups else e.has_attr("checked")
                value = e.get("value", "on") if on else None
            elif kind == "checkbox":
                value = e.get("value", "on") if (wanted[id(e)] if id(e) in wanted else self.value(e)) else None
            elif e.name == "select":
                option = wanted.get(id(e)) or next((o for o in e.find_all("option") if text(o) == self.value(e)), None)
                value = None if option is None else option.get("value", text(option))
            else:
                value = wanted[id(e)] if id(e) in wanted else self.value(e)
            if value is not None:
                pairs.append((e["name"], re.sub(r"\r\n|\r|\n", "\r\n", value)))
        return pressed.get("formaction") or form.get("action") or "", pairs

    @staticmethod
    def siblings(mine, key):
        first = next(e for e in mine if id(e) == key)
        return [e for e in mine if e.get("type", "").lower() == "radio" and e.get("name") == first.get("name")]

    def choose(self, control, value):
        """What to send for this value: a text, an <option>, or the set of chosen radio buttons."""
        if isinstance(control, list):
            return {id(self.pick([r for r in control if self.option_name(r) == value]))}
        if control.has_attr("disabled") or control.has_attr("readonly") or control.has_attr("multiple") or control.get("type", "").lower() == "file":
            raise Fail("invalid_field_value")
        if control.name == "select":
            return self.pick([o for o in control.find_all("option") if text(o) == value])
        if control.get("type", "").lower() == "checkbox" and value not in ("on", ""):
            raise Fail("invalid_field_value")
        return value

    @staticmethod
    def pick(options):
        if not options:
            raise Fail("invalid_field_value")
        return one(options)


class Visitor:
    """One person at the class app's development router."""

    def __init__(self, url, person):
        self.url, self.person, self.page = url, person, None
        self.http = requests.Session()
        self.http.get(f"{url}/__dev/as/{person}", allow_redirects=False, timeout=20).raise_for_status()

    def visit(self, path, pairs=None):
        try:
            for _ in range(6):
                if pairs is None:
                    answer = self.http.get(self.url + path, allow_redirects=False, timeout=30)
                else:
                    answer = self.http.post(self.url + path, data=urlencode(pairs), allow_redirects=False, timeout=30, headers={
                        "Origin": self.url, "Content-Type": "application/x-www-form-urlencoded"})
                if answer.status_code not in (301, 302, 303) or "Location" not in answer.headers:
                    if answer.status_code in (307, 308):
                        raise Fail("request_failed")
                    self.page = Page(path, answer.status_code, answer.content.decode("utf-8", "replace"))
                    return
                path, pairs = urldefrag(urljoin(path, answer.headers["Location"]))[0], None
        except requests.RequestException as error:
            raise Fail("request_failed") from error
        raise Fail("request_failed")

    def follow(self, selector):
        target = self.page.element(selector)
        if target.name != "a":
            target = one([a for a in self.page.all(target, "a") if a.has_attr("href")])
        self.visit(urldefrag(urljoin(self.page.path, target.get("href", "")))[0])

    def submit(self, step):
        action, pairs = self.page.filled(step)
        self.visit(urldefrag(urljoin(self.page.path, action))[0], pairs)

    def expect(self, operation, value, records):
        page = self.page
        if operation == "expect_status":
            return page.status == value
        if operation in ("expect_text", "expect_absent"):
            element = page.element(value["target"])
            shown = page.value(element) if isinstance(element, list) or element.name in ("input", "select", "textarea") else text(element)
            return value["contains"] in shown if operation == "expect_text" else value["text"] not in shown
        if operation == "expect_field":
            return page.value(one(page.controls(value["label"], page.place(value.get("within")), buttons=False))) == value["value"]
        if operation == "expect_record":
            key = rules.record_expectation(value, records)
            saved = self.http.get(self.url + "/__test/state", timeout=20).json()["seed"]["extras"]
            found = [e["value"] for e in saved if e["person"] == self.person and e["key"] == key]
            if not found:
                raise Fail("record_not_found")
            return rules.encoded(found[0]) == rules.encoded(value["equals"])
        items = page.items(page.element(value["in"]))
        if operation == "expect_order":
            return len(items) == len(value["texts"]) and all(t in text(i) for t, i in zip(value["texts"], items))
        return {"exactly": len(items) == value.get("exactly"), "at_least": len(items) >= value.get("at_least", 0),
                "at_most": len(items) <= value.get("at_most", 0)}[next(k for k in ("exactly", "at_least", "at_most") if k in value)]

    def failure(self, scene, step, operation, reason, asked):
        shown = text(self.page.dom.body) if self.page else ""
        return {"version": 1, "scene": scene, "step": step, "operation": operation, "reason": reason,
                "observed": {"path": self.page.path if self.page else asked, "status": self.page.status if self.page else None,
                             "text": shown[:4096], "truncated": len(shown) > 4096}}


def run(check, url):
    """One entry per step: passed, failed (with its failure document) or not_reached."""
    records, results = rules.record_definitions(check["names"]), []
    for s, scene in enumerate(check["scenes"], 1):
        visitor, over = Visitor(url, scene["as"]), False
        for n, step in enumerate(scene["steps"], 1):
            (operation, value), = step.items()
            entry = {"scene": s, "step": n, "operation": operation, "result": "not_reached"}
            results.append(entry)
            if over:
                continue
            try:
                if operation == "open":
                    visitor.visit(value)
                elif operation in ("follow", "submit"):
                    getattr(visitor, operation)(value)
                elif not visitor.expect(operation, value, records):
                    raise Fail("expectation_failed")
                entry["result"] = "passed"
            except Fail as reason:
                asked = value if operation == "open" else "/"
                failure = visitor.failure(s, n, operation, str(reason), asked)
                rules.validate("failure", failure)
                entry.update(result="failed", failure=failure)
                over = not operation.startswith("expect_")
    return json.loads(json.dumps(results))
