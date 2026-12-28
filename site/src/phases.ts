/** The words of the one wish, and two settings. The numbers of the phases are counted, so one more phase moves the others up. */
export const SHARED: 'next' | 'real' = 'real'
/** The wish check (docs/specs/11-wish-okay.md): phase 2 everywhere, the first wall, and in the headline of Safety. test_sentences.py wants a source for each of its words while it is on. */
export const OKAY_IS_IN: boolean = true
export const NAME = 'Mira', SENTENCE = 'Show me who has missed two deadlines in a row.'

/** `p` is the place in src/one-tree.js where the step is done. A step without `phase` is not one of the wish's phases: it comes after them. */
export type Step = { id: 'ask' | 'okay' | 'test' | 'build' | 'try' | 'keep' | 'others' | 'update'; name: string; p: number; phase: boolean; says: string }
// The words of the wish check: begin
export const OKAY: { step: Step; part: Part; title: string; wall: string; text: string } = {
  step: { id: 'okay', name: 'Checking your wish', p: 1.5, phase: true, says: 'An AI looks at the sentence first. If it looks meant to harm, nothing is built, and Mira reads why.' },
  part: { name: 'Checking your wish', code: 'crates/wishes/src/build/okay.rs', what: 'An AI looks at your words, before anything is built. It gets no code and no data of the app.', why: 'It stops what looks meant to harm. It can be fooled, so it is the first wall and never the only one.', fails: 'You read why, you can say it another way, and nothing is built.' },
  title: 'Nobody reads the code. So we check the wish before, and lock in the code after.',
  wall: 'The wish is checked', text: 'An AI looks at the wish first and stops what looks meant to harm. It can be fooled, so it is the first wall and never the only one. On virtax it has judged three sentences, all chosen by us, and stopped the harmful one.',
}
// The words of the wish check: end
export const STEPS: Step[] = [
  { id: 'ask', name: 'Ask', p: 1, phase: true, says: 'Mira, a teacher, writes one sentence. Everybody else keeps the normal app.' },
  ...(OKAY_IS_IN ? [OKAY.step] : []),
  { id: 'test', name: 'The test first', p: 2, phase: true, says: 'An AI turns the sentence into a test. The app without the wish has to fail it, or the test proves nothing.' },
  { id: 'build', name: 'Build', p: 3, phase: true, says: 'The AI writes the change, on a copy. Mira’s app stays as it is.' },
  { id: 'try', name: 'Try', p: 4, phase: true, says: 'Mira tries the copy, with real data. “No” leaves nothing behind.' },
  { id: 'keep', name: 'Keep', p: 5, phase: true, says: 'Mira said yes. Now it is Mira’s app, and nobody else’s has changed.' },
  { id: 'others', name: 'Others can use it', p: 6, phase: false, says: 'Others with the same role can use it too, each in a machine of their own. Mira, the owner of the app and whoever joins each have to say yes.' },
  { id: 'update', name: 'An update', p: 7, phase: false, says: 'With an update, Mira’s wish comes along, written again and tested again.' },
]
export const MADE = 'A drawing with invented people. No person has made a wish with it yet, only our test programs.'
/** Where Mira's pages come from. That version was made before the run, and not through the button. The two film runs of 28 December went the whole way, but their pages are not the ones shown here. */
export const FROM = 'Mira’s page is from a stored update run of 25 December, and that version was built before it, outside of our server. On 28 December the same sentence went the whole way twice on virtax: from the button to “Keep it”, and then through an update. We had chosen the sentence and knew the update, and test programs were the people, also the owner of the app.'
/** The same two lines at the step "Others can use it". The run was with another wish than the one that the tree shows. */
export const SHARED_MADE = 'A drawing. On virtax this ran once, with another person’s wish and one person joining. Test programs said every yes.'
export const SHARED_FROM = 'Nobody has joined Mira’s branch on virtax. In the one run, on 28 December in the school app, a parent’s wish was shared, “Show me one page with everything for this week.”, and one other parent joined. All were test programs, also the owner: the page showed the whole code, and nobody judged it. Two of the AI’s four answers were kept ones from an earlier run. At most five others may join. That rule is tested only without virtax.'
export const NOTHING_LEFT = 'Mira said no. The copy is gone, and Mira’s app is as it was.'

export type Part = { name: string; what: string; why: string; fails: string; code: string }
export const WISH: Part[] = [
  { name: 'Ask', code: 'crates/wishes/src/build/mod.rs', what: 'Our server takes the sentence. The app is not touched.', why: 'You say what you want. You don’t have to know how the app is built.', fails: 'If there is no room to build it now, your wish waits.' },
  ...(OKAY_IS_IN ? [OKAY.part] : []),
  { name: 'The test first', code: 'crates/wishes/src/build/frozen.rs', what: 'An AI writes a test from your words: what to click, and what has to appear. It runs on a copy of the app without the wish, and has to fail there.', why: 'A test that passes without the wish proves nothing.', fails: 'If the app can do it already, or no test could tell whether it works, you read why, and nothing is built.' },
  { name: 'Build', code: 'crates/wishes/src/build/code.rs', what: 'A second question to the AI writes the change. It runs in a virtual machine of its own, and has to pass the test.', why: 'The AI isn’t told what the test expects. Otherwise it could write a page that only prints the right answer.', fails: 'The AI hears which step failed and tries again, three times at most. Then the wish ends, and your app is as it was.' },
  { name: 'Try', code: 'crates/adapters/virtax/src/machines.rs', what: 'virtax takes a snapshot of the finished machine, a photo of it while it runs. You get a new machine that goes on from there. You see your real data, through one door, and can save only the wish’s own notes and ticks.', why: 'A test can’t know what you meant. You can.', fails: 'Say no, and the copy goes away with everything that you saved in it.' },
  { name: 'Keep', code: 'crates/wishes/src/accept/mod.rs', what: 'Nothing is built again: you keep what you tried. Others can use it only if you, the owner of the app and they themselves say yes.', why: 'You should get exactly what you said yes to.', fails: 'If you don’t like it later, you go back to the normal app.' },
]
export const UPDATE: Part[] = [
  { name: 'Copy', code: 'crates/updates/src/copy/mod.rs', what: 'virtax takes a snapshot of the running database, with its memory. Saves wait for that moment. The new app is tried on the copy first, without any wish.', why: 'An update has to be tried on the real data, without touching it.', fails: 'Everything stops here, and everybody keeps the app that they have.' },
  { name: 'Move', code: 'crates/updates/src/rebuild/mod.rs', what: 'Each wish, one after the other, is put together with the new app. If the two don’t fit, or its test fails there, the AI writes it again.', why: 'The update and the wish both changed the same app.', fails: 'Three tries at most.' },
  { name: 'Compare', code: 'crates/updates/src/compare/step.rs', what: 'The same clicks in the old and the new app, with and without the wish.', why: 'After an update every page may differ. This shows what the wish broke and what the update changed itself.', fails: 'The version is stopped and tried again.' },
  { name: 'Decide', code: 'crates/updates/src/old_version/mod.rs', what: 'If pages look different, the owner of the app sees up to four of them, old and new, and says yes or no.', why: 'Our code can’t know whether a new look is wanted.', fails: 'You keep your old version, if it is safe with the new data. If not, you get the normal app, and your wish is kept.' },
  { name: 'Switch', code: 'crates/updates/src/switch/mod.rs', what: 'Everybody moves at one moment, or nobody does.', why: 'A crash must not leave half of the people on each side.', fails: 'If our server dies before that moment, it goes back. After it, it goes on.' },
]
