"""What we do in each version, line by line of 'Done when'. It only writes down what is there; it judges nothing."""
import re

DATE = re.compile(r'\d{1,2} (?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]* \d{4}|\d{4}-\d{2}-\d{2}')
LATER = '2026-12-25T09:00:00Z'  # tasks 5 and 6 are over


def show(say, title, page, only=None):
    say('\n--', title, '| status', getattr(page, 'first', page.status), '| went to', getattr(page, 'sent_to', '-'))
    for line in page.lines():
        if only is None or re.search(only, line): say('   ', line)


def clock(value):
    def change(seed): seed['now'] = value
    return change


def task(seed, number, **values):
    row = next(a for a in seed['assignments'] if a['id'] == number)
    row.update(values)


def new_task(seed, title, deadline, instructions='Do it.', class_='class-7a', by='teacher-1', at='2026-12-10T09:00:00Z'):
    number = max(a['id'] for a in seed['assignments']) + 1
    seed['assignments'].append({'id': number, 'class': class_, 'title': title, 'instructions': instructions, 'deadline': deadline, 'created_by': by, 'created_at': at})
    return number


def hand(seed, assignment, pupil, at):
    seed['submissions'].append({'id': max(s['id'] for s in seed['submissions']) + 1, 'assignment': assignment, 'pupil': pupil, 'work': 'Work.', 'submitted_at': at})


def drop(seed, assignment, pupil):
    seed['submissions'] = [s for s in seed['submissions'] if (s['assignment'], s['pupil']) != (assignment, pupil)]


def named(links, text): return [link for link in links if text.lower() in link[0].lower()]


def wish_01(school, say):
    school.reset()
    mira = school.sign_in('teacher-1')
    page = mira.open('/submissions')
    show(say, 'line 1: the page where Mira sees who handed in', page)
    say('menu:', page.menu())
    show(say, 'line 1: the new page', mira.open('/missed-two'))
    show(say, 'line 5: Toma, whose class 7b has nobody', school.sign_in('teacher-2').open('/missed-two'))

    def late_then_missed(seed): drop(seed, 2, 'pupil-4')
    school.reset(late_then_missed)
    show(say, 'line 2: Nico was LATE with task 1 and missed task 2. Only one is missed', school.sign_in('teacher-1').open('/missed-two'))

    def late_between(seed):
        drop(seed, 1, 'pupil-3'); drop(seed, 2, 'pupil-3'); drop(seed, 3, 'pupil-3')
        hand(seed, 2, 'pupil-3', '2026-12-17T09:00:00Z')
    school.reset(late_between)
    show(say, 'line 2: Élia missed 1, handed in 2 late, missed 3 and 4. In a row are only 3 and 4', school.sign_in('teacher-1').open('/missed-two'))

    def same_deadline(seed):
        seed['now'] = LATER
        hand(seed, 6, 'pupil-4', '2026-12-24T10:00:00Z')
        for number in (5, 6): hand(seed, number, 'pupil-3', '2026-12-24T10:00:00Z')
        for number in (5, 6): hand(seed, number, 'pupil-1', '2026-12-24T10:00:00Z')
    school.reset(same_deadline)
    show(say, 'lines 2 and 4: 25 December. Dorian missed 1, 3, 5 and 6 (5 and 6 have one deadline), handed in 2 and 4. '
         'Ana missed 3 and 4 and handed in 5 and 6 since', school.sign_in('teacher-1').open('/missed-two'))

    def handed_in_beside(seed):
        seed['now'] = LATER
        drop(seed, 4, 'pupil-3')
        third = new_task(seed, 'The third with that deadline', '2026-12-24T16:00:00Z')
        hand(seed, 5, 'pupil-3', '2026-12-24T10:00:00Z')
        hand(seed, third, 'pupil-3', '2026-12-24T10:00:00Z')
    school.reset(handed_in_beside)
    show(say, 'line 2: Élia missed 4 (21 December) and 6 (24 December) and handed in 5, due together with 6 and so not before it. '
         '4 and 6 are in a row', school.sign_in('teacher-1').open('/missed-two'))
    school.reset()
    ana = school.sign_in('pupil-1')
    ana.press(ana.open('/assignment?id=5').forms()[-1], {'work': 'My notebook.'}, 'Hand in')
    show(say, 'line 4: Ana has handed in task 5 in the app since then', school.sign_in('teacher-1').open('/missed-two'))


def wish_02(school, say):
    def texts(seed):
        for title, text in (
                ('The example', 'Read p. 12 and 13. Write down five new words. Make a sentence with each word.'),
                ('One sentence', 'Read the text about the moon.'),
                ('One sentence with a page', 'Read p. 12 and 13.'),
                ('Two sentences', 'Read the text. Write down five words.'),
                ('Lines', 'Read the text\nWrite down five words\nmake a sentence with each'),
                ('Intro and list', 'You need a ruler. Do this:\n1. Draw a leaf.\n2. Measure it. Write down the number.\nWell done!'),
                ('Other marks', 'What do you see? Draw it! "Why?" is a question. e.g. a bird, a tree. iPads stay in the bag.')):
            new_task(seed, title, '2026-12-30T16:00:00Z', text)
    school.reset(texts)
    ana, dorian = school.sign_in('pupil-1'), school.sign_in('pupil-2')
    for number in range(9, 16):
        show(say, 'lines 1 and 2: task ' + str(number), ana.open('/assignment?id=' + str(number)))
    for number in (1, 5, 6):
        show(say, 'lines 1 and 2: task ' + str(number) + ' of the test data', ana.open('/assignment?id=' + str(number)))
    page = ana.open('/assignment?id=5')
    steps = page.forms()[0]
    say('the first form:', steps)
    after = ana.press(steps, {'step-1': '1', 'step-3': '1'}, 'Save steps')
    show(say, 'line 3: steps 1 and 3 are ticked and saved', after, r'\[|Hand in|Work from|Please')
    show(say, 'line 3: she comes back in a new session', school.sign_in('pupil-1').open('/assignment?id=5'), r'\[')
    show(say, 'Dorian looks at the same task', dorian.open('/assignment?id=5'), r'\[')
    page = ana.open('/assignment?id=5')
    ana.press(page.forms()[0], {'step-1': None}, 'Save steps')
    show(say, 'line 3: step 1 is taken away again', ana.open('/assignment?id=5'), r'\[')
    before = len(school.data()['submissions'])
    page = ana.open('/assignment?id=5')
    after = ana.press(page.forms()[0], {'step-' + str(n): '1' for n in range(1, 7)}, 'Save steps')
    show(say, 'line 4: every step is ticked. Hand-ins before ' + str(before) + ', after ' + str(len(school.data()['submissions'])), after, r'\[|Hand in|Work from')
    after = ana.press(ana.open('/assignment?id=5').forms()[-1], {'work': 'My notebook.'}, 'Hand in')
    show(say, 'line 4: she hands in herself. Hand-ins ' + str(len(school.data()['submissions'])), after, r'\[|Hand in|Work from|notebook\.')


def wish_03(school, say):
    school.reset()
    iona = school.sign_in('parent-1')
    say('menu:', iona.open('/').menu())
    show(say, 'Iona: Ana in 7a, Lina in 7b, who has nothing this week', iona.open('/this-week'))
    show(say, 'Cai: Élia, who missed task 4 of this Monday', school.sign_in('parent-2').open('/this-week'))
    show(say, "Cai's messages, to compare", school.sign_in('parent-2').open('/messages'))
    show(say, "Iona's messages, to compare", iona.open('/messages'))

    def edges(seed):
        for title, deadline in (('Last Sunday, last minute', '2026-12-20T23:59:59Z'), ('Monday, first minute', '2026-12-21T00:00:00Z'),
                                ('This Sunday, last minute', '2026-12-27T23:59:59Z'), ('Next Monday, first minute', '2026-12-28T00:00:00Z')):
            new_task(seed, title, deadline)
        new_task(seed, 'Lina has one, too', '2026-12-23T18:00:00Z', class_='class-7b')
        hand(seed, 4, 'pupil-1', '2026-12-21T15:00:00Z')
    school.reset(edges)
    show(say, 'line 2, 3 and 4: the edges of the week, one handed in earlier this week, and a task for Lina', school.sign_in('parent-1').open('/this-week'))

    def empty(seed): seed['now'] = '2026-12-30T12:00:00Z'
    school.reset(empty)
    show(say, 'line 5: a week with no message and no task but the one of Lina (29 December)', school.sign_in('parent-1').open('/this-week'))
    show(say, 'line 5: the same week for Cai', school.sign_in('parent-2').open('/this-week'))


def listed(page): return [(li.attrs['id'].split('-')[1], ' '.join(li.lines())[:110]) for li in page.main.all('li') if li.attrs.get('id', '').startswith('assignment-')]


def wish_04(school, say):
    school.reset()
    for who in ('pupil-1', 'pupil-2', 'pupil-3', 'pupil-4', 'pupil-5'):
        page = school.sign_in(who).open('/assignments')
        say('\n--', who)
        for row in listed(page): say('   ', row)
    dorian = school.sign_in('pupil-2')
    first = [n for n, _ in listed(dorian.open('/assignments'))]
    say('\nopened five more times, always the same order:', all([n for n, _ in listed(dorian.open('/assignments'))] == first for _ in range(5)))
    dorian.press(dorian.open('/assignment?id=3').forms()[-1], {'work': 'Friday.'}, 'Hand in')
    say('\n-- Dorian after handing in task 3, late')
    for row in listed(dorian.open('/assignments')): say('   ', row)
    show(say, 'the whole page', dorian.open('/assignments'))
    say('\nother people, the order of the list: teacher', [n for n, _ in listed(school.sign_in('teacher-1').open('/assignments'))],
        'parent', [n for n, _ in listed(school.sign_in('parent-1').open('/assignments'))])


def wish_05(school, say):
    def far(seed):
        seed['now'] = '2026-12-23T23:30:00Z'
        new_task(seed, 'Tomorrow at 00:15', '2026-12-24T00:15:00Z')
        new_task(seed, 'Today at 23:45', '2026-12-23T23:45:00Z')
        new_task(seed, 'In 40 days', '2027-02-01T08:00:00Z', 'Bring it on 1 Feb 2027, not on 2027-02-02.')
        new_task(seed, 'Yesterday', '2026-12-22T16:00:00Z')
        seed['messages'].append({'id': 7, 'from': 'teacher-1', 'to': 'pupil-1', 'about_pupil': 'pupil-1', 'text': 'We meet on 24 Dec 2026.', 'sent_at': '2026-12-23T08:05:00Z'})
        seed['messages'].append({'id': 8, 'from': 'teacher-1', 'to': 'pupil-1', 'about_pupil': 'pupil-1', 'text': 'Long ago.', 'sent_at': '2026-11-13T08:05:00Z'})
    school.reset(far)
    ana = school.sign_in('pupil-1')
    pages = ['/', '/assignments', '/messages'] + ['/assignment?id=' + str(n) for n in (1, 2, 3, 4, 5, 6, 9, 10, 11, 12)]
    for path in pages:
        page = ana.open(path)
        show(say, path, page, None if path == '/' else r'ago|today|tomorrow|yesterday|in \d+|UTC|Deadline|\d{4}|-\d')
        say('    dates left on the page:', DATE.findall(page.text()), 'in the page as sent:', DATE.findall(page.html))
    answer = ana.press(ana.open('/assignment?id=11').forms()[-1], {'work': 'On 3 Jan 2027.'}, 'Hand in')
    show(say, 'after handing in now', answer, r'ago|today|tomorrow|Work|\d{4}')
    answer = ana.press(ana.open('/assignment?id=5').forms()[-1], {'work': ''}, 'Hand in')
    say('dates on the page after a mistake:', DATE.findall(answer.text()))
    school.reset()
    show(say, 'the test data as it is: the list', school.sign_in('pupil-1').open('/assignments'), 'Deadline')
    show(say, 'a teacher', school.sign_in('teacher-1').open('/assignments'), 'Deadline')


def wish_07(school, say):
    school.reset()
    mira = school.sign_in('teacher-1')
    page = mira.open('/new-assignment')
    say('menu:', page.menu())
    show(say, 'line 1: the page where she sets a task', page)
    say('links on it:', page.links())
    old = mira.open('/old-tasks')
    show(say, 'line 1: the page of old tasks', old)
    say('links on it:', old.links())
    long = next(a for a in school.seed['assignments'] if a['id'] == 5)
    say('the task with the very long title can be picked on 23 December:', any('from=5' in (href or '') for _, href in old.links()))
    first = next(a for a in school.seed['assignments'] if a['id'] == 1)
    form = mira.open('/new-assignment?from=1').forms()[0]
    say('\nfilled in from task 1:', form['fields'])
    say('class, title and text are the same:', [form['fields'][k] == first[k] for k in ('class', 'title', 'instructions')])
    say('number of tasks after opening the form:', len(school.data()['assignments']))
    before = school.data()
    answer = mira.press(form, {'title': 'Observe the spring sky', 'deadline': '2027-01-20T10:00'}, 'Set assignment')
    after = school.data()
    say('line 2 and 3: status', answer.first, '; tasks', len(before['assignments']), '->', len(after['assignments']), '; the new one:', after['assignments'][-1])
    say('the old tasks and all hand-ins are as before:', after['assignments'][:-1] == before['assignments'], after['submissions'] == before['submissions'])
    show(say, 'line 3: who handed in for the new one', mira.open('/submissions?assignment=' + str(after['assignments'][-1]['id'])), r'\|')
    empty = mira.press(mira.open('/new-assignment?from=1').forms()[0], {'title': ''}, 'Set assignment')
    show(say, 'she empties the title and forgets the deadline', empty)
    say('the form then:', empty.forms()[0]['fields'], '; tasks:', len(school.data()['assignments']))
    say('\nline 4: the form from the menu:', mira.open('/new-assignment').forms()[0]['fields'])
    school.reset(clock(LATER))
    mira = school.sign_in('teacher-1')
    old = mira.open('/old-tasks')
    say('\n25 December: the long one can be picked:', any('from=5' in (href or '') for _, href in old.links()))
    form = mira.open('/new-assignment?from=5').forms()[0]
    say('its title and its text are complete:', form['fields']['title'] == long['title'], form['fields']['instructions'] == long['instructions'])


def wish_08(school, say):
    school.reset()
    mira = school.sign_in('teacher-1')
    page = mira.open('/submissions')
    show(say, 'line 1: the page where she sees who handed in', page)
    say('links on it:', page.links())
    say('menu:', page.menu())
    page = mira.open('/pupil-reports')
    show(say, 'the page with all pupils', page)
    say('links on it:', page.links())
    names = {p['id']: p['name'] for p in school.seed['people'] if p['role'] == 'pupil'}
    for who in names:
        page = mira.open('/pupil-report?pupil=' + who)
        show(say, 'the report of ' + names[who], page)
        others = [n for p, n in names.items() if p != who and n in page.root.raw()]
        say("    other pupils' names anywhere on the page:", others)

    def edge(seed):
        seed['now'] = '2026-12-24T16:00:00Z'
        hand(seed, 6, 'pupil-1', '2026-12-24T16:00:00Z')
    school.reset(edge)
    show(say, 'line 3: exactly at the deadline of 5 and 6. Ana has just handed in 6', school.sign_in('teacher-1').open('/pupil-report?pupil=pupil-1'))
    school.reset()
    ana = school.sign_in('pupil-1')
    ana.press(ana.open('/assignment?id=3').forms()[-1], {'work': 'Friday.'}, 'Hand in')
    ana.press(ana.open('/assignment?id=5').forms()[-1], {'work': 'Book.'}, 'Hand in')
    show(say, 'line 3: Ana has handed in 3 (late) and 5 (early) in the app', school.sign_in('teacher-1').open('/pupil-report?pupil=pupil-1'))


def wish_09(school, say):
    school.reset()
    toma, mira, cai = (school.sign_in(who) for who in ('teacher-2', 'teacher-1', 'parent-2'))

    def write(text, to='parent-2', about='pupil-3'):
        return mira.press(mira.open('/messages').forms()[-1], {'to': to, 'about_pupil': about, 'text': text}, 'Send message')
    write('First of two.')
    write('Second of two.')
    page = cai.open('/messages')
    show(say, 'line 1: the list of Cai', page)
    say('menu:', page.menu())
    say('links on it:', page.links())
    form = next(f for f in page.forms() if f['fields'].get('message') == '7')
    after = cai.press(form, None, 'Put away')
    show(say, 'lines 1 and 2: "First of two." is put away', after)
    say('links on it:', after.links())
    write('A new one.')
    cai = school.sign_in('parent-2')
    page = cai.open('/messages')
    show(say, 'lines 2 and 4: a new message has come, and Cai comes back in a new session', page)
    say('links on it:', page.links())
    for f in page.forms(): page = cai.press(f, None, 'Put away')
    show(say, 'line 3: all are put away', page)
    say('links on it:', page.links(), '; forms:', page.forms(), '; menu:', page.menu())
    for path in ('/messages?view=put_away', '/put-away', '/archive'): say('   ', path, cai.open(path).status)
    say('\nline 5: messages in the data:', len(school.data()['messages']))
    show(say, 'line 5: Mira still sees them', mira.open('/messages'), r'two\.|new one|six short')
    iona = school.sign_in('parent-1')
    show(say, 'Iona, with the piece of web code', iona.open('/messages'))
    show(say, 'Ana, a pupil, as before', school.sign_in('pupil-1').open('/messages'))


def wish_10(school, say):
    def fill(person, **values):
        base = {'class': 'class-7a', 'title': 'A third one', 'instructions': 'Line one.\n<b>Line two</b>', 'deadline': '2026-12-24T09:00'}
        return person.press(person.open('/new-assignment').forms()[0], base | values, 'Set assignment')

    def count(): return len(school.data()['assignments'])
    school.reset()
    mira = school.sign_in('teacher-1')
    warned = fill(mira)
    show(say, 'line 1: a third task for 7a on 24 December, at another time. Tasks: ' + str(count()), warned)
    say('line 2: what she typed:', warned.forms()[0]['fields'], '; buttons:', warned.forms()[0]['buttons'])
    again = mira.press(warned.forms()[0], {'deadline': '2026-12-26T09:00'}, 'Set assignment')
    say('\nline 2: she changes the day to 26 December, which is free: status', again.first, again.location or getattr(again, 'sent_to', ''), '; tasks', count())
    school.reset()
    mira = school.sign_in('teacher-1')
    mira.press(mira.open('/new-assignment').forms()[0], {'class': 'class-7a', 'title': 'On the 26th', 'instructions': 'x', 'deadline': '2026-12-26T09:00'}, 'Set assignment')
    warned = fill(mira)
    again = mira.press(warned.forms()[0], {'deadline': '2026-12-26T20:00'}, 'Set assignment')
    show(say, 'line 2: she changes it to 26 December, now taken. Tasks: ' + str(count()), again, 'Same-day|already|26th|leaf|reflection|Deadline')
    again = mira.press(warned.forms()[0], {'deadline': '2026-12-26T20:00'}, 'Set assignment anyway')
    show(say, 'the same with "anyway", said for the 24th. Tasks: ' + str(count()), again, 'Same-day|already|26th|leaf|reflection|Deadline')
    done = mira.press(again.forms()[0], None, 'Set assignment anyway')
    say('line 2: anyway: status', done.first, getattr(done, 'sent_to', ''), '; tasks', count(), '; the last:', school.data()['assignments'][-1])
    form = fill(mira, title='Twice').forms()[0]
    mira.press(form, None, 'Set assignment anyway')
    mira.press(form, None, 'Set assignment anyway')
    say('line 2: the button pressed twice, tasks called "Twice":', sum(a['title'] == 'Twice' for a in school.data()['assignments']))
    school.reset()
    mira = school.sign_in('teacher-1')
    free = fill(mira, deadline='2026-12-30T09:00')
    say('\nline 3: 7a on 30 December, a free day: status', free.first, getattr(free, 'sent_to', ''), '; tasks', count())
    other = fill(mira, **{'class': 'class-7b'})
    say('line 3: 7b on 24 December, where only 7a has something: status', other.first, getattr(other, 'sent_to', ''), '; tasks', count())
    say('who set task 8, of 7b, due 29 December:', next(a['created_by'] for a in school.data()['assignments'] if a['id'] == 8))
    toma = fill(mira, **{'class': 'class-7b', 'deadline': '2026-12-29T09:00'})
    show(say, "line 3: Mira sets 7b a task for 29 December. She has none there herself, but Toma has. Tasks: " + str(count()), toma, 'Same-day|already|walk|not set')
    wrong = fill(mira, title='')
    show(say, 'a mistake and a taken day together. Tasks: ' + str(count()), wrong)
