# W1-12: the tests for the `control` program

From work package W1-12, docs/ARCHITECTURE.md ("Settings", "Watching it run", "Failure rules"), specs 02 and 03, and
`contracts/class-app-v1`. Everything runs on fakes. Connections are in memory and tokio's clock stands still until
everything waits, so there are no sleeps in real time. Only `program.rs` starts a process and uses sockets.

Levels: **rule** calls one part directly, **shell** runs both listeners in memory, **program** starts the binary.

| Rule | Test | Level |
|---|---|---|
| **W1-12:** starts with `offline`, without keys or virtax | `the_offline_profile_starts_answers_a_page_and_stops` | program |
| **W1-12:** a wrong setting is named | `settings::every_missing_field_is_named`, `every_wrong_value_is_named`, `an_unknown_field_is_named`; `a_wrong_start_names_the_setting` | rule, program |
| **W1-12:** the data endpoint accepts only the doorman | `data::only_the_doorman_is_answered`, `serve::pages_and_data_have_their_own_listeners` | rule, shell |
| **W1-12:** background work stops cleanly | `work::a_stop_waits_for_the_work_to_end`, `work_that_does_not_listen_is_dropped_after_the_limit`, `nothing_is_started_again_during_a_stop`; `jobs::a_stop_ends_the_running_job_and_starts_no_other` | rule |
| **W1-12:** and starts again after a crash | `work::work_is_started_again_after_an_error_and_after_a_panic`; `jobs::a_restart_goes_on_with_the_jobs_that_wait` | rule |
| **Settings:** one typed struct, two committed profiles | `settings::the_offline_profile_needs_no_keys_and_asks_for_none`, `the_live_profile_gets_its_secrets_from_the_environment` | rule |
| `school` picks what a new live database begins with (spec 07) | `settings::a_profile_can_ask_for_the_school_of_the_demo`, `school::offline_begins_with_the_school_of_the_profile`; `live-database.sh` for `first-database` | rule, program |
| A field that is there twice, restarts that never run out | `settings::a_field_that_is_there_twice_is_named`, `every_wrong_value_is_named`, `the_shortest_window_that_can_fill_and_an_address_without_a_port_are_fine` | rule |
| A secret that is not text is wrong, not missing | `a_secret_that_is_not_text_does_not_fit` | program |
| Secrets only from the environment, never shown | `settings::a_missing_or_wrong_secret_is_named_and_never_shown`, `an_unknown_field_is_named` (a secret in the file) | rule |
| `live` never starts with fakes | `settings::live_without_its_database_does_not_start_with_fakes`, `every_missing_field_is_named` (`profile`) | rule |
| Each way to the AI has all that it needs, and `off` has nothing | `ai::it_is_off_in_our_profile_and_then_nothing_else_is_said_about_it`, `each_way_gets_what_it_needs_and_no_secret_is_shown`, `every_field_of_a_way_is_needed_and_looked_at`, `the_secret_of_a_way_is_named_when_it_is_missing` | rule |
| A personal sign-in makes wishes only on this computer | `ai::claude_makes_wishes_only_where_nobody_else_comes` | rule |
| The client that is asked is the one of the settings | `ai::the_client_that_the_settings_describe_is_the_one_that_is_asked` | program |
| `offline` connects to nothing | `the_offline_profile_starts_answers_a_page_and_stops` reads the sockets of the process; `an_unknown_field_is_named` | program, rule |
| **Doorman:** its key, once and whole | `data::only_the_doorman_is_answered` | rule |
| The machine is named exactly once | `data::a_machine_is_named_exactly_once` | rule |
| The endpoint is on this server's local address only | `settings::every_wrong_value_is_named` (`data_address`) | rule |
| It is not on the public listener, and has no pages | `serve::pages_and_data_have_their_own_listeners` | shell |
| **Contract:** every operation and its status | `data::every_read_gives_what_the_store_says`, `every_create_answers_201_and_a_repeat_gets_the_same_answer`, `small_records_are_put_and_deleted`, `two_steps_are_two_saves` | rule |
| Strict headers, bodies, addresses and methods | `data::the_headers_of_a_save_are_strict`, `the_body_of_a_save_is_strict`, `addresses_and_methods_that_the_contract_does_not_have_are_refused`, `a_read_has_no_body_and_no_save_headers_and_a_delete_no_body` | rule |
| **Contract 2:** its operations, statuses and fields, and none of the other contract's | `contracts::*` | rule |
| One refusal for everything | `data::what_access_or_the_store_refuses_is_the_same_refusal`, and every refused case above | rule |
| Also for a body that is too large, broken or never whole, and for a panic | `refusals::a_body_that_does_not_come_whole_gets_the_same_refusal`, `a_data_request_that_panics_gets_the_same_refusal` | shell |
| The key comes before the body | `refusals::without_the_key_the_body_is_not_read` | shell |
| An uncertain save reaches the router, not the machine | `data::a_save_without_an_answer_is_told_to_the_router_and_not_to_the_machine` | rule |
| It waits for no commit of somebody else in the ledger | `held_commit::a_data_request_is_answered_while_the_commit_of_somebody_else_stands_still`, `a_page_is_not_refused_its_data_because_an_update_writes`, on the real ledger | rule |
| At most 1 MiB in and 5 MiB out | `serve::a_body_may_have_one_mebibyte_and_no_more`, `data::an_answer_over_five_mebibytes_is_refused_and_not_cut` | shell, rule |
| A body that never ends, or comes too slowly, on the public side | `serve::a_body_that_never_ends_is_cut_at_the_limit`, `a_body_that_comes_too_slowly_is_given_up` | shell |
| **Addresses:** each site only on its own | `hosts::each_address_reaches_its_own_site_and_no_other`, `serve::one_connection_can_carry_several_requests` | rule, shell |
| Unknown, missing or two hosts | `hosts::a_host_that_is_not_ours_gets_an_empty_404`, `a_target_that_names_another_host_is_refused` | rule |
| **Work:** a limit on restarts, and a pause | `work::work_that_goes_on_failing_is_given_up_and_the_rest_goes_on`, `old_failures_do_not_count`, `there_is_a_pause_before_the_next_start`, `work_that_is_done_is_not_started_again` | rule |
| Jobs: once, in order, not while the gate is closed | `jobs::jobs_are_done_once_and_oldest_first`, `a_job_that_cannot_be_done_waits_and_holds_up_nobody`, `no_job_starts_while_the_gate_is_closed`, `a_database_that_fails_once_loses_no_job` | rule |
| A job that never ends has a limit | `jobs::a_job_that_never_ends_holds_up_the_others_only_until_its_limit` | rule |
| **Limits:** silent, slow and endless heads | `limits::a_head_that_does_not_come_ends_the_connection`, `a_head_that_never_ends_is_cut` | shell |
| So many connections, and the next one waits | `limits::silent_connections_do_not_close_the_door_for_long`, `only_so_many_requests_run_at_once` | shell |
| An answer that nobody takes | `limits::an_answer_that_nobody_takes_is_given_up` | shell |
| Nothing hides behind a chunked request | `serve::nothing_is_read_after_a_chunked_request`, `a_hidden_second_request_never_arrives` in `tests/router/bytes.rs` | shell |
| An address that isn't ours costs nothing | `serve::an_unknown_host_is_answered_before_the_body` | shell |
| **Together:** two people, two versions and a save, a trial on `try.` | `together::two_people_see_two_versions_and_a_save_arrives`, `a_trial_opens_on_its_own_address_only`, `without_a_session_there_is_no_frame` | shell |
| The router hears from Access that a save is uncertain | `together::an_uncertain_save_shows_our_page_and_the_text` | shell |
| Our page also where the router never got the request, or panicked | `together::a_save_that_is_too_large_gets_our_page`, `a_panic_gets_our_page_and_a_save_is_called_uncertain` | shell |
| The scheme and port that visitors see | `together::visitors_are_told_the_port_that_we_really_have`, `settings::only_names_on_this_computer_do_without_a_certificate` | rule |
| **Stop:** an answer is sent to its end or counted, half a request is not waited for | `limits::a_stop_waits_until_an_answer_is_sent`, `an_answer_that_a_stop_cuts_off_is_counted`, `a_stop_does_not_wait_for_half_a_request` | shell |
| **Stop:** running requests end, with their data | `serve::a_stop_lets_running_pages_end_with_their_data` | shell |
| No new requests, no waiting for idle connections, one limit | `serve::a_stop_takes_no_new_requests`, `a_stop_without_requests_is_done_at_once`, `a_stop_has_one_time_limit_for_everything` | shell |
| One bad connection or request harms no other | `serve::a_failed_accept_does_not_close_the_door`, `a_request_that_panics_harms_no_other`, `a_visitor_who_leaves_ends_the_request` | shell |
| **Logs:** why work failed, and once that it was given up | `work_that_is_given_up_is_named_once_with_its_reason` in `work_log.rs`, a process of its own | rule |
| **Logs:** the reason and the machine once the key was right, but no key, pass, content or claimed machine | `the_log_names_the_reason_and_holds_no_key_pass_or_content` in `log.rs`, a process of its own | rule |
| **Logs:** nothing from `html5ever` and its helpers, which write down the words of a page | `the_words_of_a_page_never_reach_the_log` in `quiet_log.rs`, a process of its own | rule |

## Not proved here

- That the doorman reaches the server's local address on virtax, and its two `WhoIs` calls (W1-4, live).
- A real browser: `together.rs` plays one with the headers and cookies that we know of (W1-16).
- The comparison of the keys in constant time. Use a library's comparison and let a reviewer check it.
- A real database: nothing here runs on Postgres or SQLite. When the adapters are wired in, `live` needs a live test.
- Compare and repair at start (W2-10). What the router does with a request is in `tests/router`.
- Many connections from one visitor or one machine: the limit counts all of a listener together. The doorman has
  to hold back each machine.
