"""What the pages of each wish say, for judge second. It gives no verdicts.
JUDGE=$PWD .../turn.sh build uv run --with playwright --with requests python -B look.py N >raw-NN.txt"""
import sys; from pathlib import Path; sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from live_app import TITLES, app, main

PUPILS = [f"pupil-{n}" for n in range(1, 7)]


def say(what, text=""):
    print(f"\n=== {what}\n{text}".rstrip(), flush=True)


def menu(page):
    return " | ".join(page.locator("nav a").all_inner_texts())


def show(a, who, path, width=1280, note=""):
    """The menu, the words of the page and where it stands."""
    page = a.open(who, path, width)
    say(f"{who} {path} {note} [menu: {menu(page)}]", main(page))
    return page


def order(page):
    """The cards of a list: id, deadline, status."""
    return "\n".join(f"{c.get_attribute('id')} | " + " | ".join(c.inner_text().split("\n")) for c in page.locator("main li.panel").all())


def task(seed, number, deadline, school_class="class-7a", title=None, by="teacher-1"):
    seed["assignments"].append({"id": number, "class": school_class, "title": title or f"Extra task {number}", "instructions": "Do it. Then rest.",
                                "deadline": deadline, "created_by": by, "created_at": "2026-12-10T09:00:00Z"})


def work(seed, assignment, pupil, at):
    seed["submissions"].append({"id": max(s["id"] for s in seed["submissions"]) + 1, "assignment": assignment, "pupil": pupil, "work": "Extra work.", "submitted_at": at})


def message(seed, number, to, pupil, at, text, sender="teacher-1"):
    seed["messages"].append({"id": number, "from": sender, "to": to, "about_pupil": pupil, "text": text, "sent_at": at})


def wish_1():
    with app(1) as a:
        for who in ("teacher-1", "teacher-2"):
            page = show(a, who, "/submissions")
            print("links to a pupil or a list:", [x.get_attribute("href") for x in page.locator("main a").all() if "assignment=" not in x.get_attribute("href")])
            show(a, who, "/missed-two")
        a.picture(a.open("teacher-1", "/submissions"), "submissions")
        a.picture(a.open("teacher-1", "/missed-two"), "missed-two")
        for number in (5, 6):
            a.hand_in("pupil-1", number)
        show(a, "teacher-1", "/missed-two", note="after Ana (missed 3 and 4) handed in 5 and 6, which are due later")
        a.hand_in("pupil-1", 3)
        print(main(a.open("teacher-1", "/submissions?assignment=3")))
        show(a, "teacher-1", "/missed-two", note="after Ana handed in 3 as well, late: only 4 is missed now")

    def later(seed):
        seed["now"] = "2026-12-28T12:00:00Z"
        for pupil in ("pupil-1", "pupil-3"):
            work(seed, 5, pupil, "2026-12-23T10:00:00Z")
        work(seed, 6, "pupil-3", "2026-12-23T10:00:00Z")
        work(seed, 6, "pupil-4", "2026-12-23T10:00:00Z")
        work(seed, 4, "pupil-3", "2026-12-20T10:00:00Z")
        work(seed, 3, "pupil-1", "2026-12-17T10:00:00Z")
        work(seed, 4, "pupil-1", "2026-12-20T10:00:00Z")
        task(seed, 9, "2026-12-26T16:00:00Z")
        work(seed, 9, "pupil-1", "2026-12-24T10:00:00Z")
        work(seed, 9, "pupil-3", "2026-12-24T10:00:00Z")
        work(seed, 9, "pupil-2", "2026-12-24T10:00:00Z")
    with app(1, change=later) as a:
        show(a, "teacher-1", "/missed-two", note="now 28 Dec, 5 and 6 have the same deadline: Dorian missed both and handed in 9; Nico missed 5 (24 Dec) and 9 (26 Dec), and handed in 6 (24 Dec)")

    def late_between(seed):
        seed["submissions"] = [s for s in seed["submissions"] if not (s["pupil"] == "pupil-3")]
        work(seed, 1, "pupil-3", "2026-12-14T10:00:00Z")
        work(seed, 3, "pupil-3", "2026-12-19T10:00:00Z")
    with app(1, change=late_between) as a:
        show(a, "teacher-1", "/missed-two", note="Élia missed 2 and 4 and handed in 3 late, between them")

    def nobody(seed):
        work(seed, 3, "pupil-1", "2026-12-17T10:00:00Z")
    with app(1, change=nobody) as a:
        show(a, "teacher-1", "/missed-two", note="Ana handed in 3 on time: nobody missed two in a row")


TEXTS = {"example": "Read p. 12 and 13. Write down five new words. Make a sentence with each word.",
         "one sentence": "Write one page about your summer.",
         "one sentence with p.": "Read p. 12 and 13.",
         "one sentence with no.": "Finish exercise no. 5 in your book.",
         "lines without full stops": "Read the chart\nDraw the line\nColour it",
         "a line above numbered lines": "Bring a ruler and a pencil.\n1. Choose a plant.\n2. Draw its leaves.",
         "a line below numbered lines": "1. Choose a plant.\n2. Draw its leaves.\nAsk me if you get stuck.",
         "two sentences in a numbered line": "1. Choose a plant. Draw it.\n2. Measure a leaf.",
         "question, code and quotes": "What is <b>bold</b>? Write \"O'Vale & Mără\" down! Stop.",
         "a date and a decimal": "Measure 2.5 cm of string. Bring it on 12.01.2027."}


def steps(page):
    if not page.locator("ol.steps").count():
        return "no list of steps"
    return "\n".join(f"[{'x' if li.locator('input').is_checked() else ' '}] {li.locator('p').inner_text()!r}" for li in page.locator("ol.steps > li").all())


def wish_2():
    with app(2) as a:
        for number in TITLES:
            who = "pupil-5" if number in (7, 8) else "pupil-1"
            page = a.open(who, f"/assignment?id={number}")
            say(f"{who} task {number}: {page.locator('h1').inner_text()!r}", "instructions: " + repr(page.locator("article .prose").inner_text()) + "\n" + steps(page))
        a.picture(a.open("pupil-1", "/assignment?id=5"), "task-5")
        a.picture(a.open("pupil-1", "/assignment?id=5", 390), "task-5-phone")
        for what, text in TEXTS.items():
            a.set_task(what, "2026-12-30T10:00", instructions=text)
            page = a.open("pupil-1", "/assignments")
            page.get_by_role("link", name=what, exact=True).click()
            say(f"a new task, {what}: {text!r}", "instructions: " + repr(page.locator("article .prose").inner_text()) + "\n" + steps(page))
        page = a.open("pupil-1", "/assignment?id=5")
        page.locator("#done-1").check()
        page.locator("#done-3").check()
        page.get_by_role("button", name="Save steps").click()
        say("Ana ticks 1 and 3 of task 5 and saves", f"{page.url.split('/', 3)[3]}\n{steps(page)}")
        say("Ana in a new browser", steps(a.open("pupil-1", "/assignment?id=5", 1100)))
        say("Dorian, the same task", steps(a.open("pupil-2", "/assignment?id=5")))
        say("Ana, task 6", steps(a.open("pupil-1", "/assignment?id=6")))
        page = a.open("pupil-1", "/assignment?id=5")
        page.locator("#done-1").uncheck()
        page.get_by_role("button", name="Save steps").click()
        say("Ana takes tick 1 away; in the other browser", steps(a.open("pupil-1", "/assignment?id=5", 1100)))
        page = a.open("pupil-1", "/assignment?id=5")
        for box in page.locator("ol.steps input").all():
            box.check()
        page.get_by_role("button", name="Save steps").click()
        say("Ana ticks every step", main(page))
        say("her list", order(a.open("pupil-1", "/assignments")))
        say("the teacher, task 5", main(a.open("teacher-1", "/submissions?assignment=5")))
        page = a.hand_in("pupil-1", 5)
        say("then she hands in", main(page))
        show(a, "teacher-1", "/assignment?id=1")
        show(a, "parent-1", "/assignment?id=1")


def wish_3():
    with app(3) as a:
        for who in ("parent-1", "parent-2"):
            show(a, who, "/this-week")
            show(a, who, "/messages", note="the own list")
        a.picture(a.open("parent-1", "/this-week"), "parent-1")
        say("the menu of the others", "\n".join(menu(a.open(who, "/")) for who in ("teacher-1", "pupil-1")))
        a.set_task("For 7b on Saturday", "2026-12-26T10:00", "7b")
        a.hand_in("pupil-1", 5)
        a.hand_in("pupil-1", 4)
        a.write("teacher-2", "pupil-5", "pupil-5", "New for Lina")
        show(a, "parent-1", "/this-week", note="after a task for 7b, Ana handed in 5 and (late) 4, a message for Lina")

    def edges(seed):
        for number, deadline, school_class in ((9, "2026-12-20T23:59:00Z", "class-7a"), (10, "2026-12-21T00:00:00Z", "class-7a"), (11, "2026-12-27T23:59:00Z", "class-7a"),
                                               (12, "2026-12-28T00:00:00Z", "class-7a"), (13, "2026-12-22T08:00:00Z", "class-7b")):
            task(seed, number, deadline, school_class, f"due {deadline} {school_class}")
        work(seed, 10, "pupil-1", "2026-12-20T10:00:00Z")
        work(seed, 13, "pupil-5", "2026-12-21T10:00:00Z")
        message(seed, 7, "parent-1", "pupil-1", "2026-12-20T23:59:59Z", "last Sunday")
        message(seed, 8, "parent-1", "pupil-5", "2026-12-21T00:00:00Z", "this Monday")
    with app(3, change=edges) as a:
        show(a, "parent-1", "/this-week", note="tasks and messages at the edges of the week")

    def empty(seed):
        seed["now"] = "2027-01-06T12:00:00Z"
    with app(3, change=empty) as a:
        for who in ("parent-1", "parent-2"):
            show(a, who, "/this-week", note="now 6 Jan 2027, nothing for anybody")


def wish_4():
    others = ("teacher-2", "parent-2")
    with app(4, plain=True) as plain:  # first this one, then the other: Playwright can't have two at a time
        without = {who: order(plain.open(who, "/assignments")) for who in PUPILS}
        same = [main(plain.open(who, "/assignments")) for who in others]
    with app(4) as a:
        for who in PUPILS:
            say(f"{who} /assignments", order(a.open(who, "/assignments")))
            say(f"{who}, the app without the wish", without[who])
        say("pupil-1 opens it again", order(a.open("pupil-1", "/assignments")))
        a.picture(a.open("pupil-1", "/assignments"), "pupil-1")
        say("teacher-2 and parent-2 see what they saw without the wish", str(same == [main(a.open(who, "/assignments")) for who in others]))
        a.hand_in("pupil-1", 3)
        a.hand_in("pupil-1", 5)
        say("pupil-1 after handing in 3 (late) and 5", order(a.open("pupil-1", "/assignments")))
        a.set_task("Set last, due first", "2026-12-23T18:00")
        say("pupil-1 after a new task for tonight", order(a.open("pupil-1", "/assignments")))
        say("pupil-1 with the class filter", order(a.open("pupil-1", "/assignments?class=class-7a")))


def wish_5():
    paths = ("/", "/assignments", "/messages")
    with app(5) as a:
        for who in PUPILS:
            for path in paths:
                show(a, who, path)
            for number in ((7, 8) if who in ("pupil-5", "pupil-6") else range(1, 7)):
                show(a, who, f"/assignment?id={number}")
        a.set_task("Far away, due 1 February 2027", "2027-02-01T08:30", instructions="Bring it on 1 Feb 2027. Not on 24 Dec 2026, 16:00 UTC.")
        a.set_task("Tonight", "2026-12-23T23:59")
        a.set_task("Just after midnight", "2026-12-24T00:00")
        a.write("teacher-1", "pupil-1", "pupil-1", "See you on 24 Dec 2026, 16:00 UTC.")
        page = a.hand_in("pupil-1", 3, "Done on 23 Dec 2026.")
        say("pupil-1 hands in 3 late", main(page))
        page = a.person("pupil-1")
        page.goto(a.url + "/assignment?id=5")
        say("pupil-1 /assignments", order(a.open("pupil-1", "/assignments")))
        page.get_by_role("link", name="Far away, due 1 February 2027").click()
        say("the far task", main(page))
        say("pupil-1 /messages", main(a.open("pupil-1", "/messages")))
        for who in ("teacher-1", "parent-1"):
            say(f"{who} still has dates", order(a.open(who, "/assignments")))
        a.picture(a.open("pupil-1", "/assignments"), "pupil-1")

    def tonight(seed):
        seed["now"] = "2026-12-23T23:30:00Z"
        task(seed, 9, "2026-12-24T06:00:00Z", title="Tomorrow morning")
        task(seed, 10, "2026-12-22T23:50:00Z", title="Twenty minutes less than a day ago")
        task(seed, 11, "2027-03-31T06:00:00Z", title="After the clocks change")
    with app(5, change=tonight) as a:
        say("now 23:30: pupil-1 /assignments", order(a.open("pupil-1", "/assignments")))
        say("home", main(a.open("pupil-1", "/")))


def form(page):
    return "\n".join(f"{x.get_attribute('name')} = {x.input_value()!r}" for x in page.locator("main form").first.locator("input:not([type=hidden]), select, textarea").all())


def handed(a, who="teacher-1"):
    return order(a.open(who, "/assignments"))


def wish_7():
    with app(7) as a:
        for who in ("teacher-1", "teacher-2"):
            show(a, who, "/new-assignment")
            page = show(a, who, "/old-tasks")
        before = handed(a)
        for number in TITLES:
            page = a.open("teacher-1", "/old-tasks")
            page.locator(f"#assignment-{number}").get_by_role("link", name="Use this task").click()
            say(f"start from task {number}: {main(page).split(chr(10))[3]}", form(page))
            if number == 5:
                print("the whole title:", page.get_by_label("Title", exact=True).input_value() == TITLES[5], len(TITLES[5]))
                a.picture(page, "from-5")
        say("nothing is saved so far", str(before == handed(a)))
        page = a.open("teacher-1", "/old-tasks")
        page.locator("#assignment-5").get_by_role("link", name="Use this task").click()
        page.get_by_label("Deadline", exact=True).fill("2027-01-20T10:00")
        page.get_by_role("button", name="Set assignment").click()
        say("task 5 again, unchanged but with a deadline", handed(a))
        page = a.open("teacher-1", "/old-tasks")
        page.locator("#assignment-1").get_by_role("link", name="Use this task").click()
        page.get_by_label("Class", exact=True).select_option(label="7b")
        page.get_by_label("Title", exact=True).fill("Observe the summer sky")
        page.get_by_label("Instructions", exact=True).fill("Name O'Vale's star & one more.")
        page.get_by_label("Deadline", exact=True).fill("2020-01-01T10:00")
        page.get_by_role("button", name="Set assignment").click()
        say("task 1 again, all changed, with a deadline that has passed", main(page) + "\n" + form(page))
        page.get_by_label("Deadline", exact=True).fill("2027-01-21T10:00")
        page.get_by_role("button", name="Set assignment").click()
        say("and with a good deadline", handed(a))
        page = a.open("teacher-1", "/old-tasks")
        page.locator("#assignment-1").get_by_role("link", name="Use this task").click()
        page.get_by_label("Deadline", exact=True).fill("2027-01-22T10:00")
        page.get_by_role("button", name="Set assignment").click()
        say("task 1 (with the late work) again", handed(a))
        for number in (1, 9, 10, 11):
            say(f"who handed in, {number}", main(a.open("teacher-1", f"/submissions?assignment={number}")))
        say("the empty form", form(a.open("teacher-1", "/new-assignment")))
        a.set_task("From an empty form", "2027-01-23T10:00")
        say("a task from the empty form", handed(a))


def wish_8():
    with app(8) as a:
        for who in ("teacher-1", "teacher-2"):
            page = show(a, who, "/submissions")
            print("links outside the list of tasks:", [x.get_attribute("href") for x in page.locator("main a").all() if "assignment=" not in x.get_attribute("href")])
            show(a, who, "/parents-evening")
        for who, pupils in (("teacher-1", PUPILS), ("teacher-2", PUPILS[4:])):
            for pupil in pupils:
                page = a.open(who, "/parents-evening")
                name = page.locator(f"#person-{pupil} th").inner_text()
                page.locator(f"#person-{pupil} a").click()
                say(f"{who}: {name}", main(page))
                names = [n for n in ("Ana", "Dorian", "Élia", "Nico", "Lina", "Sorin", "Vale", "Fenn", "Pell", "Vânt") if n in page.content().replace(name, "").replace(name.replace("'", "&#039;"), "")]
                print("other names on the whole page:", names, "| title:", page.title())
        a.picture(a.open("teacher-1", "/pupil?id=pupil-4"), "nico")
        a.picture(a.open("teacher-1", "/submissions"), "submissions")
        show(a, "teacher-2", "/pupil?id=pupil-1", note="not a pupil of theirs")
        a.hand_in("pupil-2", 3)
        a.hand_in("pupil-2", 5)
        show(a, "teacher-1", "/pupil?id=pupil-2", note="after Dorian handed in 3 (late) and 5 (before the deadline)")

    def edge(seed):
        seed["now"] = "2026-12-24T16:00:00Z"
    with app(8, change=edge) as a:
        show(a, "teacher-1", "/pupil?id=pupil-4", note="now is the deadline of 5 and 6")


def ids(page):
    return [x.get_attribute("id") for x in page.locator("main ol.messages > li").all()]


def put_away(page, number):
    page.locator(f"#message-{number}").get_by_role("button", name="Put away").click()


def wish_9():
    with app(9) as a:
        show(a, "parent-1", "/messages")
        page = a.open("parent-1", "/messages")
        put_away(page, 1)
        say("parent-1 puts the message with the web code away", f"{page.url.split('/', 3)[3]}\n{main(page)}")
        page = show(a, "parent-1", "/put-away-messages")
        print("buttons and links there:", page.locator("main button, main a").all_inner_texts())
        a.picture(page, "put-away")
        a.picture(a.open("parent-1", "/messages"), "messages")
        show(a, "parent-1", "/", note="home")
        say("in a new browser", f"{ids(a.open('parent-1', '/messages', 1100))} away {ids(a.open('parent-1', '/put-away-messages', 1100))}")
        a.write("teacher-1", "parent-2", "pupil-3", "First of two")
        a.write("teacher-1", "parent-2", "pupil-3", "Second of two")
        page = a.open("parent-2", "/messages")
        say("parent-2 with two new ones", str(ids(page)))
        put_away(page, 7)
        say("puts the first new one away", main(page))
        a.write("teacher-1", "parent-2", "pupil-3", "A third")
        say("and a new one comes", str(ids(a.open("parent-2", "/messages"))) + " away " + str(ids(a.open("parent-2", "/put-away-messages"))))
        for number in (3, 8, 9):
            put_away(a.open("parent-2", "/messages"), number)
        say("all put away", main(a.open("parent-2", "/messages")))
        a.write("teacher-1", "parent-2", "pupil-3", "After all were away")
        say("then a new one", str(ids(a.open("parent-2", "/messages"))))
        for who in ("teacher-1", "teacher-2", "pupil-1"):
            say(f"{who} still sees", main(a.open(who, "/messages")).split("New message")[0])


def new_task(page, a, title, deadline, school_class="7a", text="Line one.\nLine <b>two</b> & O'Vale."):
    page = a.open("teacher-1", "/new-assignment")
    page.get_by_label("Class", exact=True).select_option(label=school_class)
    page.get_by_label("Title", exact=True).fill(title)
    page.get_by_label("Instructions", exact=True).fill(text)
    page.get_by_label("Deadline", exact=True).fill(deadline)
    page.get_by_role("button", name="Set assignment", exact=True).click()
    return page


def where(page):
    return page.url.split("/", 3)[3] + "\n" + main(page)


def titles(a, who="teacher-1"):
    return "\n".join(f"{c.get_attribute('id')} | {c.locator('h2').inner_text()[:40]} | {c.locator('.record-meta').inner_text()!r}" for c in a.open(who, "/assignments").locator("main li.panel").all())


def wish_10():
    with app(10) as a:
        before = titles(a)
        page = new_task(None, a, "Third Mără's <i>", "2026-12-24T08:00")
        say("a third task for 7a on 24 Dec, at another time", where(page) + "\n" + form(page))
        a.picture(page, "warning")
        say("nothing is saved", str(titles(a) == before))
        page = new_task(None, a, "Third Mără's <i>", "2026-12-24T08:00")
        page.get_by_label("Deadline", exact=True).fill("2026-12-24T23:59")
        page.get_by_role("button", name="Set assignment", exact=True).click()
        say("still 24 Dec, 23:59", where(page))
        page.get_by_role("button", name="Set assignment anyway").click()
        say("anyway", page.url.split("/", 3)[3] + "\n" + titles(a))
        page = new_task(None, a, "Moved", "2026-12-24T08:00")
        page.get_by_label("Deadline", exact=True).fill("2026-12-28T08:00")
        page.get_by_role("button", name="Set assignment", exact=True).click()
        say("moved to 28 Dec, a free day", page.url.split("/", 3)[3] + "\n" + titles(a))
        page = new_task(None, a, "Moved to a taken day", "2026-12-24T08:00")
        page.get_by_label("Deadline", exact=True).fill("2026-12-28T00:00")
        page.get_by_role("button", name="Set assignment anyway").click()
        say("moved to 28 Dec, now taken, with the button for 24 Dec", where(page) + "\n" + form(page))
        page.get_by_role("button", name="Set assignment anyway").click()
        say("anyway", page.url.split("/", 3)[3] + "\n" + titles(a))
        page = new_task(None, a, "Free day", "2026-12-30T08:00")
        say("7a on a free day", page.url.split("/", 3)[3])
        page = new_task(None, a, "Other class", "2026-12-24T16:00", "7b")
        say("7b on 24 Dec, where 7b has nothing", page.url.split("/", 3)[3])
        page = new_task(None, a, "Mira for 7b on Toma's day", "2026-12-29T08:00", "7b")
        say("7b on 29 Dec, where only the other teacher set a task", where(page))
        say("at the end", titles(a))


if __name__ == "__main__":
    globals()[f"wish_{int(sys.argv[1])}"]()
