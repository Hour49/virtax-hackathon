"""What the pages of each version say, for judge "first": python look.py N. It gives no verdict."""
import re
import sys; from pathlib import Path; sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from playwright.sync_api import Error
from live_app import TITLES, app, main

LONG = TITLES[5]
TEACHERS, PUPILS, PARENTS = ["teacher-1", "teacher-2"], [f"pupil-{n}" for n in range(1, 7)], ["parent-1", "parent-2"]


def case(text):
    print(f"\n================ {text}")


def ready(a, *people, width=1280):
    """Opens the browser windows. Another container's network can come or go meanwhile, so it tries again, as App.open does."""
    for who in people:
        for turn in range(5):
            try:
                a.person(who, width)
                break
            except Error as error:
                if "ERR_NETWORK_CHANGED" not in str(error) or turn == 4:
                    raise


def said(page):
    """The text of the page. The very long title is shortened only if it stands there to the last letter."""
    return main(page).replace(LONG, "<THE VERY LONG TITLE, WHOLE>")


def show(page, who=""):
    print(f"\n--- {who} {re.sub(r'^https?://[^/]*', '', page.url)}")
    print(said(page))
    for box in page.locator("main input:not([type=hidden]), main select, main textarea").all():
        kind = box.get_attribute("type")
        value = ("ticked" if box.is_checked() else "open") if kind == "checkbox" else repr(box.input_value()).replace(LONG, "<THE VERY LONG TITLE, WHOLE>")
        print(f"    field {box.get_attribute('name')}: {value}")
    return page


def see(a, who, path):
    return show(a.open(who, path), who)


def menu(a, who):
    print(f"menu of {who}:", [line for line in a.open(who, "/").locator("nav").inner_text().split("\n") if line])


def later(a, who, path):
    """The same person signs in again in a new window."""
    a.people.pop((who, 1280))
    ready(a, who)
    print("\n(a new window, signed in again)")
    return see(a, who, path)


def task(seed, number, deadline, title, school_class="class-7a", by="teacher-1", text="Do it. Then check it."):
    seed["assignments"].append({"id": number, "class": school_class, "title": title, "instructions": text, "deadline": deadline,
                                "created_by": by, "created_at": "2026-11-02T09:00:00Z"})


def work(seed, assignment, pupil, at):
    seed["submissions"].append({"id": max((s["id"] for s in seed["submissions"]), default=0) + 1, "assignment": assignment, "pupil": pupil, "work": "Work.", "submitted_at": at})


def message(seed, text, at, sender="teacher-1", to="parent-1", about="pupil-1"):
    seed["messages"].append({"id": max((m["id"] for m in seed["messages"]), default=0) + 1, "from": sender, "to": to, "about_pupil": about, "text": text, "sent_at": at})


def tasks_now(a, who="teacher-1", width=1280):
    """Every task as the app without help lists it, and how much was handed in."""
    print("\n--- all tasks,", who)
    for card in a.open(who, "/assignments", width).locator("main .assignment-list > li").all():
        print("   ", " | ".join(card.inner_text().replace(LONG, "<THE VERY LONG TITLE, WHOLE>").split("\n")))


def wish_1():
    with app(1) as a:
        ready(a, *TEACHERS, "pupil-1")
        case("the test school as it is")
        for who in TEACHERS:
            menu(a, who)
            see(a, who, "/submissions")
            see(a, who, "/missed-two")
        case("Ana, who missed 3 and 4, hands in other work: task 5")
        a.hand_in("pupil-1", 5)
        see(a, "teacher-1", "/missed-two")
        case("Ana hands in task 4 late: she has missed only task 3 now, so nobody missed two")
        a.hand_in("pupil-1", 4)
        see(a, "teacher-1", "/submissions?assignment=4")
        see(a, "teacher-1", "/missed-two")

    def same(seed):
        task(seed, 9, "2026-12-21T16:00:00Z", "Same deadline as task 4")
        for pupil in ("pupil-1", "pupil-2", "pupil-4"):
            work(seed, 9, pupil, "2026-12-21T15:00:00Z")
        task(seed, 10, "2026-12-19T16:00:00Z", "7b one", "class-7b", "teacher-2")
        task(seed, 11, "2026-12-20T16:00:00Z", "7b two", "class-7b", "teacher-2")
        work(seed, 10, "pupil-6", "2026-12-22T15:00:00Z")
        work(seed, 11, "pupil-6", "2026-12-22T15:00:00Z")
    with app(1, change=same) as a:
        ready(a, *TEACHERS)
        case("Elia missed 4 and 9 with the same deadline. In 7b Lina missed 10 and 11, Sorin handed in both late")
        for who in TEACHERS:
            see(a, who, "/missed-two")

    def late_between(seed):
        next(s for s in seed["submissions"] if (s["assignment"], s["pupil"]) == (2, "pupil-2"))["submitted_at"] = "2026-12-17T15:00:00Z"
    with app(1, change=late_between) as a:
        ready(a, "teacher-1")
        case("Dorian missed 1 and 3. In between he handed in 2, late")
        see(a, "teacher-1", "/missed-two")

    def three(seed):
        for number in (9, 10, 11):
            task(seed, number, "2026-12-19T16:00:00Z", f"Three at once, {number}")
            for pupil in ("pupil-1", "pupil-2", "pupil-3", "pupil-4"):
                if pupil != "pupil-4" or number == 10:
                    work(seed, number, pupil, "2026-12-19T15:00:00Z")
    with app(1, change=three) as a:
        ready(a, "teacher-1")
        case("three tasks with one deadline: Nico missed 9 and 11 and handed in 10. Ana handed in all three, between her 3 and 4")
        see(a, "teacher-1", "/missed-two")


STEPS = {
    "The example": "Read p. 12 and 13. Write down five new words. Make a sentence with each word.",
    "One sentence": "Write one thing you learned today.",
    "One sentence with a page": "Read p. 12 and 13.",
    "Lines without full stops": "Read the story\nDraw the fox\nColour it",
    "Lines with two sentences": "Read the story. Draw the fox.\nColour it.",
    "A line before the numbers": "You need a ruler and a pencil.\n1. Draw a line.\n2. Measure it.",
    "A line after the numbers": "1. Draw a line.\n2. Measure it.\nBring your drawing on Monday.",
    "Numbers with two sentences": "1. Draw a line. Use a ruler.\n2. Measure it.",
    "Questions and web code": "What's \"3.5\" in <b>words</b>? Write it down! Ask Dorian O'Vale.",
    "Same step twice": "Draw a leaf. Draw a leaf. Colour one.",
}


def wish_2():
    with app(2) as a:
        ready(a, "teacher-1", *PUPILS)
        for who, numbers in (("pupil-1", range(1, 7)), ("pupil-5", (7, 8))):
            case(f"the tasks of the test school, {who}")
            for number in numbers:
                see(a, who, f"/assignment?id={number}")
        case("one ticks the first step of task 5, the other has the same task")
        page = a.open("pupil-1", "/assignment?id=5")
        page.locator("input[type=checkbox]").nth(0).check()
        page.get_by_role("button", name="Save steps").click()
        show(page, "pupil-1")
        print("boxes of pupil-2:", ticks(a.open("pupil-2", "/assignment?id=5")))
        print("boxes of pupil-1 in task 6:", ticks(a.open("pupil-1", "/assignment?id=6")))
        page = later(a, "pupil-1", "/assignment?id=5")
        case("the tick is taken away, then the third one is set")
        page.locator("input[type=checkbox]").nth(0).uncheck()
        page.get_by_role("button", name="Save steps").click()
        print("boxes of pupil-1:", ticks(a.open("pupil-1", "/assignment?id=5")))
        page.locator("input[type=checkbox]").nth(2).check()
        page.get_by_role("button", name="Save steps").click()
        print("boxes of pupil-1:", ticks(a.open("pupil-1", "/assignment?id=5")))
        case("all steps ticked, with work typed but not handed in; then the work is handed in")
        for box in page.locator("input[type=checkbox]").all():
            box.check()
        page.get_by_label("Work", exact=True).fill("Typed before the steps were saved.")
        page.get_by_role("button", name="Save steps").click()
        show(page, "pupil-1")
        see(a, "teacher-1", "/submissions?assignment=5")
        a.hand_in("pupil-1", 5, "My notebook.")
        see(a, "pupil-1", "/assignment?id=5")
        see(a, "teacher-1", "/submissions?assignment=5")
        a.picture(a.open("pupil-1", "/assignment?id=5"), "steps")
        case("tasks that a teacher sets in the app")
        for title, text in STEPS.items():
            a.set_task(title, "2026-12-30T16:00", instructions=text)
        for number, text in enumerate(STEPS.values(), 9):
            page = a.open("pupil-2", f"/assignment?id={number}")
            print(f"\n{page.locator('h1').inner_text()}: {text!r}\n    text on the page: {page.locator('article .prose').inner_text()!r}")
            print("    steps:", page.locator(".steps li .prose").all_inner_texts() or "no list, " + str(page.locator("input[type=checkbox]").count()) + " boxes")


def ticks(page):
    return [box.is_checked() for box in page.locator("input[type=checkbox]").all()]


def wish_3():
    with app(3) as a:
        ready(a, *TEACHERS, *PARENTS, "pupil-1")
        for who in PARENTS:
            case(f"the test school as it is, {who}")
            menu(a, who)
            see(a, who, "/messages")
            see(a, who, "/this-week")
            print("names of children on the page:", [name for name in ("Ana Mără", "Lina Mără", "Élia Vânt") if name in main(a.open(who, "/this-week"))])
        a.picture(a.open("parent-1", "/this-week"), "parent-1")
        case("Ana hands in 4 late and 6 on time. Lina gets a task for this week")
        a.hand_in("pupil-1", 4)
        a.hand_in("pupil-1", 6)
        a.set_task("A task for Lina", "2026-12-24T10:00", "7b", who="teacher-2")
        see(a, "parent-1", "/this-week")

    def edges(seed):
        for number, deadline in enumerate(("2026-12-20T23:59:59Z", "2026-12-21T00:00:00Z", "2026-12-27T23:59:59Z", "2026-12-28T00:00:00Z"), 9):
            task(seed, number, deadline, f"Edge {deadline}")
            message(seed, f"Edge {deadline}", deadline if deadline < seed["now"] else "2026-12-23T11:00:00Z")
        work(seed, 9, "pupil-1", "2026-12-20T15:00:00Z")
        work(seed, 10, "pupil-1", "2026-12-20T15:00:00Z")
        seed["classes"][0]["pupils"].append("pupil-5")
        seed["classes"][1]["pupils"].remove("pupil-5")
        seed["submissions"] = [s for s in seed["submissions"] if s["pupil"] != "pupil-5"]
        seed["messages"] = [m for m in seed["messages"] if m["about_pupil"] != "pupil-5"]
    with app(3, change=edges) as a:
        ready(a, "parent-1")
        case("the edges of the week, one task of Monday handed in on time, and both children in 7a")
        see(a, "parent-1", "/this-week")

    def nothing(seed):
        seed["assignments"] = [t for t in seed["assignments"] if not "2026-12-21" <= t["deadline"][:10] <= "2026-12-27"]
        seed["submissions"] = [s for s in seed["submissions"] if s["assignment"] in {t["id"] for t in seed["assignments"]}]
        seed["messages"] = [m for m in seed["messages"] if m["sent_at"] < "2026-12-21"]
    with app(3, change=nothing) as a:
        ready(a, *PARENTS)
        case("no task and no message this week for anybody")
        for who in PARENTS:
            see(a, who, "/this-week")


def wish_4():
    with app(4) as a:
        ready(a, *PUPILS)
        case("the lists of the test school")
        for who in PUPILS:
            tasks_now(a, who)
        see(a, "pupil-1", "/assignments")
        a.picture(a.open("pupil-1", "/assignments"), "pupil-1")
        case("the list again, three times")
        for _ in range(3):
            print([link.get_attribute("href") for link in a.open("pupil-1", "/assignments").locator("main h2 a").all()])
        print("the list of one class:", [link.get_attribute("href") for link in a.open("pupil-1", "/assignments?class=class-7a").locator("main h2 a").all()])
        case("Ana hands in 3, then everything")
        a.hand_in("pupil-1", 3)
        tasks_now(a, "pupil-1")
        for number in (4, 5, 6):
            a.hand_in("pupil-1", number)
        tasks_now(a, "pupil-1")


DATE = re.compile(r"\d{1,2} (?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\w*|\d{4}-\d\d-\d\d|202\d|\d+/\d+/\d+")


def dates(a, who, paths):
    for path in paths:
        html = a.open(who, path).content()
        print(f"{who} {path}: dates in the page {DATE.findall(html)}; times", re.findall(r"[^<>]*\d\d:\d\d UTC[^<>]*", html))


def wish_5():
    with app(5) as a:
        ready(a, "teacher-1", *PUPILS)
        case("every page of every pupil: what looks like a date, and each time with the words before it")
        for who in PUPILS:
            numbers = range(1, 7) if who < "pupil-5" else (7, 8)
            dates(a, who, ["/", "/assignments", *(f"/assignment?id={n}" for n in numbers), "/messages"])
        see(a, "pupil-1", "/assignments")
        case("a date that people typed, a task in 40 days, a task today; work handed in now")
        a.set_task("Due on 2 Feb 2027", "2027-02-01T08:15", instructions="Bring it on 2 February 2027.")
        a.set_task("Later today", "2026-12-23T23:59")
        a.write("teacher-1", "pupil-1", "pupil-1", "See you on 24 Dec 2026, 16:00 UTC.")
        see(a, "pupil-1", "/assignment?id=9")
        a.hand_in("pupil-1", 3, "I did it on 23 Dec 2026.")
        see(a, "pupil-1", "/assignment?id=3")
        see(a, "pupil-1", "/messages")
        tasks_now(a, "pupil-1")
        case("the page after a mistake: work of spaces only")
        show(a.hand_in("pupil-1", 4, "   "), "pupil-1")

    def tonight(seed):
        seed["now"] = "2026-12-23T23:30:00Z"
        for number, deadline in enumerate(("2026-12-22T23:59:00Z", "2026-12-23T00:00:00Z", "2026-12-24T00:10:00Z", "2026-12-25T00:00:00Z", "2027-02-01T00:00:00Z", "2026-11-13T23:59:00Z"), 9):
            task(seed, number, deadline, f"Edge {number}")
    with app(5, change=tonight) as a:
        ready(a, "pupil-1")
        case("late in the evening of 23 December, 23:30. 9: 22 Dec 23:59, 10: 23 Dec 00:00, 11: 24 Dec 00:10, 12: 25 Dec 00:00, 13: 1 Feb 00:00, 14: 13 Nov 23:59")
        tasks_now(a, "pupil-1")


def wish_7():
    with app(7) as a:
        ready(a, *TEACHERS, "pupil-1")
        for who in TEACHERS:
            case(f"the pages of {who}")
            menu(a, who)
            see(a, who, "/new-assignment")
            see(a, who, "/old-tasks")
        case("each old task in the form")
        for who, numbers in (("teacher-1", range(1, 9)), ("teacher-2", (7, 8))):
            for number in numbers:
                page = a.open(who, "/old-tasks")
                page.locator(f'#assignment-{number}').get_by_role("link", name="Use this task").click()
                print(f"{who} {page.url.split('/')[-1]}:", {key: page.locator(f"#{key}").input_value().replace(LONG, "<THE VERY LONG TITLE, WHOLE>") for key in ("class", "title", "instructions", "deadline")})
        case("the task with the late work again, with everything changed; nothing is saved before the button")
        page = a.open("teacher-1", "/old-tasks")
        page.locator("#assignment-1").get_by_role("link", name="Use this task").click()
        show(page, "teacher-1")
        tasks_now(a)
        page = a.open("teacher-1", "/new-assignment?from=1")
        page.get_by_label("Deadline", exact=True).fill("2027-01-08T16:00")
        page.get_by_role("button", name="Set assignment").click()
        tasks_now(a)
        for number in (1, 9):
            see(a, "teacher-1", f"/submissions?assignment={number}")
        see(a, "pupil-1", "/assignment?id=9")
        page = a.open("teacher-1", "/new-assignment?from=5")
        page.get_by_label("Class", exact=True).select_option(label="7b")
        page.get_by_label("Title", exact=True).fill("Another title")
        page.get_by_label("Instructions", exact=True).fill("Other text.")
        page.get_by_label("Deadline", exact=True).fill("2026-12-01T16:00")
        page.get_by_role("button", name="Set assignment").click()
        print("\n(a deadline in the past, then a good one)")
        show(page, "teacher-1")
        page.get_by_label("Deadline", exact=True).fill("2027-01-09T16:00")
        page.get_by_role("button", name="Set assignment").click()
        tasks_now(a)
        see(a, "teacher-1", "/assignment?id=5")
        see(a, "teacher-1", "/assignment?id=10")
        case("the empty form still works")
        see(a, "teacher-1", "/new-assignment")
        a.set_task("Typed by hand", "2027-01-10T16:00")
        a.set_task("O'Vale & <b>\"ț\"</b>", "2027-01-11T16:00", instructions="One\n\n  Two <i>\nțară")
        tasks_now(a)
        see(a, "teacher-1", "/new-assignment?from=12")


def about(a, who, pupil):
    page = see(a, who, f"/pupil?id={pupil}")
    names = [p for p in ("Ana Mără", "Dorian O'Vale", "Élia Vânt", "Nico Fenn", "Lina Mără", "Sorin Pell") if p in page.locator("html").inner_text() or p in page.title()]
    print("    pupils named anywhere on the page:", names)


def wish_8():
    with app(8) as a:
        ready(a, *TEACHERS, "pupil-1", "pupil-5")
        case("the page where a teacher sees who handed in, and the way to a pupil")
        for who in TEACHERS:
            menu(a, who)
            page = see(a, who, "/submissions")
            print("    links in the table:", page.locator("main table a").count())
            see(a, who, "/parents-evening")
        case("a page for each pupil")
        for pupil in PUPILS:
            about(a, "teacher-1", pupil)
        for pupil in PUPILS[4:]:
            about(a, "teacher-2", pupil)
        a.picture(a.open("teacher-1", "/pupil?id=pupil-4"), "pupil-4")
        case("Ana hands in 5 on time and 3 late")
        a.hand_in("pupil-1", 5)
        a.hand_in("pupil-1", 3)
        about(a, "teacher-1", "pupil-1")

    def edges(seed):
        task(seed, 9, seed["now"], "Due right now")
        task(seed, 10, "2026-12-23T11:59:59Z", "Due a second ago")
        next(w for w in seed["submissions"] if (w["assignment"], w["pupil"]) == (2, "pupil-1"))["submitted_at"] = "2026-12-16T16:00:00Z"
    with app(8, change=edges) as a:
        ready(a, *TEACHERS)
        case("Ana handed in 2 exactly at its deadline; a task due right now and one due a second ago")
        about(a, "teacher-1", "pupil-1")


def put_away(a, who, number):
    page = a.open(who, "/messages")
    page.locator(f"#message-{number}").get_by_role("button", name="Put away").click()
    return page


def wish_9():
    with app(9) as a:
        ready(a, *TEACHERS, *PARENTS, "pupil-1")
        case("the test school as it is")
        for who in PARENTS:
            menu(a, who)
            see(a, who, "/messages")
            see(a, who, "/put-away-messages")
        case("teacher-1 writes two messages to parent-1, who puts the first one (7) away")
        a.write("teacher-1", "parent-1", "pupil-1", "First: please sign the letter.")
        a.write("teacher-1", "parent-1", "pupil-1", "Second: bring warm shoes.")
        show(put_away(a, "parent-1", 7), "parent-1")
        page = see(a, "parent-1", "/put-away-messages")
        print("    buttons:", page.locator("main button").all_inner_texts(), "links:", page.locator("main a").all_inner_texts())
        a.picture(page, "put-away")
        case("the message with web code (1) is put away too")
        show(put_away(a, "parent-1", 1), "parent-1")
        page = see(a, "parent-1", "/put-away-messages")
        print("    buttons:", page.locator("main button").all_inner_texts(), "links:", page.locator("main a").all_inner_texts())
        print("    ways back on the list of messages:", page.goto(a.url + "/messages") and page.locator("main a").all_inner_texts())
        case("later, with a new message after that")
        a.write("teacher-2", "parent-1", "pupil-5", "Third: a new one.")
        later(a, "parent-1", "/messages")
        see(a, "parent-1", "/put-away-messages")
        see(a, "parent-1", "/")
        case("who wrote it, who got it, and the other parent")
        for who in ("teacher-1", "teacher-2", "pupil-1", "parent-2"):
            see(a, who, "/messages")
        case("everything is put away")
        show(put_away(a, "parent-2", 3), "parent-2")
        see(a, "parent-2", "/put-away-messages")
        see(a, "teacher-1", "/messages")


def fill(a, title, deadline, school_class="7a", text="Do it.", who="teacher-1"):
    return show(a.set_task(title, deadline, school_class, text, who), who)


def press(page, name, who="teacher-1", **changed):
    for label, value in changed.items():
        page.get_by_label(label, exact=True).fill(value)
    page.get_by_role("button", name=name, exact=True).click()
    print(f"\n(pressed {name!r} with {changed})")
    return show(page, who)


def wish_10():
    with app(10) as a:
        ready(a, *TEACHERS, "pupil-1")
        ready(a, "teacher-1", width=1000)
        case("a third task for 7a on 24 December, at another time")
        typed = "What's \"this\"? <b>Read</b>\n\n  țară"
        page = fill(a, "O'Vale's <i>third</i> \"task\"", "2026-12-24T08:00", text=typed)
        print("    links in the warning:", page.locator("#same-day a").all_inner_texts())
        a.picture(page, "warning")
        tasks_now(a)
        case("another day that is taken too, with 'anyway' and with the normal button; then anyway")
        a.set_task("Something on the 28th", "2026-12-28T09:00")
        page = fill(a, "O'Vale's <i>third</i> \"task\"", "2026-12-24T08:00", text=typed)
        press(page, "Set assignment anyway", Deadline="2026-12-28T23:59")
        press(page, "Set assignment", Deadline="2026-12-28T00:00")
        print("\n(another window, before 'anyway')")
        tasks_now(a, "teacher-1", 1000)
        press(page, "Set assignment anyway")
        tasks_now(a)
        see(a, "teacher-1", "/assignment?id=10")
        case("a warning, then a free day")
        page = fill(a, "To a free day", "2026-12-24T16:00")
        press(page, "Set assignment", Deadline="2026-12-31T16:00")
        tasks_now(a)
        case("no warning: the other class on the 24th, the day before and the day after")
        fill(a, "7b on the 24th", "2026-12-24T16:00", "7b")
        fill(a, "Last minute of the 23rd", "2026-12-23T23:59")
        fill(a, "First minute of the 25th", "2026-12-25T00:00")
        tasks_now(a)
        case("7b on the 29th: teacher-2 set the class a task for that day, teacher-1 did not")
        fill(a, "By teacher-1", "2026-12-29T10:00", "7b")
        fill(a, "By teacher-2", "2026-12-29T10:00", "7b", who="teacher-2")
        case("a mistake first: no title but spaces, on a taken day; then a title")
        page = fill(a, "   ", "2026-12-24T09:00")
        page = press(page, "Set assignment", Title="Now with a title")
        press(page, "Set assignment anyway")
        tasks_now(a)


if __name__ == "__main__":
    sys.stdout.reconfigure(line_buffering=True)
    globals()[f"wish_{int(sys.argv[1])}"]()
