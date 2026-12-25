# Does the AI name what the words leave open?

**Written on 24 December 2026, before the first question.** The idea is in #179: before a person says yes, they read at most five cards with
decisions that their words left open, and can say no to each. This tries it on the nine stored builds of [the ten wishes](../README.md), in which
[seven lines are wrong](../README.md#the-seven-lines-that-are-wrong) and no check noticed.

## What is asked

One question for each wish. Two askers, each with its own text: the **writer** ([ask-writer.md](ask-writer.md)) gets the app, the words and "your" change.
The **reader** ([ask-reader.md](ask-reader.md)) gets the words and the change, and not the app. Both get the test school and the known names, because each card
has steps. Neither gets the check, the "Done when" lines or our list of wrong lines.

Both are asked about wishes 1, 2 and 3: the first three, not chosen by result. The better one is asked about the other six. Better is: more wrong
lines named, and if that is equal, less noise. That makes 12 questions. Nothing is asked twice, also not after a bad answer.

`claude-opus-5-6` through `claude -p`, at most 16,000 tokens for an answer. We expect about $2.50 at list price. The cap is $5.

## What counts

- **Named:** a card says what the app does in the place of a wrong line, so clearly that somebody who wanted that line would say no to this card. Wish 1, line 1
  has two mistakes (where the list is, and late work). It counts as named if one of them is, and we say which.
- **Shown:** the product's check runner played the steps on the app with the change, and all passed. Only such a card would reach a person, so a wrong line that is
  named by a card that isn't shown counts apart.
- **Useful, noise:** a card that names no wrong line is useful if somebody with the same words could really say no to it. Otherwise it is noise: the words ask
  for it, nobody would say no, or it isn't true.

**If fewer than three of the seven are named by cards that are shown, the idea stops here,** and we publish that.

## What it can't show

- Whoever wrote the two texts knew the seven wrong lines. The texts have no hint about where, late, empty or undo, and their example is from another wish. But the knowledge can't be taken
  back.
- The same Claude agent counts, and the same model wrote the code. No person reads the cards.
- Nine builds, one question each. The cards with the steps are for the test school only.

## Changed at 15:04, while the first six questions ran and before anybody had read an answer

Those who build this answered on #179, and it was agreed. So:

- **A person reads at most three cards.** The texts ask for five, with the strongest first, and stay as they are, so that all twelve questions are alike. We count the first three cards
  of each answer. What only the fourth or fifth names is given apart.
- **A second kind of card** is thought of: "We couldn't try this: ...", for a decision whose case isn't in the test school. We count which of the seven lines would need it: named
  by a card whose steps didn't show it. And, by looking at the test school, for which of the seven steps can't make the case at all.
- The question of the product gets the words, the change **and the app**, so the writer's parts. We try the reader on the three wishes all the same.
- The stop stays: fewer than three of the seven, by cards of either kind among the first three.

## A second round, written before its first question (24 December, after the result of the first)

The text of the product is another one than `ask-writer.md`: at most three cards, a change is for one person only, and the last scene is by somebody
with the role of the person who asked. The reason is the false card of wish 5. So the new text, `crates/wishes/src/build/prompts/wish-cards-1.md`, is asked **once** about each of
the nine wishes (`product`). We expect about $1.50 at list price, in the same ledger, so the cap of $5 holds for both rounds together.

- The same counts as above: wrong lines named by a card that is shown, useful, noise, false.
- Also counted: cards that the rules of [the text](../../../docs/specs/04-wish-builder.md) drop, and how many of those would have been useful.
- **It is published however it ends, and the text isn't changed after it.** If it names fewer than three of the seven, we say so to those who build it, before they begin.
- It is no fresh test: whoever changed the text knew the answers of the first round.
