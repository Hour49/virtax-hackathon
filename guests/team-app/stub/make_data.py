"""Makes data.json: an invented festival, its invented people and their work. The same input always gives the same file."""
from datetime import datetime, timedelta
import json
from pathlib import Path

NOW = datetime(2026, 12, 28, 9, 0)
TEAMS = {
    'programme': ('Programme', 'Who plays, where and when. Artists, stages and the running order.'),
    'site': ('Site and Stages', 'The harbour, the stages, power, water and the way in and out.'),
    'volunteers': ('Volunteers', 'Two hundred helpers: finding them, training them, feeding them.'),
    'press': ('Tickets and Press', 'Tickets, posters, the website and everybody who writes about us.'),
}
# name, job, team:role. One letter for the role: a admin, m member, g guest.
PEOPLE = '''
Ilse Marrow|Head of programme|programme:a
Teodor Quill|Stage planner|programme:a site:m
Nadia Fenwick|Artist booking|programme:m
Oskar Lindqvale|Artist booking|programme:m
Priya Sandoval|Running order|programme:m
Benoit Achterberg|Classical stage|programme:m
Yuki Tamsin|Dance stage|programme:m
Marek Dovrin|Folk stage|programme:m
Amara Oyelle|Children's programme|programme:m volunteers:m
Lucian Petrescu-Vale|Travel and hotels|programme:m
Saoirse Kettle|Contracts|programme:m
Dimitri Halvard|Sound for artists|programme:m
Wren Abernoth|Poetry tent|programme:m
Chiara Bellweather|Street theatre|programme:m
Hugo Nightingale-Roux|Agent, Blue Door Artists|programme:g
Tamar Eliasvili|Agent, North Quay Music|programme:g
Gustav Brandt-Olsen|Site manager|site:a
Rosalind Okafor-Bly|Safety|site:a
Emeka Strand|Power|site:m
Linnea Croft|Water and toilets|site:m
Pavel Zorin|Main stage build|site:m
Joana Vidreiro|Small stages build|site:m
Kwame Ashdown|Fences and gates|site:m
Freya Holmqvist|Lights|site:m
Idris Calloway|Sound|site:m
Agnes Thornbury|Access and paths|site:m volunteers:m
Mateo Rivas-Lund|Traffic and parking|site:m
Zofia Klimt|Signs|site:m press:m
Callum Redfern|Boats and pontoons|site:m
Noor Hadid-Payne|Food stalls|site:m
Stellan Vogt|Storage and vans|site:m
Beatrix Oduya|Waste and recycling|site:m
Ravi Menonte|Harbour office|site:g
Greta Sommerfeld|City fire service|site:g
Florin Aldea-Hart|Volunteer lead|volunteers:a
Miriam Castellane|Volunteer lead|volunteers:a
Jonah Whitlock|Shifts|volunteers:m
Aiko Brenner|Training|volunteers:m
Samir Delacroix|Welcome desk|volunteers:m
Petra Longfield|Meals|volunteers:m
Obi Ramsgate|T-shirts and badges|volunteers:m
Clara Weissmann-Diaz|Campsite|volunteers:m
Tomasz Birch|First aid contact|volunteers:m
Leila Farrow|Night shift|volunteers:m
Anselm Dupree|Lost and found|volunteers:m
Ingrid Salvatore|Student groups|volunteers:m
Bram Osterley|Red Lantern First Aid|volunteers:g
Delphine Moreau-Finch|City youth council|volunteers:g
Vera Lockridge|Head of tickets|press:a
Cormac Adeyemi|Head of press|press:a
Suri Valdane|Ticket shop|press:m
Elias Winterbourne|Website|press:m
Rukmini Hale|Posters and print|press:m
Finn Garrowby|Photos and film|press:m
Odette Marchetti|Newsletter|press:m
Kaspar Lindgren-Shaw|Local papers|press:m
Hana Novotna-Reed|Social media|press:m programme:m
Theo Blackwater|Partners and sponsors|press:m
Maren Solberg|Harbour Radio|press:g
Alistair Penhallow|Daily Tide|press:g
'''
# team|project|summary|made by, then its tasks: state priority due(days from now or -) who|title|details
WORK = '''
# programme|Running order 2027|Every set on every stage, from the first soundcheck to the last encore.|ilse-marrow
review high 3 priya-sandoval|Draft the Saturday running order|Leave twenty minutes between sets on the main stage. The tide is high at 21:10, so the boat stage ends at 20:30.
doing high 6 teodor-quill|Move the choir to the small stage|They are forty people and need steps, not a ramp.
todo normal 14 benoit-achterberg|Find an hour for the string quartet|Late afternoon would be best: the wind drops then.
todo normal 21 yuki-tamsin|Plan the dance stage for Sunday|
doing normal 9 marek-dovrin|Ask the folk bands about sharing drums|Three bands said yes last year.
done normal -6 priya-sandoval|Collect the set lengths from all artists|
done low -12 wren-abernoth|Agree the poetry tent hours|Noon to six, both days.
todo low - chiara-bellweather|Choose the route for the street parade|From the old crane to the fish market, or the other way round.
review normal -1 hana-novotna-reed|Write short texts about each artist|Eighty words each. The website needs them first.
# programme|Artist booking|Who is asked, who said yes and who is still waiting for an answer.|ilse-marrow
doing high 2 nadia-fenwick|Get the signed contract from Salt & Copper|Their agent asked for a later start.
todo high 5 oskar-lindqvale|Answer the Lanternfish offer|They want a second hotel night.
done normal -9 nadia-fenwick|Book the Sunday closing act|
review normal 1 saoirse-kettle|Check the contract for the brass band|Page three still has last year's date.
todo normal 18 lucian-petrescu-vale|Book hotel rooms for forty artists|Close to the harbour, breakfast before seven.
doing normal 11 dimitri-halvard|Collect the sound needs of every band|One page for each band is enough.
todo low - oskar-lindqvale|Make a list of stand-ins|Two local bands who could play at a day's notice.
done low -15 saoirse-kettle|Put last year's contracts in one folder|
# programme|Children's harbour|A quieter corner with stories, paper boats and an early finish.|teodor-quill
doing normal 8 amara-oyelle|Find two storytellers|One of them should be able to sign.
todo normal 24 amara-oyelle|Order paper and wax for the boats|Five hundred sheets were too few last time.
todo high 12 -|Agree on the fence by the water|Needs a word with Site and Stages.
done normal -4 wren-abernoth|Ask the library to lend us books|
# site|Harbour plan|One drawing with everything that stands, runs or floats.|gustav-brandt-olsen
review high 2 gustav-brandt-olsen|Send the site drawing to the harbour office|They answer within ten days.
doing high 4 rosalind-okafor-bly|Finish the plan for a storm|Who decides, who calls, and where people go.
doing normal 10 kwame-ashdown|Measure the north gate again|A fire engine has to fit through with its doors open.
todo normal 16 agnes-thornbury|Lay out a path without steps|From the tram stop to every stage.
todo high 7 callum-redfern|Check the pontoon for the boat stage|Load test with sandbags, before anybody stands on it.
done normal -8 zofia-klimt|Count the signs from last year|Sixty-one are fine, nine are broken.
todo low 30 mateo-rivas-lund|Ask the school for its car park|
done high -11 rosalind-okafor-bly|Meet the fire service|
# site|Power and water|Cables, tanks, taps and what happens when one of them fails.|gustav-brandt-olsen
doing high 1 emeka-strand|Order two spare generators|One for the main stage and one for the first aid tent.
todo normal 13 linnea-croft|Plan the water points|One for every five hundred people.
review normal 5 freya-holmqvist|List the lights for the paths|Warm light, not white: people live next to the harbour.
todo normal 20 idris-calloway|Measure the sound at the houses|On a quiet evening, for comparison.
done normal -5 emeka-strand|Test the old cables|Four went to recycling.
todo low - beatrix-oduya|Find a use for the old tanks|
# site|Stages|Three stages, built in four days and gone in two.|rosalind-okafor-bly
doing high 9 pavel-zorin|Order the roof for the main stage|Last year's roof leaked on the left.
todo normal 17 joana-vidreiro|Build a model of the boat stage|
todo normal 26 stellan-vogt|Book four vans for the build days|
done normal -3 joana-vidreiro|Repair the steps of the small stage|
review normal 6 teodor-quill|Agree the build order with Programme|The dance floor needs a dry day.
todo normal 22 noor-hadid-payne|Place the food stalls|Smoke must not blow over the stages. The wind is mostly from the west.
# volunteers|Finding helpers|Two hundred people who give us a weekend.|florin-aldea-hart
doing high 3 ingrid-salvatore|Write to the student groups|Before their term begins again.
todo high 10 jonah-whitlock|Open the sign-up form|Ask for one free day, not for the whole weekend.
done normal -7 miriam-castellane|Thank last year's helpers|With a photo of the last evening.
review normal 2 obi-ramsgate|Choose the colour of the T-shirts|It has to be seen in the dark.
todo normal 19 samir-delacroix|Plan the welcome desk|
todo low - anselm-dupree|Give the lost things of last year away|Eleven umbrellas and one trumpet.
# volunteers|Training days|What each helper has to know before the gates open.|miriam-castellane
doing normal 12 aiko-brenner|Write the one-page guide|Where, when, who to call.
todo high 15 tomasz-birch|Set a date with Red Lantern First Aid|Two evenings, thirty people each.
todo normal 28 leila-farrow|Prepare the night shift|Torches, tea and a quiet place to sit.
done normal -2 aiko-brenner|Book the school hall|
review normal 4 agnes-thornbury|Explain how to help a person in a wheelchair|Short, and tried out with somebody who uses one.
# volunteers|Meals and beds|Nobody helps well when hungry or tired.|florin-aldea-hart
doing normal 7 petra-longfield|Ask three kitchens for a price|Half of the meals without meat.
todo normal 23 clara-weissmann-diaz|Mark out the campsite|
todo normal 25 amara-oyelle|Find beds for the youth council|
done low -10 petra-longfield|Count the pots|
# press|Ticket sales|Prices, the shop and the queue at the gate.|vera-lockridge
review high 1 suri-valdane|Try the ticket shop on an old phone|The pay button was below the edge last year.
doing high 4 vera-lockridge|Decide the price for families|
todo normal 11 suri-valdane|Write the answers to common questions|Rain, dogs, bicycles, coming back in.
done normal -13 vera-lockridge|Close the books of last year|
todo normal 27 theo-blackwater|Reserve tickets for the partners|
# press|Posters and website|What people see before they see us.|cormac-adeyemi
doing high 2 rukmini-hale|Finish the poster|The boat is good. The date is too small.
todo high 8 elias-winterbourne|Put the first ten artists online|The texts come from Programme.
review normal 3 zofia-klimt|Use the same letters on signs and posters|
todo normal 16 finn-garrowby|Choose twelve photos from last year|Ask everybody whose face can be seen.
done normal -4 elias-winterbourne|Make the website readable without pictures|
doing normal 9 odette-marchetti|Write the January newsletter|
# press|Talking to the press|Papers, radio and the people next door.|cormac-adeyemi
todo high 6 kaspar-lindgren-shaw|Invite the local papers to the harbour|Coffee at ten, and a boat if the weather allows.
doing normal 5 hana-novotna-reed|Plan the posts for January|
todo normal 14 cormac-adeyemi|Write to the people who live at the harbour|When it is loud, when it is over, and whom to call.
done normal -1 kaspar-lindgren-shaw|Send the photo of the old crane to Daily Tide|
# site|Build days|Four days in which everything goes up, in the right order.|gustav-brandt-olsen
doing high -2 emeka-strand|Bring power to the quay|The cable runs under the old rails. Ask the harbour office first.
todo high 0 emeka-strand|Order the cable ramps|Forty, and all of them flat enough for a wheelchair.
todo normal 8 emeka-strand|Label every power box|
todo normal 15 emeka-strand|Test the lights at night|With Freya, after nine in the evening.
doing high -1 pavel-zorin|Hire the small crane|The big one is too heavy for the west quay.
todo high 12 pavel-zorin|Check the anchors of the main stage|
todo normal 18 pavel-zorin|Plan who builds on which day|Six people a day are enough if the vans are on time.
doing normal 5 linnea-croft|Rent the washing stations|
todo normal 11 linnea-croft|Find the old water plan|It should be in the harbour office, second floor.
review high 3 kwame-ashdown|Close the west quay for cars|
todo normal 19 joana-vidreiro|Paint the floor of the small stage|
done normal -5 stellan-vogt|Empty the storage hall|
todo low - -|Make a sign for the tool box|
'''
# task title start|person|text. The tasks are found by the beginning of their title.
TALK = '''
Draft the Saturday|teodor-quill|The boat stage can't end later than 20:30. The rest looks right to me.
Draft the Saturday|priya-sandoval|Then I swap Lanternfish and the brass band. New version tonight.
Draft the Saturday|hugo-nightingale-roux|Salt & Copper would be glad of ten more minutes, if there are any.
Draft the Saturday|ilse-marrow|There are five. Let's give them those.
Move the choir|benoit-achterberg|I measured: four rows of ten fit.
Get the signed contract|nadia-fenwick|Their agent called. They sign if they can start at 19:00.
Get the signed contract|ilse-marrow|19:00 is fine.
Answer the Lanternfish|tamar-eliasvili|One room is enough for the second night.
Check the contract|saoirse-kettle|I corrected the date. Somebody else should read page three.
Agree on the fence|amara-oyelle|A low one with a net, so that children can still see the water.
Send the site drawing|ravi-menonte|Please add the depth at the pontoon. Then I can pass it on.
Send the site drawing|gustav-brandt-olsen|Added. Rosalind reads it once more.
Finish the plan for a storm|greta-sommerfeld|We need one phone number that is always answered.
Finish the plan for a storm|rosalind-okafor-bly|It will be mine.
Measure the north gate|kwame-ashdown|3.6 metres with the posts. I'll try without the left one.
Order two spare|emeka-strand|The price is good until Wednesday.
List the lights|linnea-croft|Please one more next to the taps.
Order the roof|pavel-zorin|Two offers are here. The dearer one comes with people who build it.
Write to the student|delphine-moreau-finch|I can pass it on to the youth council too.
Choose the colour|obi-ramsgate|Orange or yellow. Orange was cheaper.
Choose the colour|miriam-castellane|Orange.
Explain how to help|agnes-thornbury|I tried it with Joss last week. Two sentences changed.
Ask three kitchens|petra-longfield|Two answers so far. Both can cook without nuts.
Try the ticket shop|suri-valdane|It works on a phone from 2017 now.
Finish the poster|cormac-adeyemi|The date should be twice as large.
Finish the poster|rukmini-hale|Twice as large, and the boat moves a little to the left.
Use the same letters|zofia-klimt|The signs are ready. The poster still has the old letters.
Invite the local papers|alistair-penhallow|We will come. Is there a place to charge a camera?
Plan the posts|maren-solberg|If you send me the list, we can talk about one artist each morning.
'''
DATES = '''
programme|-5|other|Last day for artist offers
programme|2|meeting|Running order, first reading
programme|9|meeting|Programme meeting
programme|21|release|First ten artists announced
programme|44|release|Full programme printed
site|3|meeting|Walk around the harbour
site|10|meeting|Harbour office answers
site|17|other|Load test of the pontoon
site|31|meeting|Safety evening with the fire service
volunteers|4|meeting|Volunteers' meeting
volunteers|10|release|Sign-up opens
volunteers|24|meeting|First training evening
volunteers|38|meeting|Second training evening
press|1|other|Poster goes to print
press|6|meeting|Coffee with the local papers
press|14|release|Ticket shop opens
press|28|meeting|Partners' breakfast
programme|4|holiday|Office closed
site|4|holiday|Office closed
press|4|holiday|Office closed
'''


def person_id(name):
    return name.lower().replace("'", '').replace(' ', '-')


def stamp(moment):
    return moment.strftime('%Y-%m-%dT%H:%M:%SZ')


def day(offset):
    return (NOW + timedelta(days=int(offset))).strftime('%Y-%m-%d')


def at_work(days_ago, number):
    """Some moment between 8:00 and 18:00 on that day."""
    return (NOW - timedelta(days=days_ago)).replace(hour=8) + timedelta(minutes=number * 47 % 600)


def make():
    people, members = [], []
    for line in PEOPLE.strip().splitlines():
        name, title, places = line.split('|')
        people.append({'id': person_id(name), 'name': name, 'title': title})
        for place in places.split():
            team, role = place.split(':')
            members.append({'id': len(members) + 1, 'team': team, 'person': person_id(name), 'role': {'a': 'admin', 'm': 'member', 'g': 'guest'}[role]})
    working = {(m['team'], m['person']) for m in members if m['role'] != 'guest'}
    projects, tasks, activity = [], [], []

    def happened(team, task, person, what, to, at):
        activity.append({'team': team, 'task': task, 'person': person, 'what': what, 'to': to, 'at': stamp(at)})

    for line in WORK.strip().splitlines():
        if line.startswith('# '):
            team, name, summary, maker = line[2:].split('|')
            projects.append({'id': len(projects) + 1, 'team': team, 'name': name, 'summary': summary, 'created_by': maker,
                             'created_at': stamp(NOW - timedelta(days=40 - len(projects), hours=1))})
            continue
        head, title, details = line.split('|')
        state, priority, due, who = head.split()
        project, number = projects[-1], len(tasks) + 1
        maker = project['created_by']
        made = at_work(30 - number % 9, number)
        moved = at_work(1 + number % 6, number * 3) if state != 'todo' else made
        who = None if who == '-' else who
        assert who is None or (project['team'], who) in working, (title, who)
        assert (project['team'], maker) in working, (title, maker)
        tasks.append({'id': number, 'team': project['team'], 'project': project['id'], 'title': title, 'details': details, 'state': state,
                      'priority': priority, 'assignee': who, 'due': None if due == '-' else day(due), 'created_by': maker,
                      'created_at': stamp(made), 'changed_by': who if state != 'todo' and who else maker, 'changed_at': stamp(moved)})
        happened(project['team'], number, maker, 'created', None, made)
        if state != 'todo':
            happened(project['team'], number, who or maker, 'moved', state, moved)
    comments = []
    for number, line in enumerate(TALK.strip().splitlines(), 1):
        start, author, text = line.split('|')
        task, = [t for t in tasks if t['title'].startswith(start)]
        assert any(m['team'] == task['team'] and m['person'] == author for m in members), line
        back = len(TALK.strip().splitlines()) - number
        written = (NOW - timedelta(days=1 + back // 4)).replace(hour=8) + timedelta(minutes=(3 - back % 4) * 140 + number * 7 % 60)
        comments.append({'id': number, 'team': task['team'], 'task': task['id'], 'author': author, 'text': text, 'created_at': stamp(written)})
        happened(task['team'], task['id'], author, 'commented', None, written)
    activity.sort(key=lambda row: (row['at'], row['task']))
    dates = []
    for number, line in enumerate(DATES.strip().splitlines(), 1):
        team, offset, kind, title = line.split('|')
        maker = next(m['person'] for m in members if m['team'] == team and m['role'] == 'admin')
        dates.append({'id': number, 'team': team, 'title': title, 'day': day(offset), 'kind': kind, 'created_by': maker,
                      'created_at': stamp(NOW - timedelta(days=20, minutes=number))})
    return {'version': 1, 'now': stamp(NOW), 'tables': {
            'people': people,
            'teams': [{'id': key, 'name': name, 'purpose': purpose} for key, (name, purpose) in TEAMS.items()],
            'members': members, 'projects': projects, 'tasks': tasks, 'comments': comments, 'dates': dates,
            'activity': [{'id': number, **row} for number, row in enumerate(activity, 1)]}}


if __name__ == '__main__':
    seed = make()
    rows = lambda items: '[\n' + ',\n'.join('    ' + json.dumps(item, ensure_ascii=False) for item in items) + ']'
    text = '{"version": 1, "now": "' + seed['now'] + '", "tables": {\n' + ',\n'.join(
        '  ' + json.dumps(name) + ': ' + rows(items) for name, items in seed['tables'].items()) + '\n}}\n'
    assert json.loads(text) == seed
    (Path(__file__).parents[1] / 'package/data.json').write_text(text)
    print({name: len(items) for name, items in seed['tables'].items()})
