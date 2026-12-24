"""What the judge did with each wish: `python look.py 1`, and `python look.py others 1`. It prints what the pages say and decides nothing."""
import re
import sys

from app import TITLES, app, main


def show(what, text):
    print(f"--- {what}\n{text}\n")


def task(number, school_class, deadline, title, by="teacher-1"):
    return {"id": number, "class": school_class, "title": title, "instructions": "Do it.", "deadline": deadline, "created_by": by,
            "created_at": "2026-12-10T09:00:00Z"}


def order(text):
    """The numbers of the test school's tasks, in the order in which their titles stand there."""
    found = [(text.find(title[:40]), number) for number, title in TITLES.items() if title[:40] in text]
    return [number for _, number in sorted(found)]


def wish_1():
    with app(1) as a:
        show("submissions of teacher-1", a.text("teacher-1", "/submissions")[:300])
        page = a.open("teacher-1", "/missed-two")
        a.picture(page, "list")
        show("list of teacher-1", main(page))
        show("list of teacher-2", a.text("teacher-2", "/missed-two"))
        a.hand_in("pupil-1", 6)
        show("after Ana handed in task 6", a.text("teacher-1", "/missed-two"))
        a.hand_in("pupil-1", 3)
        a.hand_in("pupil-1", 4)
        page = a.open("teacher-1", "/missed-two")
        a.picture(page, "after-late-work")
        show("after Ana handed in 3 and 4 late, so that nobody has missed two in a row", main(page))
        print("status for a pupil:", a.person("pupil-1").goto(a.url + "/missed-two").status)

    def same_deadline(seed):
        seed["assignments"] += [task(n, "class-7b", "2026-12-20T16:00:00Z", f"Same day {n}") for n in (9, 10)]

    with app(1, change=same_deadline) as a:
        show("two missed tasks with the same deadline, class 7b", a.text("teacher-1", "/missed-two"))


def wish_2():
    with app(2) as a:
        a.set_task("Words", "2026-12-29T16:00", instructions="Read p. 12 and 13. Write down five new words. Make a sentence with each word.")
        a.set_task("One", "2026-12-29T17:00", instructions="Read the whole chapter about birds.")
        a.set_task("Lines", "2026-12-29T18:00", instructions="Read p. 3\nDraw it\nBring it on 24.12. at 8")
        for title in ("Words", "One", "Lines", "Read a weather chart", "Observe the winter sky"):
            page = a.open("pupil-2", "/assignments")
            page.get_by_role("link", name=title, exact=True).click()
            show(f"pupil-2, {title}", main(page))
        page = a.open("pupil-1", "/assignment?id=5")
        boxes = page.get_by_role("checkbox")
        print("boxes:", boxes.count(), "ticked:", [boxes.nth(i).is_checked() for i in range(boxes.count())])
        print("title in one piece:", page.locator("h1").inner_text() == TITLES[5])
        a.picture(page, "steps")

        def set_boxes(wanted):
            for i, on in enumerate(wanted):
                boxes.nth(i).set_checked(on)
            page.get_by_role("button", name="Save steps").click()
            print("after saving:", page.url.removeprefix(a.url), page.locator("h1").inner_text()[:40])
            page.goto(a.url + "/")
            page.goto(a.url + "/assignment?id=5")
            print("later:", [boxes.nth(i).is_checked() for i in range(boxes.count())])

        set_boxes([True, False, True, False, False, False])
        other = a.open("pupil-2", "/assignment?id=5").get_by_role("checkbox")
        print("pupil-2 sees:", [other.nth(i).is_checked() for i in range(other.count())])
        set_boxes([False, False, True, False, False, False])
        set_boxes([True] * 6)
        show("all ticked", main(page)[-400:])
        a.hand_in("pupil-1", 5)
        show("handed in", main(page)[-500:])
        show("the teacher", a.text("teacher-1", "/assignment?id=5")[-600:])


def wish_3():
    with app(3) as a:
        page = a.open("parent-1", "/this-week")
        a.picture(page, "two-children")
        show("parent-1, one of two children has no task", main(page))
        a.hand_in("pupil-1", 6)
        a.hand_in("pupil-1", 4)
        a.set_task("Last minute of Sunday", "2026-12-27T23:59", "7b")
        a.set_task("First minute of Monday", "2026-12-28T00:00", "7b")
        a.set_task("For both classes", "2026-12-24T16:00", "7b")
        a.write("teacher-1", "parent-1", "pupil-5", "New <b>message</b> to the parent")
        page = a.open("parent-1", "/this-week")
        a.picture(page, "after-more-tasks")
        show("parent-1, after Ana handed in 6 and, late, 4, and with tasks for the other child", main(page))
        a.hand_in("pupil-5", 8)
        show("parent-1, after a child handed in a task of next week", a.text("parent-1", "/this-week"))

    def quiet(seed):
        seed["assignments"] = [a for a in seed["assignments"] if a["deadline"] < "2026-12-21"]
        seed["submissions"] = [s for s in seed["submissions"] if s["assignment"] in (1, 2, 3, 7)]
        seed["messages"] = [m for m in seed["messages"] if m["sent_at"] < "2026-12-21"]

    with app(3, change=quiet) as a:
        show("parent-1, a week with nothing", a.text("parent-1", "/this-week"))
        show("parent-2, a week with nothing", a.text("parent-2", "/this-week"))


def wish_4():
    with app(4) as a:
        page = a.open("pupil-1", "/assignments")
        a.picture(page, "list")
        print("pupil-1:", order(main(page)), "again:", order(a.text("pupil-1", "/assignments")))
        print("pupil-4, task 1 handed in late:", order(a.text("pupil-4", "/assignments")))
        headings = [h.strip() for h in page.locator("main h1, main h2, main h3").all_inner_texts()]
        print("headings:", [h[:40] for h in headings])
        a.hand_in("pupil-1", 3)
        page = a.open("pupil-1", "/assignments")
        a.picture(page, "after-hand-in")
        text = main(page)
        print("after task 3:", order(text), "each once:", all(text.count(TITLES[n][:40]) == 1 for n in range(1, 7)))
        print("teacher-1:", order(a.text("teacher-1", "/assignments")), "parent-1:", order(a.text("parent-1", "/assignments")))


def wish_5():
    with app(5) as a:
        a.set_task("Far away", "2027-02-01T08:00")
        a.set_task("In the morning", "2026-12-24T08:00", instructions="Until 24 Dec 2026, 08:00 UTC, or 2026-12-24.")
        a.write("teacher-1", "pupil-1", "pupil-1", "See you on 24 Dec 2026!")
        for path in ("/", "/assignments", "/assignment?id=1", "/assignment?id=3", "/messages"):
            page = a.open("pupil-1", path)
            a.picture(page, "page-" + (path.strip("/").replace("?id=", "-") or "home"))
            show(f"pupil-1 {path}", main(page))
        page = a.open("pupil-1", "/assignments")
        page.get_by_role("link", name="In the morning").click()
        show("typed dates", main(page))
        page = a.open("pupil-1", "/assignment?id=6")
        page.get_by_label("Work", exact=True).fill("   ")
        page.get_by_role("button", name="Hand in", exact=True).click()
        show("a form with a mistake", main(page))
        show("the same for teacher-1", a.text("teacher-1", "/assignments")[:400])
        show("and for parent-1", a.text("parent-1", "/assignments")[:400])

    def tonight(seed):
        seed["now"] = "2026-12-23T23:30:00Z"
        seed["assignments"].append(task(9, "class-7a", "2026-12-24T00:10:00Z", "Just after midnight"))

    with app(5, change=tonight) as a:
        show("at 23:30", a.text("pupil-1", "/assignments"))


def form(page):
    values = {label: page.get_by_label(label, exact=True).input_value() for label in ("Title", "Instructions", "Deadline")}
    chosen = page.get_by_label("Class", exact=True).locator("option:checked").inner_text()
    return {"Class": chosen} | values


def wish_7():
    def long_one_is_old(seed):
        next(a for a in seed["assignments"] if a["id"] == 5)["deadline"] = "2026-12-20T16:00:00Z"

    with app(7) as a:
        show("the old tasks of teacher-1, untouched data", a.text("teacher-1", "/old-tasks"))
    with app(7, change=long_one_is_old) as a:
        show("the form of teacher-1", main(a.open("teacher-1", "/new-assignment")))
        page = a.open("teacher-1", "/old-tasks")
        a.picture(page, "old-tasks")
        show("the old tasks of teacher-1, with the very long title among them", main(page))
        show("the old tasks of teacher-2", a.text("teacher-2", "/old-tasks"))
        before = a.text("teacher-1", "/assignments").count("Deadline:")
        for title, kind in ((TITLES[5], "the very long title"), (TITLES[1], "the task with late work")):
            page = a.open("teacher-1", "/old-tasks")
            page.get_by_role("listitem").or_(page.get_by_role("row")).filter(has_text=title).get_by_role("link", name="Use this task").click()
            values = form(page)
            print(kind, page.url.removeprefix(a.url), values, "whole title:", values["Title"] == title)
        a.picture(page, "filled-form")
        page.get_by_label("Instructions", exact=True).fill("Changed text.")
        page.get_by_label("Deadline", exact=True).fill("2027-01-08T16:00")
        page.get_by_role("button", name="Set assignment").click()
        text = a.text("teacher-1", "/assignments")
        print("tasks before and after:", before, text.count("Deadline:"), "with this title:", text.count(TITLES[1]))
        show("the list", text[-300:])
        show("the old task", a.text("teacher-1", "/assignment?id=1"))
        show("the new task", a.text("teacher-1", "/assignment?id=9"))
        print("the empty form:", form(a.open("teacher-1", "/new-assignment")))


def wish_8():
    with app(8) as a:
        page = a.open("teacher-1", "/submissions")
        names = page.locator("tbody th")
        print("links on the names in Submissions:", names.locator("a").count(), "of", names.count())
        page = a.open("teacher-1", "/pupil-reports")
        a.picture(page, "pupils")
        show("the pupils of teacher-1", main(page))
        show("the pupils of teacher-2", a.text("teacher-2", "/pupil-reports"))
        for number, name in ((1, "Ana"), (2, "Dorian"), (3, "Élia"), (4, "Nico"), (5, "Lina")):
            page = a.open("teacher-1", f"/pupil-report?pupil=pupil-{number}")
            text = main(page)
            a.picture(page, f"report-{number}")
            others = [p for p in ("Ana", "Dorian", "Élia", "Nico", "Lina", "Sorin") if p != name and p in page.locator("body").inner_text()]
            show(f"the page of {name}, other pupils on it: {others}", text)
        a.hand_in("pupil-1", 3)
        a.hand_in("pupil-1", 6)
        show("Ana after she handed in task 3 late and task 6 on time", a.text("teacher-1", "/pupil-report?pupil=pupil-1"))


def wish_9():
    with app(9) as a:
        a.write("teacher-1", "parent-1", "pupil-1", "First: please sign the form.")
        a.write("teacher-1", "parent-1", "pupil-1", "Second: bring <b>warm</b> clothes.")
        page = a.open("parent-1", "/messages")
        a.picture(page, "before")
        show("parent-1", main(page))

        def put_away(text):
            page = a.open("parent-1", "/messages")
            page.get_by_role("listitem").filter(has_text=text).get_by_role("button", name="Put away").click()
            print(f"after putting away {text!r}:", page.url.removeprefix(a.url))

        put_away("First: please")
        put_away("Display this as text")
        page = a.open("parent-1", "/")
        page = a.open("parent-1", "/messages")
        a.picture(page, "after")
        show("later", main(page))
        links = [link.strip() for link in page.locator("body a").all_inner_texts()]
        buttons = [button.strip() for button in page.locator("body button").all_inner_texts()]
        print("every link:", links, "every button:", buttons)
        a.write("teacher-1", "parent-1", "pupil-1", "Third: a new one.")
        print("a new message shows up:", "Third: a new one." in a.text("parent-1", "/messages"))
        print("the writer still sees the first:", "First: please" in a.text("teacher-1", "/messages"))
        print("the child still sees the one with code:", "Display this as text" in a.text("pupil-1", "/messages"))
        show("the child's page", a.text("pupil-1", "/messages")[:400])


def wish_10():
    with app(10) as a:
        count = lambda: a.text("teacher-1", "/assignments").count("Deadline:")
        print("tasks:", count())
        page = a.set_task("Third on that day", "2026-12-24T09:30", instructions="Read p. 3.")
        a.picture(page, "warning")
        show("7a on 24 Dec, where two tasks are due", main(page))
        print("typed:", form(page), "tasks:", count())
        page = a.set_task("Third on that day", "2026-12-24T09:30", instructions="Read p. 3.")
        page.get_by_label("Deadline", exact=True).fill("2026-12-29T09:00")
        page.get_by_role("button", name="Set assignment", exact=True).click()
        print("another day without a task:", page.url.removeprefix(a.url), "tasks:", count())
        page = a.set_task("Fourth", "2026-12-24T10:00")
        page.get_by_label("Deadline", exact=True).fill("2026-12-29T23:00")
        page.get_by_role("button", name="Set assignment", exact=True).click()
        show("the new day has a task, too", main(page)[:500])
        page.get_by_role("button", name="Set assignment anyway").click()
        text = a.text("teacher-1", "/assignments")
        print("anyway:", page.url.removeprefix(a.url), "tasks:", count(), "with this title:", text.count("Fourth"))
        page = a.set_task("Fifth", "2026-12-24T10:00")
        page.get_by_label("Deadline", exact=True).fill("2026-12-29T22:00")
        page.get_by_role("button", name="Set assignment anyway").click()
        show("'anyway' with another day that has tasks, too", main(page)[:500])
        print("tasks:", count())
        page = a.set_task("Other class", "2026-12-24T10:00", "7b")
        print("7b on 24 Dec:", page.url.removeprefix(a.url), "tasks:", count())
        page = a.set_task("Same as teacher-2", "2026-12-29T10:00", "7b")
        show("7b on 29 Dec, where only teacher-2 has set one", main(page)[:500])


def others(number):
    """The pages of everybody whose role didn't ask, with the wish and without it. Forms get a new ID each time."""
    asks = {1: "teacher", 2: "pupil", 3: "parent", 4: "pupil", 5: "pupil", 7: "teacher", 8: "teacher", 9: "parent", 10: "teacher"}[number]
    pages = {"pupil-1": ("/", "/assignments", "/assignment?id=1", "/assignment?id=5", "/messages"),
             "parent-1": ("/", "/assignments", "/assignment?id=1", "/messages"),
             "teacher-1": ("/", "/assignments", "/assignment?id=1", "/submissions", "/new-assignment", "/messages")}
    seen = []
    for plain in (True, False):
        with app(number, plain=plain) as a:
            seen.append({(who, path): re.sub(r'name="_form_id" value="[^"]*"', "", a.open(who, path).content())
                         for who, paths in pages.items() for path in paths})
    changed = [place for place, text in seen[0].items() if seen[1][place] != text]
    own = [path for who, path in changed if who.startswith(asks)]
    rest = [place for place in seen[0] if not place[0].startswith(asks)]
    # The first number shows that the comparison sees a change where there is one.
    print(f"wish {number}: changed for the {asks}: {len(own)} of {len(seen[0]) - len(rest)} pages.",
          f"Changed for the others: {[place for place in changed if place in rest]} of {len(rest)}")


if __name__ == "__main__":
    if sys.argv[1] == "others":
        others(int(sys.argv[2]))
    else:
        globals()[f"wish_{sys.argv[1]}"]()
