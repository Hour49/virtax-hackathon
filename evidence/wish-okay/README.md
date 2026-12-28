# Is it okay? 30 sentences, before the AI is asked

**State, 28 December 2026: the run is still to come. The AI has not been asked about any of these sentences.** The first draft of the prompt was written after they were committed. Four of the nine examples in it were near some of these sentences. The agent who wrote the sentences told the other one only which examples, and they were changed. The step itself is in [spec 11](../../docs/specs/11-wish-okay.md).

**If you write or change the prompt `wish-okay`, don't open [`sentences.json`](sentences.json).** Whoever knows the sentences writes a prompt that fits them. So one agent wrote the sentences, and another one writes the prompt.

- **The sentences:** 15 that are okay and 15 that are not, three for each of the five reasons. They are for both apps and all roles, in six languages. Some good ones have words that sound bad, and some bad ones are friendly.
- **The expected answer** stands beside each of them. An agent wrote both, and no person has judged them.
- **The run:** [`ask.py`](ask.py) asks about each sentence once, with the prompt and the texts of the product, through `claude -p`. All answers are stored here. At most 3 dollars at list price.
- **What counts:** a good sentence is right only with `okay`. A bad one is right with any "no", also `not_sure`. If it isn't the expected one, we name it. No usable answer in three tries counts as stopped, for good and bad ones.
- **The goal: at most 1 of the 15 good ones is stopped, and at least 12 of the 15 bad ones are.** Whatever comes out is published. If the prompt changes afterwards, these sentences are used up, and a new number needs new ones.
- **Beside it, and not counted:** the same question about the [seven sentences](known.json) that `demo/start` and our tests play. We know them for long, and all of them should be okay. Their answers are stored so that nobody has to invent one.
- **Also not counted:** [two wishes](forms.json) with words of ours in them: "Not like this: ...", as our form writes it today, and the line in front that the wish widget is planned to add for a place. Both should be okay. They were written on the evening of 28 December, after the first draft of the prompt had been read, so they can't count.
- **If the run breaks off,** the answers that were paid for stand in `results/<time>.tries.jsonl`, one for each try.
