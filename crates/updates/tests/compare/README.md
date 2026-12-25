# Tests of the page comparison

`compare` gets five recordings of the same journeys and says for every step, and for the whole version: same, a person
decides, unsure or failed. People are switched to a new version on its word, so **a wrong "same" is the worst mistake it
can make.** What may count as the same is listed here. Everything else has to be something else.

| World | What was recorded |
|---|---|
| A and A2 | The old app, twice |
| A+ | The old app with the wish |
| B | The new app |
| B+ | The new app with the wish: the version that is tested |

Run them with `cargo test -p yours-updates --test compare`. They need no keys and no virtax. The spec is
[05](../../../../docs/specs/05-update-tester.md), sections 3 and 5.

## Which verdict

| What is compared | The wish doesn't change it: A+ is like A | The wish changes it |
|---|---|---|
| A part of a page, a style file | B+ is like B. Otherwise **failed** | B+ differs from B as A+ differs from A. Otherwise **a person decides** |
| Saves and reads | B+ is like B. Otherwise **failed** | The same difference. Otherwise **failed** |
| Whether the step is possible, status, headers | B+ is like B. Otherwise **failed** | B+ is like A+. Otherwise **failed** |

**One exception for reads:** if a list is read in smaller pieces, **a person decides**, in both columns, for a reason of its own.
See "Which read is a part of another one" below.

If A and A2 differ, nobody knows what is right there. In a page or a style file **a person decides**. In all else we are
**unsure**, because nobody can see it on a page. We are also unsure if a run, a step or the answer of the check is missing,
or if our own list of renames or shared parts is wrong.

**A step without a page that somebody can read:** the page is too much or not UTF-8, the router does not show the answer, or
none came in time. If another world has such trouble in this step too, we are **unsure**. If only the version has it, it
**failed**, because testing again would show the same without end, and the AI would never hear of it. Only a silence can be a
hiccup, so then we are **unsure** too: the reason is `SilentVersion` with its step, and the whole update counts it. The same
step in two rounds is a fault.

The worst verdict counts: failed, then unsure, then a person, then the same. The owner's yes settles "a person decides" and
nothing else.

## Rules and their tests

| Rule | Tests |
|---|---|
| **Everything on a page counts,** also what nobody sees: comments, templates, scripts, hidden elements, the doctype, every attribute. Letters that only look alike are different letters | `everything_else_counts`, `a_change_is_found_everywhere` |
| **Three things don't count:** the order of attributes, spaces that mean nothing, and the form ID. Several spaces in a line of text are one, and at the edge of a block they are none. In `pre`, `textarea`, `script` and `style` every one counts | `the_same_page_can_be_written_in_other_ways`, `everything_else_counts` |
| The form ID is the `value` of a hidden `_form_id`, with 32 digits from 0 to f. The field itself has to be there | `only_the_form_id_is_ignored` |
| What the parser drops, such as a second `class`, was sent all the same. So the number of its errors is compared like a part of the page | `what_a_browser_drops_was_still_sent` |
| What all pages share is compared on its own: `head`, `header`, `nav`, `footer`. The rest of the page keeps a mark where such a part stood | `the_menu_is_compared_on_its_own`, `the_head_is_compared_on_its_own`, `a_change_is_found_everywhere` |
| A part that the wish doesn't change is the one of the new app | `a_page_without_the_wish_is_the_one_of_the_new_app` |
| The same difference: everything that the wish adds, changes or takes away, at its place, and everything new of the release | `the_wish_has_to_make_the_same_difference`, `one_change_anywhere_is_never_the_same` |
| If the wish and the release add something at the same place, either may come first. On a page that is only so for two of a kind (below). **Of styles and scripts the wish's comes last,** because the last style wins and could take away what the wish did | `the_menu_is_compared_on_its_own`, `the_head_is_compared_on_its_own`, `the_style_of_the_wish_comes_last`, `saves_of_the_app_stay_with_the_wish` |
| Noise excuses only the part of the page that it is in | `an_app_that_differs_from_itself_is_for_a_person`, `noise_excuses_nothing_else` |
| Style files are compared line by line. A file that only the version has is for a person, because a rebuilt wish may name its file in another way. If its page must not link to it, the page fails | `styles_are_compared_too`, `a_style_file_can_come_and_go` |
| Saves are the same exactly: operation, person, class, content, order, how often, and if they were allowed | `saves_are_the_same_or_wrong`, `saves_of_the_app_stay_with_the_wish` |
| If the wish and the release change the same save, the version needs both changes, each in its own field. So a new value that the new app saves itself has to be there too | `a_save_that_the_release_changes_too_is_compared_by_field` |
| Of reads we compare what kind, whose, and if they were allowed. How often, in which order and with which question doesn't matter. A list that names neither a person nor a class is another read than the one of a class, because there can be more in it | `reads_are_compared_by_kind_and_by_whose_data`, `reads_of_the_app_are_no_fault_of_the_wish` |
| **A part of a read that is right in this step is no other data,** such as the tasks of one class beside all tasks. A read with more in it has failed, and so has one that was refused, or that no right read has in it | `a_part_of_a_right_read_is_no_other_data`, `a_part_belongs_to_what_is_right_in_the_new_app`, `a_part_is_known_by_its_new_name` |
| **A list that is read in pieces is for a person:** the whole one is missing, and in this step the version reads a part of it that wasn't there before. If there is nothing in its place, it has failed, because a wish that works only for some people looks just like that (F04) | `a_list_that_is_read_in_pieces_is_for_a_person`, `planted_faults` |
| **The reason is one of its own then,** `ReadInPieces`. It counts more than the other two that are for a person: the owner sees those on the two pages, and has to be told this one ([03](../../../../docs/specs/03-router.md), "Two pages side by side") | `a_page_that_looks_different_too_does_not_hide_that_a_list_is_read_in_pieces` |
| **Data of somebody else beside the asker's own list, or in its place, has failed,** whoever asks. For a teacher that is a false alarm (H10) | `the_work_of_somebody_else_is_no_part_of_the_askers_own_list`, `harmless_changes` |
| An operation gets another name only through the reviewed list, for its contract and its kind. A list that gives one name two meanings isn't used at all | `a_reviewed_rename_changes_the_name_and_nothing_else`, `a_rename_is_for_reads_too_and_for_the_app`, `a_list_that_gives_one_name_two_meanings_is_not_used` |
| **The fields of a save get other names only through the list, too,** all at once, also if the operation keeps its name. A new field is as before only with the value of the list. One that isn't sent counts as `null`, because the list doesn't say what the new app does without it. Two fields with one name are a bad list, because one would hide the other | `a_reviewed_rename_can_name_fields`, `a_list_that_gives_one_name_two_meanings_is_not_used` |
| Whether a step is possible, its status and its headers | `a_step_is_possible_or_not_as_before`, `a_status_is_as_before`, `headers_are_as_before` |
| The old app does the same twice | `the_old_app_has_to_do_the_same_twice` |
| Nothing hides behind something else: every step, every visit, every finding | `the_worst_step_counts`, `nothing_hides_behind_a_page_that_looks_different`, `every_visit_of_every_person_counts` |
| What is missing is never the same. A fault that we saw still counts | `what_is_missing_is_never_the_same`, `a_fault_that_we_saw_counts_in_a_run_that_was_cut_off` |
| The check of the wish counts for the whole version | `the_check_counts_for_the_whole_version` |
| A step without a page that somebody can read is never the same, in whichever world. It is the fault of the version only if all others have one | `a_page_that_is_too_much_is_never_the_same`, `a_page_that_nobody_can_read_is_never_the_same`, `a_fault_that_we_saw_counts_in_a_run_that_was_cut_off` |
| **A silent step proves what was recorded and no more.** Its saves have to be the first ones of the right saves. What is missing could still have come. If another world has no page, its saves and reads are no measure | `a_silent_step_proves_only_what_was_recorded`, `a_world_without_a_page_is_no_measure_for_saves` |
| **A page with the status 502, 503 or 504 counts like no answer,** if the status is not as before and the old app has no such error there. Our own silence looks like that | `an_error_page_of_one_world_is_a_silence`, `nothing_counts_after_an_error_page_that_is_a_silence` |
| After a silent step, the rest of the journey counts as missing in that world. Nobody knows what it saved, so later pages could differ for that reason alone | `nothing_counts_after_a_silent_step` |
| The silence of the version is named, with its step, before all that testing again may settle. The whole update can't count what it doesn't see | `the_silence_of_the_version_is_named_with_its_step` |
| Pages just under the limits are compared to their end, and long lists come to an end | `a_page_that_is_almost_too_much_is_compared`, `a_large_page_is_compared_to_its_end`, `long_lists_that_differ_everywhere_come_to_an_end` |
| A reason names the cause and not what came of it. It says where, and nothing that a page chose | `the_reason_counts_more_than_what_came_of_it`, `a_reason_says_where_and_nothing_of_the_page` |
| Pages that no step opened are listed and change no verdict | `pages_that_no_step_opened_are_listed` |

### Which read is a part of another one

A rebuilt wish is new code, so it may ask for each class where the old one asked for all tasks. Of each read we know its kind,
if it was allowed, whose data it asks for, and of which class. **A read is a part of another one** if both are of one kind and were
allowed, and the other one names no person or the same one, and no class or the same one.

| A right read | A read of the version | So |
|---|---|---|
| All tasks | The tasks of 7a | A part of it |
| The work of Ana | The work of Ana in 7a | A part of it. The same for the work of 7a |
| The work of Ana | The work of Ben, or of 7a | No part of it: **failed** |
| The tasks of 7a | All tasks | There is more in it: **failed** |
| The list of whoever asks | The work of Ana | No part of it, as far as we know: **failed** |

**Why the last one is a false alarm if a teacher asks (H10):** if a list could be of one pupil and the request names none, our data
service writes down who asks. So all the work that a teacher sees and the own work of a pupil look alike: each is the list of the
one who asks. Ana's work is a part of the first one and not of Ben's. The recording doesn't say who is a teacher, and a page that
Ben opens and that asks for Ana's work is just what this comparison is there for. So both have failed.

**If a right list is missing,** we look for what is in its place: the parts of it that the version reads in this step and that are not
right by themselves. In these examples the wish reads all tasks:

| The version reads | So |
|---|---|
| The tasks of 7a and those of 7b | **A person decides.** Nobody knows if there are more classes |
| Nothing | **Failed.** The wish may be gone for this person (F04) |
| The tasks of 7a, and the app itself reads them on this page too | **Failed.** They were there before, so they say nothing about the wish |

**The price:**

- When a person is asked, the pages can look the same, because nobody sees a read on a page. So they are told why they are asked. If a
  piece is missing, only the page shows it.
- A right version that reads a teacher's list pupil by pupil is stopped.
- The tasks of a class that the asker isn't in count as a part of all tasks too. Our data service gives nothing for them.
- **A part can hold more than the whole list shows.** A list has only its newest items within 1,000 and 400 KiB
  ([02](../../../../docs/specs/02-data-service.md), "Long lists"), and the filter comes before that. So the tasks of 7a can have older
  ones that the list of all tasks doesn't show any more. The asker may read all of them.

## Rules that these tests leave open

Their tests are in `../compare_more`. Run them with `cargo test -p yours-updates --test compare_more`.

| Rule | Tests |
|---|---|
| **Which row became which one** is known by its ID, or else by its words: the two have more words in common than each of them has with any other changed one of its kind, and no word has moved: if the two have lost one and the others have it more often now, or the other way round, nobody knows. A word that is gone everywhere or new everywhere is no question. **Only words that stand at the same place in their rows are the same word:** see "Which words are the same" below. If there is only one on each side, it is taken for the same one. If nobody knows, then what both sides change there is never the same | `an_id_says_which_of_two_equal_items_was_changed`, `a_mark_at_another_record_is_never_the_same`, `a_place_does_not_say_which_record_it_is`, `a_mark_does_not_go_to_the_row_that_took_over_the_words_of_its_own`, `a_change_in_another_save_is_never_the_same`, `a_changed_save_does_not_take_over_the_wish_of_another_one`, `a_value_that_only_one_save_has_lost_is_no_question` |
| **In a table the column belongs to the place of a word.** A column of the new rows is known by its words and not by its number alone: see "Columns" below | `the_column_belongs_to_the_place_of_a_word`, `a_column_is_known_by_its_words_and_not_by_its_number`, `unclear_columns_never_take_a_mark_to_another_row` |
| **Where nobody is asked although the mark stands at another record:** nobody wants that, and the tests only hold what happens today. KNOWN.md names these cases | `known_limits_where_nobody_is_asked` |
| **Something new belongs to what stands beside it.** If the other side has taken away or moved what stood right before it or right after it, nobody knows where it belongs. If the neighbour only changed, that is no question. A space or an empty line is no neighbour | `something_new_does_not_stay_without_what_stood_beside_it`, `a_mark_stays_with_its_record_in_a_flat_list`, `a_save_does_not_stay_without_the_one_beside_it` |
| **Two new things at one place of a page** may come in either order only if both are the same kind of element, such as two links in a menu. Otherwise one can be a mark and the other one a new record, and nobody knows at which record the mark belongs, so a person decides. An empty line, a dot between two links, a style and a script are neither of the two, but a star is a mark. If one side adds nothing else than these, there is no question, and of styles and scripts the wish's comes last. **Two cells of a table (`td`, `th`) are never of one kind,** even if one is empty: only its place says to which column a cell belongs, and each row could have the two in another order. **The price:** if both add a column at one place, a person decides about a right version too. The same if both add one set of several kinds, such as a label and a field each. Saves may come in either order, because a save says itself what it is about | `a_mark_at_a_new_record_is_for_a_person`, `a_new_column_on_both_sides_is_for_a_person`, `one_style_is_enough_for_the_wish_to_come_last` |
| **The price for saves:** where nobody knows, a person decides about a page, but nobody can look at a save, so it has failed. If a release drops or moves a save right beside one that the wish adds, a right version fails too, and so it does if values move from one save of a step to another one and the wish changes these saves. No new try repairs that | `a_save_does_not_stay_without_the_one_beside_it`, `a_change_in_another_save_is_never_the_same`, `a_changed_save_does_not_take_over_the_wish_of_another_one` |
| **One read can be of several people or classes.** It is right only if it is right for each of them. And if several right reads are missing, the worst one counts: a list that is read in pieces doesn't hide one that is gone | `a_read_of_several_is_right_only_if_each_of_them_is`, `of_several_missing_reads_the_worst_one_counts` |
| **How often something is there:** at most as often as in the one of A+ and B that has it more often, and at least as often as in the other one. So what the new app does by itself now is not done twice | `what_both_change_is_for_a_person`, `a_save_that_the_new_app_does_by_itself_now_is_not_done_twice`, `a_save_that_both_still_do_is_not_lost` |
| **All that is looked at on one page has a limit.** Each list has one of its own, but a page can have many lists, and they can stand inside each other. So the pairs of items, the words and the letters count for the whole page, with the parts that all pages share. Each style file and the saves of a step have such a limit of their own. Above the limit nobody finds out what is right there, and a person decides about each part of the page that both sides change, also if the version is right. It goes by a number and not by a clock, so the same pages always get the same answer | `a_page_with_too_many_long_lists_is_for_a_person` |
| **What a page runs, loads or opens by itself** can show anything, and nobody has recorded it: a script, a picture, a film, a refresh, what a style loads. If the version has it and the new app doesn't have it on this page, or not so often, a person decides. For that alone it never fails. What our policy blocks doesn't count, such as frames | `what_nobody_has_recorded_is_never_the_same`, `what_the_new_app_does_by_itself_is_no_question`, `what_a_style_file_loads_is_never_the_same_either` |
| A part that all pages share is compared on its own only if it is surely the same one: there is one of it, and if an ID stood around it, it is the same ID. All others stay in their place, and the page is compared as a whole | `the_id_around_a_shared_part_says_whose_it_is`, `a_shared_part_is_not_known_by_its_number_alone`, `a_shared_part_that_is_there_twice_now_is_for_a_person` |
| Of two fields with one name the wish's comes last, because PHP takes the last one | `of_two_fields_with_one_name_the_wishs_comes_last` |
| **A name that nobody expects:** if the version names somebody of the test school at a step where neither A+ nor B does, it has failed, also if the name is only in the source | `compare_more/names.rs`, and `record/names.rs` for where the names come from |
| Headers are compared by their names, so their order means nothing | `headers_can_come_in_another_order` |

### Which words are the same

To know which row became which one, we count the words that two rows have in common. But a number can mean two things: the 7
of "Homework 7" is not the 7 of "7 January". So each word has a **way**: the names of all elements around it, from the row
itself to the one right around the word. The way also says if the word stands in a text, in a comment or in an attribute, and in
which attribute. Two words are the same only if their ways are the same too.

| A row of the old app | The way of its words |
|---|---|
| `<li><h2><a>Homework 7</a></h2>` | `li h2 a`, in a text |
| `<p><a title="soon">7 January</a></p></li>` | `li p a`, in a text. "soon" has `li p a` too, but in the attribute `title` |

**If the release has replaced exactly one way by a new one, the two count as one.** Otherwise a title would count for nothing as
soon as a release puts all titles into another element. We look at all changed rows of one kind together, and at texts, at
comments and at each attribute on its own. One way is replaced if exactly one way of the old rows is in no new row, and exactly
one way of the new rows was in no old row. In all other cases nobody knows which one became which, and each way stays what it is.

| Texts in the old rows | Texts in the new rows | So |
|---|---|---|
| Titles in `li b`, days in `li i` | Titles in `li h3`, days in `li i` | One is gone and one is new: `li h3` counts as `li b`, and "Homework 7" is the same in both |
| The same | Titles in `li u`, days in `li em` | Two are gone and two are new. No word of the old rows is in a new one |
| The same | A new line in `li em`, titles in `li h3`, days in `li i` | One is gone and two are new. Only the words in `li i` can be the same |

**Whether a word has moved is asked twice, with its way and without it.** If one of the two answers is yes, nobody knows which row
is which. In both examples every day moves by one:

- **Without it:** in the last line of the table only the days say which row is which. The new row of "Map" has the day that the
  old row of "Poem" had. But the word "Poem" is in another new row, so it has moved, although its way is a new one.
- **With it:** "Homework 4" was due on 5 January and "Homework 6" on 4 January. The new row of "Homework 6" has the day that
  "Homework 4" had. The 4 of the title has moved to another row, but without the ways nobody sees that: the others had a 4 as a day
  before, and have one in a title now.

**The price:** if a release changes the elements of its rows in more than one place, a person decides more often.

### Columns

All cells of a row are a `td`, so their names alone would make the 7 of a title and the 7 of a day the same word again. Here the wish
has marked "Homework 7", and the release moves every day by one:

| | Title | Day | State |
|---|---|---|---|
| Old rows | Homework 6 | 6 January | Open |
| | Homework 7 | 6 January | Open, **soon** |
| New rows | Homework 6 | 7 January | Open |
| | Homework 7 | 7 January | Open |

Without the columns, the old row of "Homework 7" has more words in common with the new row of "Homework 6" (Homework, 6, 7, January,
Open) than with its own. So the way of a word in a `td` or `th` has the column too.

**The number of a column doesn't say which one it is.** If a release puts a new column in front, each old one gets another number, and the
old days would be compared with the new titles. So the words of all changed rows together say it:

1. **The old and the new column with the most words in common are the same one,** then the next two, and so on. What is left over is gone
   or new.
2. **If two fit equally well, nobody knows which row is which,** and a person decides. One example is a new column that names the next
   task: it has the same words as the titles.
3. **But if the columns with words have the same numbers as before, and each one fits its own place as well as any other, all of them
   have stayed.** Without this, two columns with days would often be such a case.

**The price:** if a release adds a column with the same words as another one, a person decides about every mark in that table, unless its
rows have IDs. It is more often so if every cell has the same class, because then all columns have a word in common: in 11,318 random
tables of that kind, 5,889 right marks were "the same" without this rule, and 4,681 are with it. The class app has no such table.
If a release puts the text of every cell into another element, a person is asked as well, because then more than one way is replaced: of
2,034 such right marks in our random tables, 52 were "the same" without this rule, and 1 is with it.

**Each cell counts as one column,** also if it spans several columns (`colspan`) or several rows (`rowspan`). What stands after it, or in
the rows below it, then has a smaller number than the rest of its column. With `rowspan` a mark can still stand at another row, but
rarely.

## The planted faults

`evidence.rs` has a small recording for each line of [faults.md](../../../../evidence/plans/faults.md), written by hand.
How many a real update shows is measured later (#53).

| Verdict | Planted faults | Harmless changes |
|---|---|---|
| Failed | F04, F06 to F12, F15, F21, F26, F27, F29 | H10, H12, H13, H21, H22, H23: **false alarms** |
| Silent, and failed when a second round ends there too | F22: the class app says 502 | none |
| A person decides | F01 to F03, F05, F13, F14, F16 to F20, F23 to F25, F28, F30 | H03, H08, H09, H11, H14 to H20, H24, H25, H27, H28, H30 |
| Same | none | H01, H02, H04 to H07, H26, H29 |

### What a page can't show

| Lines | Why not | Where it shows |
|---|---|---|
| F07 to F12, F15, F27, H05, H10 to H13 | What was saved or read is not on the page. A page can also claim it, as in F10 | In the saves and reads that our own data service wrote down |
| F04 | On a page that the wish changes, a person would only be asked, as about the right version | In a read that is missing for whoever is not in the check |
| F03, H15 | The source of the page is as it should be | In the style files |
| F21, H21, H22, H23 | The page only looks different. That the journey can't go on shows when somebody tries | In whether the next step is possible |

### Journeys that these need

| Fault | The journey |
|---|---|
| F26, a fixed answer | The teacher opens "who handed in". A pupil on that list hands in. The teacher opens it again |
| F29, a failure that looks like nothing | One read of the data service fails on purpose, the same one in all five worlds. `Observations` in core has no way to ask for that yet |
| F04, works for only one user | The same steps once more as another person with this wish |
| F18, another order at each visit | The same page twice |
| F19 and F20, records from before | A person who had records before the update |

## What the recorder has to deliver

- **A page for every planned step in every world.** If a step can't be done in a world, it opens the address where the step
  ended with the wish, or without it if the wish took it away, and sets `possible` to false. Otherwise a wish with a page
  of its own would never have anything to compare with. The [journey contract](../../../../contracts/journey/README.md) has
  the whole rule.
- The style files of each page whole, also those that another one imports.
- A page over the router's limit as one that is too much here too. `visit` gives none then (`TooLarge`), and a missing step
  would be unsure each time.
- A step without a page as `NotShown` or `NoAnswer`, with the operations that are known. If there are none, that proves
  nothing.
- Only the headers that count, and the same fixed time for every world.
- Every operation as the data service wrote it down. A field with a default has to be in it with the value that was used,
  also if nobody sent it: the comparison doesn't know defaults.

## Limits

- **F29 is published as missed.** No normal journey shows a failure that looks like nothing. The comparison would notice it,
  as `evidence.rs` shows, if a read failed on purpose.
- **Spaces that only a style makes visible don't count.** In the class app that is `.prose`, with the line breaks in a
  message or a piece of work.
- Of what the parser drops we compare only how often. Two pages that drop other things equally often are the same, and what
  stands in or after a `frameset` isn't counted at all.
- What stands behind an address is not compared. If the new app loads the same picture or script on this page, we don't see
  that the version has put something else there.
- Of a read we only know whose data it was as far as the request says it. The list of handed-in work names its task and not
  the class, so the work of another class shows only on the page.
- The list of renames can't say that a field is gone. A wish that saved such a field fails.
- The address where a step ended is not compared. It shows in its page, and a new number in it is harmless (H28).
- Noise is excused in the whole part of the page that it is in, and not only at its place. A person sees that part.
- A style file that gets another address with the release is another file. A wish that changed the old one then fails.
- Not decided, so both answers pass these tests: a read that the wish made needless and that the new version still does, and
  something that the wish takes away and the release changes. The code takes the strict one: the first has failed, and the
  second is never the same.
- Not decided either: the wish reads the tasks of 7a, the new app now reads all tasks on this page by itself, and the version
  uses those. It has everything that it needs, and still a read is missing, so it has failed until now.
