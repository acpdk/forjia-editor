# Guarantees

What must never break, each with the tests that prove it. `ci-fast` fails when a row names none.

| Guarantee | Tests |
|---|---|
| A file that is missing, damaged or half written leaves the last good state on the screen, and the window says which one | `a_plan_that_is_half_written_leaves_the_last_good_one`, `says_what_is_wrong_and_goes_on` |
| A board that cannot be read, or that a newer editor wrote, is never written over | `a_file_that_is_no_board_or_is_newer_is_never_written_over` |
| A change to the board keeps what another program wrote in the same file | `an_edit_keeps_what_an_agent_wrote_meanwhile` |
| A board never grows into a file that the editor cannot read | `a_board_never_grows_into_a_file_that_cannot_be_read`, `a_board_over_its_limits_is_refused_and_one_at_them_is_not` |
| Moving and drawing are saved at once, and can be undone | `what_the_person_left_is_there_after_closing`, `a_card_goes_where_the_person_drops_it_and_undo_takes_it_back`, `the_pencil_draws_from_where_it_was_pressed_and_the_drawing_is_saved` |
| Every task of the plan is on the board once | `every_task_is_there_once_and_none_covers_another` |
| Only a game made with ForjIA Engine opens, and any other folder gets a reason | `only_a_game_made_with_forjia_engine_opens`, `a_folder_that_is_no_game_says_why` |
| A huge file or a program that hangs does not hang the editor | `a_file_over_the_limit_is_refused_without_reading_it_whole`, `a_yaml_that_grows_when_it_is_read_is_refused`, `a_program_that_never_answers_is_stopped` |
| Nothing that an agent asks is allowed for the person, and stopping refuses it and what is asked after | `nothing_is_answered_until_the_person_does`, `stopping_refuses_what_was_waiting`, `what_is_asked_after_stopping_is_refused_without_the_person`, `a_person_asks_and_answers_with_what_the_agent_wants_to_do_in_sight` |
| What a person approves is what they saw: whole, or marked as cut, with nothing hidden in it | `what_a_question_shows_does_not_change_while_it_waits`, `what_would_hide_part_of_a_command_is_seen`, `a_text_over_the_limit_says_that_it_is_cut`, `a_command_is_shown_whole`, `a_change_to_a_file_shows_what_goes_and_what_comes`, `letters_that_the_font_lacks_are_told_apart` |
| What does not fit in the window can be allowed only after its end was in sight, and what says nothing cannot be allowed | `what_does_not_fit_can_be_allowed_only_after_its_end_was_in_sight`, `a_long_title_leaves_the_answers_in_the_window_and_has_to_be_read_too`, `a_question_that_says_nothing_can_only_be_refused` |
| A click or a key answers only the question that the person was looking at | `one_click_or_a_held_key_answers_one_question`, `a_click_that_began_on_another_question_answers_nothing`, `a_question_that_has_just_appeared_cannot_be_answered_yet` |
| A game with known settings for agents starts one only if the person says that they trust it | `a_game_with_orders_for_agents_starts_one_only_if_the_person_trusts_it`, `the_orders_that_a_game_brings_for_agents_are_found` |
| A `PATH` with a relative folder never takes a program from the folder of a game | `a_relative_folder_is_not_looked_at_and_a_file_that_cannot_run_is_no_program` |
| An agent that fails says why, and one that is closed ends in a few seconds with the programs of its group, on Linux and macOS | `an_agent_that_dies_tells_its_last_words`, `closing_ends_an_agent_that_never_answers_and_what_it_started`, `closing_ends_an_agent_that_does_not_listen_or_does_not_stop_talking`, `an_agent_that_was_closed_before_the_game_is_waited_for_too` |
| A level is shown as finished or failed only when ForjIA says it, and with no verdict when it gives none | `each_level_has_the_verdict_of_forjia`, `levels_that_are_not_known_leave_the_stages`, `a_level_has_the_verdict_of_forjia_and_none_when_it_gives_none`, `the_card_of_a_level_says_what_forjia_proved` |
| Every agent is told that each message is one request, and the button to go on sends only the words that ForjIA knows for it | `every_agent_is_told_that_each_message_is_one_request`, `the_person_goes_on_with_the_game_and_keeps_what_they_were_writing`, `a_game_is_gone_on_with_only_when_something_is_missing`, `an_agent_goes_on_by_itself_only_where_forjia_holds_it` |
| Every text can be read in the light and the dark theme | `every_text_can_be_read_in_both_themes` |
| The editor says that a play repeats the same only if it ended in the same tick with the same world | `a_play_is_the_same_only_with_the_same_ticks_and_hash`, `says_that_a_play_repeats_the_same_only_when_it_does` |
| The person pauses, goes tick by tick and closes the game, and what they played is saved | `a_play_is_paused_goes_on_tick_by_tick_and_is_saved_and_repeated`, `the_person_pauses_goes_tick_by_tick_and_closes`, `leaving_closes_the_game_which_saves_its_play` |
| A game that hangs, fails or cannot be opened does not hang the editor, and the window says why | `a_game_that_does_not_close_is_stopped`, `a_game_that_goes_away_or_fails_says_so`, `what_a_game_started_does_not_hold_the_editor`, `what_a_program_started_does_not_hold_its_answer`, `a_game_that_floods_does_not_fill_the_memory_and_its_end_arrives`, `what_gets_the_game_ready_can_be_cancelled_or_be_missing`, `says_why_there_is_no_play` |
| Closing a game leaves nothing running | `both_threads_end_when_the_game_is_closed` |
| What the person points at goes with one request, and they see all of it before they send it | `what_is_clicked_in_the_game_goes_with_the_request_once`, `the_person_can_mean_another_thing_that_was_there_or_none`, `a_task_of_the_board_goes_with_the_request`, `what_the_person_points_at_comes_with_its_scene_and_its_tick`, `what_the_person_points_at_arrives` |
| The names of a game cannot pass for words of the person | `the_names_of_a_game_do_not_pass_for_words_of_the_person` |
| The window offers to point only at a game that says what is clicked | `a_game_that_does_not_say_what_is_clicked_does_not_ask_for_it` |
| A game that goes on does not change what a request is about, and what was pointed at is not lost when the agent is gone | `a_game_that_goes_on_does_not_point_by_itself`, `what_was_pointed_at_waits_for_another_agent_when_this_one_is_gone` |
