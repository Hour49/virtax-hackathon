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
