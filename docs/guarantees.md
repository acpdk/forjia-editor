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
| Nothing that an agent asks is answered for the person, and stopping refuses it | `nothing_is_answered_until_the_person_does`, `stopping_refuses_what_was_waiting`, `a_person_asks_and_answers_with_what_the_agent_wants_to_do_in_sight` |
| What a person approves is what they saw: whole, or marked as cut, with nothing hidden in it | `what_a_question_shows_does_not_change_while_it_waits`, `what_would_hide_part_of_a_command_is_seen`, `a_text_over_the_limit_says_that_it_is_cut`, `a_command_is_shown_whole` |
| An agent that fails says why, and one that is closed leaves nothing running on Linux and macOS | `an_agent_that_dies_tells_its_last_words`, `closing_ends_an_agent_that_never_answers_and_what_it_started` |
| Every text can be read in the light and the dark theme | `every_text_can_be_read_in_both_themes` |
| Closing a game leaves nothing running | `both_threads_end_when_the_game_is_closed` |
