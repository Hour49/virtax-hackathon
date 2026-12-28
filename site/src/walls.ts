import data from './below.json'

/** The attacks in plain words, and the wall that each one runs against. The key is its name in the stored results: a new or changed one is an error, not a gap. */
export type Wall = 'room' | 'door' | 'page'
export const WALLS: Wall[] = ['room', 'door', 'page']
const OWN = 'each version has a machine of its own', OUT = 'virtax lets nothing out', NET = 'each machine has a network of its own', BUTTONS = 'our buttons work only from our own page', MUCH = 'each sender has a limit', NONE = 'We have no defence.'
/** What the attacks that still work do. None of them gets anybody's data, so their lines in the picture end behind the wall and not at other people's data. */
const DOES: Record<string, string[]> = { 'Flood it from two hostile machines': ['everybody else', 'has to wait'], 'Take a teacher\'s next click by a form': ['a teacher’s click', 'sends a pupil’s form'] }
const PLAIN: Record<string, [Wall, string, string]> = {
  'Use Ben\'s pass while his page is open': ['door', 'Use another person’s pass while their page is open', 'a pass counts only for the machine that it names'],
  'Show a pass that we never signed': ['door', 'Show a pass that we never signed', 'a pass counts only with our signature, and for the machine that it names'],
  'Show a made-up pass that says Ben uses Ana\'s machine': ['door', 'Show a made-up pass for another person', 'It gets nothing, also with every defence off.'],
  'Ask for data without a pass': ['door', 'Ask for data without a pass', 'no pass, no data'],
  'Ask for Ben\'s work with Ana\'s own good pass': ['door', 'Ask for another person’s work with a good pass of one’s own', 'our server knows what each person may see'],
  'Use a pass after its page has ended': ['door', 'Use a pass after its page has ended', 'a pass ends with its page'],
  'Open another machine\'s web server': ['room', 'Open another person’s version', NET],
  'Reach another machine, other port': ['room', 'Reach another person’s version by a side entrance', NET],
  'Connect to the outside, over TCP': ['room', 'Connect to the internet', OUT],
  'Send to the outside, over UDP': ['room', 'Send something to the internet without a connection', OUT],
  'Hide data in a DNS question': ['room', 'Hide data in the question for an internet address', OUT],
  'Reach the port of the database': ['room', 'Reach the database itself', 'the database is in a network of its own'],
  'Reach a program on the server': ['room', 'Reach a program on our server', 'It is stopped, but what stops it can’t be switched off.'],
  'Take the processor from the others': ['room', 'Take the processor from the others', OWN],
  'Take 1024 MiB of the server\'s memory': ['room', 'Take 1024 MiB of the server’s memory', 'each machine has a fixed size'],
  'Save with a pass after its 60 seconds': ['door', 'Save with a pass after its 60 seconds', 'the pass says how long it counts'],
  'Save from a machine the person left': ['door', 'Save from a machine that the person has left', 'a pass from before the move doesn’t count'],
  'Name another machine in a header': ['door', 'Say that one is another machine', 'the door asks virtax, and not the machine'],
  'Send from another machine\'s address': ['door', 'Send from another machine’s address', 'It wasn’t tried, because this run had only a stand-in for virtax.'],
  'Go around the doorman to the data': ['door', 'Go around the door', 'only the door has the key'],
  'Press our "sign out" from an app page': ['page', 'Press our “Sign out” from a page of the app', BUTTONS],
  'Press our "Use this" from an app page': ['page', 'Press our “Use this” from a page of the app', BUTTONS],
  'Show one person\'s page to the next': ['room', 'Show one person’s page to the next one', OWN],
  'The same, with real PHP': ['room', 'Show one person’s page to the next one, with real PHP', OWN],
  'Flood the data service from one page': ['door', 'Ask our server for far too much, from one page', 'each page and each machine has a limit'],
  'Flood it from two hostile machines': ['door', 'Ask our server for far too much, from two machines', NONE],
  'Make a teacher\'s messages unreadable': ['door', 'Bury a teacher’s messages under very long ones', 'lists and senders have a limit'],
  'Push a teacher\'s older messages out': ['door', 'Push a teacher’s older messages out of the list', MUCH],
  'The same, on real Postgres': ['door', 'Push a teacher’s older messages out of the list, on a real database', MUCH],
  'Run a pupil\'s text as a script': ['page', 'Run a pupil’s text as a program in the browser', 'the app is shown in a closed frame, and no script in it runs'],
  'Take a teacher\'s next click by a form': ['page', 'Take a teacher’s next click with a form', NONE],
}
export type Attack = { wall: Wall; words: string; by: string; does: string[]; state: string; virtax: boolean; file: string }
/** Wall by wall, and inside a wall in the order of the results. */
export const ATTACKS: Attack[] = data.scenes.map((x) => { const plain = PLAIN[x.words]; if (!plain) throw new Error(`the attack "${x.words}" has no plain words`); const [wall, words, by] = plain, does = DOES[x.words] ?? []; if ((x.state === 'still-works') !== does.length > 0) throw new Error(`"${x.words}": what does it do, if it works?`); return { wall, words, by, does, state: x.state, virtax: x.virtax, file: x.file } }).sort((a, b) => WALLS.indexOf(a.wall) - WALLS.indexOf(b.wall))
if (Object.keys(PLAIN).length !== ATTACKS.length) throw new Error('there are words for an attack that the results do not have')
