import { indexOf, placeOf, update } from './story'
import type { Layout, Place } from './layout'
export type Zone = 'server' | 'doorman' | 'snapshot' | 'five' | 'switch'
/** `raw` is the file that shows this step, if it is another one than that of the part. */
export type Step = { says: string; lit?: number[] | 'store' | 'snapshot' | 'live'; raw?: string }
type Part = { title: string; p: number; steps: Step[]; code: string; raw: string; at: (l: Layout) => Place; scale: number }
const RAW = `evidence/golden-2/results/${update.run}.txt`
/** The parts that one can go into. `p` is the place in the story where the part is at work. */
export const PARTS: Record<Zone, Part> = {
  server: { title: 'Our server', p: indexOf('four') + 0.92, scale: 1.5, code: 'crates/access/src/service.rs', raw: 'evidence/golden-3/README.md', at: (l) => ({ x: l.live(2).x, y: l.app }), steps: [
    { says: 'Somebody opens the app. Our server knows who it is, and looks up which version is theirs.', lit: 'live' },
    { says: 'The page is asked for in that version’s machine, with a signed pass for this person, this version and this one page.', lit: 'live' },
    { says: 'The machine has no key, no way to the internet and no way to the data, except to ask us with that pass.', lit: 'live', raw: 'evidence/attacks/README.md' },
    { says: 'When the page is done, the pass ends. A pass that is kept for later is worth nothing.', lit: 'live' }] },
  doorman: { title: 'The door', p: indexOf('four') + 0.92, scale: 1.7, code: 'apps/doorman/src/door.rs', raw: 'evidence/golden-3/README.md', at: (l) => ({ x: l.store.x, y: l.door }), steps: [
    { says: 'A version’s machine wants data. The code in it was written by an AI and read by nobody, so what it says of itself counts for nothing.', lit: 'live' },
    { says: 'The door asks virtax which machine has this address.', lit: 'live' },
    { says: 'It reads the whole request, and asks virtax again. A new machine can get the address of a removed one.', lit: 'live' },
    { says: 'Only if both answers are the same does it pass the request on, with the name of the machine.', lit: 'store' },
    { says: 'Our server compares that name with the pass. On virtax a hostile version tried six ways to another person’s data, and got nothing.', lit: 'store' }] },
  snapshot: { title: 'The snapshot', p: indexOf('copy') + 0.95, scale: 2, code: 'crates/updates/src/copy/mod.rs', raw: RAW, at: (l) => ({ x: (l.store.x + l.snapshot.x) / 2, y: l.data }), steps: [
    { says: `People go on saving. For a moment our server holds the saves back. In this run ${update.saves_in_the_copy} were answered meanwhile, and none was refused.`, lit: 'store' },
    { says: 'virtax takes a snapshot of the running database: its disk, its memory, its open connections and locks.', lit: 'snapshot' },
    { says: 'The answer comes before the memory is taken. In one test, saves sent up to 127 ms later were in the copies. So we let nobody save until the snapshot is ready.', lit: 'snapshot', raw: 'spikes/live/README.md' },
    { says: `Then everything goes on. ${update.worlds_of_the_live_data} of the ${update.worlds} copies in this run began as a fork of this one snapshot.`, lit: 'snapshot' }] },
  five: { title: 'Five copies', p: placeOf('mira-2', update.people.mira.five.at(-1)![1]!), scale: 1.75, code: 'crates/updates/src/compare/step.rs', raw: RAW, at: (l) => ({ x: l.test(2), y: (l.testY + l.data) / 2 - 10 }), steps: [
    { says: 'The old app runs twice. Whatever differs between these two is only noise.', lit: [0, 1] },
    { says: 'The old app with Mira’s wish shows what the wish adds.', lit: [2] },
    { says: 'The new app shows what the update changes for everybody. Marked in red: a new line in the menu, “Upcoming work”.', lit: [3] },
    { says: 'The new app with the wish has to show both. Marked in red: the words that Mira’s old page didn’t have. Here the rest looked different, so the owner was asked.', lit: [4] },
    { says: 'It still makes mistakes. Of 20 harmless changes that we planted, it stopped 7, and it asked a person about 12 more.', lit: [0, 1, 2, 3, 4], raw: 'evidence/faults/README.md' }] },
  switch: { title: 'The switch', p: indexOf('switch') + 0.12, scale: 1.45, code: 'crates/updates/src/switch/mod.rs', raw: RAW, at: (l) => ({ x: l.store.x, y: (l.app + l.data) / 2 }), steps: [
    { says: 'Pages and saves are held. The live database stands still, and virtax takes a snapshot of it. That is the way back.', lit: 'store' },
    { says: 'The data get their new form while everybody waits.', lit: 'store' },
    { says: 'One transaction in the live database says which app is live, the old or the new one, and who has which version. It counts for everybody at once.', lit: 'store' },
    { says: `Saves and pages are let in again. In this run ${update.saves_in_the_switch} saves were answered meanwhile, and none was refused.`, lit: 'live' },
    { says: 'If our server dies in the middle, only the live database can say whether the switch has happened. Then it goes on, or back.', lit: 'store' }] },
}
