import data from './story.json'

export type Who = 'mira' | 'iona' | 'cai' | 'elia'
export type Whose = Who | 'everyone' | 'database'
export type Side = 'old' | 'old+wish' | 'new' | 'new+wish'
/** One machine of a stored run. `from` and `to` are places in the ledger's list of operations: an order, not a time. */
export type Machine = { n: number; what: 'app' | 'database' | 'workspace'; whose: Whose; role: Side | null; world: number; from: number; to: number | null }

export const wish = data.wish
export const update = data.update
export const machinesOf = { wish: data.wish.machines as Machine[], update: data.update.machines as Machine[] }
export const PEOPLE: Who[] = ['mira', 'iona', 'cai', 'elia']
export const NAMES: Record<Who, string> = { mira: 'Mira', iona: 'Iona', cai: 'Cai', elia: 'Élia' }
export const ROLES: Record<Who, string> = { mira: 'teacher', iona: 'parent', cai: 'parent', elia: 'pupil' }

export const STEPS = ['Ask', 'Try', 'Keep', 'Release 2', 'Compare', 'The owner', 'Switch'] as const
export type Step = (typeof STEPS)[number]
/** Where in the picture the beat happens. The rest is dimmed. */
export type Focus = 'all' | 'live' | 'tests' | 'database' | 'server'
export type Beat = {
  id: string; step: Step; run: 'wish' | 'update'; ops: [number, number]; seconds: number
  see: string; behind: string; focus: Focus; who?: Who
  /** The visitor's turn: the story waits here until they press this. */
  turn?: string
}

const w = wish.places, u = update.places
const pub = (who: Who, n: number): number => { const at = update.people[who].published[n]; if (at === undefined) throw new Error(`no build ${n} of ${who}`); return at }

/** Both questions of the run had the same title and as many pairs of pages, or the sentence of that beat is wrong. */
const question = update.people.mira.question, WORDS = ['no', 'one', 'two', 'three', 'four', 'five']
if (JSON.stringify(question) !== JSON.stringify(update.people.iona.question) || !question.also_unseen || !WORDS[question.pairs]) throw new Error('the two questions are not alike')

export const BEATS: Beat[] = [
  { id: 'same', step: 'Ask', run: 'wish', ops: [5, 5], seconds: 3, focus: 'live', who: 'iona', turn: 'Make this wish',
    see: 'Everybody has the same school app. Iona, a parent, wants one thing more from it.',
    behind: 'One machine runs the app for everybody. Another one keeps the data.' },
  { id: 'red', step: 'Ask', run: 'wish', ops: [6, 15], seconds: 8, focus: 'tests', who: 'iona',
    see: 'Iona’s app stays as it is while the wish is built.',
    behind: `The AI writes a test before any code. On the app of today the test has to fail, and it does: ${wish.without}.` },
  { id: 'green', step: 'Ask', run: 'wish', ops: [15, 22], seconds: 7, focus: 'tests', who: 'iona',
    see: 'Nobody else’s app has changed.',
    behind: `Now it writes the code: one new page. The same ${wish.check_steps} steps run on two fresh copies, and pass on both.` },
  { id: 'try', step: 'Try', run: 'wish', ops: [23, 39], seconds: 7, focus: 'live', who: 'iona', turn: 'Keep it',
    see: 'The wish is ready. Iona tries it, and the real app stays as it is.',
    behind: 'A snapshot of the finished machine, and a fork of it that belongs to Iona.' },
  { id: 'keep', step: 'Keep', run: 'wish', ops: [39, 40], seconds: 7, focus: 'live', who: 'iona',
    see: 'Iona keeps it. From now on this is Iona’s app, and nobody else’s has changed.',
    behind: 'Nothing is built again: what Iona keeps is what Iona tried.' },
  { id: 'four', step: 'Release 2', run: 'update', ops: [1, 13], seconds: 6, focus: 'live', turn: 'Bring out release 2',
    see: 'A second run: four people, each with a wish of their own, and Iona’s is another one here. Then the app itself gets a new release.',
    behind: 'Each version runs in a machine of its own. All of them share one live database.' },
  { id: 'copy', step: 'Release 2', run: 'update', ops: [u.begin, 16], seconds: 6, focus: 'database',
    see: 'People go on working. No save is refused.',
    behind: 'Saves wait for a moment while virtax takes a snapshot of the running database, with its memory.' },
  { id: 'plain', step: 'Release 2', run: 'update', ops: [17, 27], seconds: 6, focus: 'tests',
    see: 'Still the old app, for everybody.',
    behind: 'The new release goes first, without any wish: on a small test school, then on forks of that snapshot. If it failed, all would stop here.' },
  { id: 'elia', step: 'Compare', run: 'update', ops: [28, 57], seconds: 11, focus: 'tests', who: 'elia',
    see: 'Élia goes on with the old app.',
    behind: 'Élia’s wish fits the new release by itself. To be sure, the same clicks run in five worlds side by side.' },
  { id: 'mira-1', step: 'Compare', run: 'update', ops: [58, 94], seconds: 9, focus: 'tests', who: 'mira',
    see: 'Mira goes on with the old app.',
    behind: 'Git moves Mira’s change without a conflict, and Mira’s page breaks all the same. Nobody has seen it, because it broke on a fork.' },
  { id: 'mira-2', step: 'Compare', run: 'update', ops: [95, 125], seconds: 9, focus: 'tests', who: 'mira',
    see: 'Mira goes on with the old app.',
    behind: 'The AI writes the change again. Now its test passes, but the pages look different. That question goes to the owner.' },
  { id: 'iona', step: 'Compare', run: 'update', ops: [126, 157], seconds: 9, focus: 'tests', who: 'iona',
    see: 'Iona goes on with the old app.',
    behind: 'Iona’s wish no longer fits, so the AI writes it again. Its test passes, and here too the pages look different: a second question for the owner.' },
  { id: 'cai', step: 'Compare', run: 'update', ops: [158, 189], seconds: 8, focus: 'tests', who: 'cai',
    see: 'Cai goes on with the old app.',
    behind: 'Cai’s wish fails three times. The wish’s own test looks for a label that the release has renamed.' },
  { id: 'old', step: 'Compare', run: 'update', ops: [190, 219], seconds: 8, focus: 'tests',
    see: 'Everybody still has the old app.',
    behind: 'What if a wish can’t come along? The old versions of Cai, Mira and Iona are tried beside the new data, in four worlds each. All three are safe.' },
  { id: 'asks', step: 'The owner', run: 'update', ops: [220, 220], seconds: 8, focus: 'live', turn: 'Say yes',
    see: `Mira’s and Iona’s pages look different in the new release. Toma runs this app, and is asked: “${question.title}”`,
    behind: `Our code may not decide this. It showed ${WORDS[question.pairs]} pairs of pages for each wish. In this run a test program said yes, also to pages that it had not been shown.` },
  { id: 'switch', step: 'Switch', run: 'update', ops: [221, 238], seconds: 8, focus: 'live',
    see: 'Three wishes came along. Cai keeps the old version, and it still works.',
    behind: 'Everybody moves at one moment, or nobody does. Only the live database says whether it has happened.' },
]
for (const [beat, at] of [['elia', pub('elia', 0)], ['mira-1', pub('mira', 0)], ['mira-2', pub('mira', 1)], ['iona', pub('iona', 0)], ['cai', pub('cai', 0)]] as const) {
  const b = BEATS.find((x) => x.id === beat)
  if (!b || at < b.ops[0] || at > b.ops[1]) throw new Error(`the build of ${beat} is not in its beat`)
}
if (!(w.without.every((x) => x > 6 && x < 15) && w.with.every((x) => x > 15 && x < 22) && u.switch > 221)) throw new Error('a test world is not in its beat')

export const LAST = BEATS.length - 0.001
export const clamp = (x: number, a = 0, b = 1): number => Math.min(b, Math.max(a, x))
export const lerp = (a: number, b: number, t: number): number => a + (b - a) * t
/** Slow at both ends. */
export const ease = (x: number): number => { const t = clamp(x); return t * t * (3 - 2 * t) }

/** How long each line of the ledger is on the stage. A finished group of test worlds stays longest, and the lines between two groups pass quickly. */
const weights: number[][] = []
const shares = BEATS.map(({ run, ops: [a, b], focus }) => {
  const of = machinesOf[run].filter((x) => x.world > 0), sizes = Array.from({ length: b - a + 1 }, (_, i) => {
    const op = a + i, there = of.some((x) => x.from <= op && (x.to === null || x.to >= op))
    return focus !== 'tests' ? 1 : !there ? 0.35 : of.some((x) => x.to === op + 1) && !of.some((x) => x.to === op) ? 3 : 1
  }), all = sizes.reduce((x, y) => x + y, 0)
  weights.push(sizes)
  let sum = 0; return [0, ...sizes.map((x) => (sum += x) / all)]
})
/** The last world of a group comes as quickly as the others, and then all of them stay: 0.9 of its line in the first third. */
const HOLD = 1 / 3, REACHED = 0.9
const held = weights.map((sizes) => sizes.map((x) => x === 3))
/** The line of the ledger at a part of a beat, from 0 to 1, and the other way round. */
const opAt = (i: number, x: number): number => { const s = shares[i]!, n = Math.min(s.length - 2, Math.max(0, s.findLastIndex((v) => v <= x))), f = clamp((x - s[n]!) / (s[n + 1]! - s[n]!)); return BEATS[i]!.ops[0] + n + Math.min(0.99, !held[i]![n] ? f : f < HOLD ? f / HOLD * REACHED : lerp(REACHED, 0.99, (f - HOLD) / (1 - HOLD))) }
export const partAt = (i: number, op: number): number => { const s = shares[i]!, from = op - BEATS[i]!.ops[0], n = clamp(Math.floor(from), 0, s.length - 2), g = clamp(from - n, 0, 0.99), f = !held[i]![n] ? g / 0.99 : g < REACHED ? g / REACHED * HOLD : lerp(HOLD, 1, (g - REACHED) / (0.99 - REACHED)); return lerp(s[n]!, s[n + 1]!, f) }

export type Moment = { p: number; index: number; beat: Beat; t: number; op: number }
export function momentAt(p: number): Moment {
  const q = clamp(p, 0, LAST), index = Math.floor(q), beat = BEATS[index]!, t = q - index
  // The last tenth of a beat is quiet, so that its sentence can be read with the finished picture.
  return { p: q, index, beat, t, op: opAt(index, clamp(t / 0.9)) }
}
/** The place in the story where a line of the ledger has just been done. */
export function placeOf(id: string, op: number): number { const i = BEATS.findIndex((b) => b.id === id), b = BEATS[i]; if (!b || op < b.ops[0] || op > b.ops[1]) throw new Error(`line ${op} is not in ${id}`); return i + partAt(i, op + 0.96) * 0.9 }
export const indexOf = (id: string): number => BEATS.findIndex((b) => b.id === id)
/** How far a beat is: 0 before it, 1 after it. */
export const doneOf = (m: Moment, id: string): number => clamp(m.p - indexOf(id))

export type Alive = { machine: Machine; in: number; out: number }
/** The machines that are there now. `in` and `out` go from 0 to 1 while one comes and goes. */
export function alive(m: Moment): Alive[] {
  return machinesOf[m.beat.run].flatMap((machine) => {
    const into = clamp((m.op - machine.from) / 0.8), out = machine.to === null ? 0 : clamp((m.op - machine.to) / 0.8)
    return m.op < machine.from || out >= 1 ? [] : [{ machine, in: into, out }]
  })
}
export const madeSoFar = (m: Moment): number => machinesOf[m.beat.run].filter((x) => x.from <= m.op).length

const TESTS: Record<string, string> = {
  plain: 'The new release alone, without a wish', own: 'The test of this wish', 'without the wish': 'The same test without the wish: it has to fail', owner: 'The owner’s own tests',
  'owner, live copy': 'The owner’s tests on a copy of the live data', five: 'The same clicks in five worlds', records: 'Is everything still there that was saved?', 'own again': 'The test of this wish, once more', 'old version': 'The old version beside the new data',
}
/** What is being tested right now, in words. */
export function testNow(m: Moment): string {
  if (m.beat.run === 'wish') return m.beat.id === 'red' && m.op > wish.places.without[0]! ? 'The test on the app of today' : m.beat.id === 'green' && m.op > wish.places.with[0]! ? 'The same test with the wish' : ''
  const now = update.tests.findLast(([at]) => (at as number) <= m.op)
  return now && m.op - (now[0] as number) < 6 && m.beat.focus === 'tests' ? TESTS[now[1] as string] ?? '' : ''
}
const LINES: Record<string, (n: number) => string> = {
  'first-database': () => 'start the live database', fork: () => 'fork a machine from a point', publish: () => 'build a version, take its point', world: (n) => `fork a test world: ${n} machines`,
  remove: (n) => `remove ${n} machine${n === 1 ? '' : 's'}`, copy: () => 'point of the live database', switch: () => 'switch everybody',
}
/** The last lines of the ledger, newest first. */
export const linesOf = (m: Moment, n: number): { at: number; says: string }[] =>
  (m.beat.run === 'wish' ? wish : update).lines.filter(([at]) => (at as number) <= m.op).slice(-n).reverse().map(([at, kind, count]) => ({ at: at as number, says: LINES[kind as string]?.(count as number) ?? String(kind) }))
