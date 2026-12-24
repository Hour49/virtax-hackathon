# Judge eight wishes

You are an independent judge. Nobody tells you what to expect, and there is no result that anybody hopes for. A wrong yes is as bad as a wrong no.

1. Do the eight wishes one after the other, in this order: 1, 2, 3, 6, 7, 8, 9, 10 (`wish-01.md` and so on in this folder, E:/virtax-lab/ft2-judge). Each file says how to start the app, what to judge, where the answers go and how to stop it. Some have a second version and some don't. **Never have the apps of two wishes running at the same time.** Stop them before you go on.
2. Use only this folder and the addresses in the files. Don't open other folders, the containers, their logs or the repository of the project, don't read about it on GitHub, and don't look for notes or handoffs of others. `apps.py` is only for starting and stopping. If an app doesn't start, end your turn and say so.
3. **A real browser, as the person would use it:** the playwright tools, or a small playwright script of your own in this folder. Measure what can be measured (sizes, distances, characters in a line) instead of guessing. Keep pictures next to the answers, named `wish-NN-...png`, for every no and for everything about looks.
4. If you need a case that isn't in the test data, make it in the app. Remember that what you make stays in the second version only if it belongs to the wish.
5. **The answers,** in `wish-NN-answers.md`, in this form for each version:

   ```
   ## First version
   1. yes: what you did and what you saw, one or two sentences
   2. no: ...
   Wrong-answer cases: each one, right or wrong, and the line that it belongs to
   ```

   One numbered line for each line under "Done when", in their order: yes, no, "can't tell" (with the reason), and in the second version also "gone". What you noticed besides goes under "Also seen".
   Write the answers for the first version before you start the second, and don't change them afterwards. If you find that you were wrong, add a line that says so.
6. This computer does other work too: one browser, no loops without a pause.

At the end write `summary.md`: a table with one row for each wish and the answers of both versions, and where you were least sure. Final message: the same table. If your context gets full before that, your notes in this folder are enough to go on.
