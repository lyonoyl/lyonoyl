# Defenses

Every defense Lyonoyl Mail has, each beside what holds it: a test that fails without it, or a file that refuses its absence—`scripts/check-layering.sh` for the rules a test cannot hold, and `scripts/preflight.sh`, which runs both before every commit. A test named here is a Rust test unless a test file is named instead. `src/app/defenses.test.ts` fails when a row names a test or a file the tree no longer has. What each defense is against, and what is not covered, is in [the threat model](threat-model.md).

## A message cannot run code

| Defense | Held by |
| --- | --- |
| A message's HTML is cleaned in Rust, and the window parses none of it | `scripts/check-layering.sh`, `no_message_in_the_corpus_produces_anything_that_runs`, `a_message_written_only_in_html_still_gets_a_preview_and_it_is_text` |
| The body reaches the frame only through the application's own scheme, never as text across IPC and never through `srcdoc` | `scripts/check-layering.sh`, `every_answer_carries_the_headers_that_make_it_safe_to_look_at` |
| Every answer of that scheme carries its own policy: no script, no network, no frame, nothing but its own pictures | `the_policy_says_no_to_everything_and_spells_out_the_three_style_directives`, `what_is_not_a_document_is_served_under_a_policy_that_permits_nothing` |
| Every message is drawn in one frame, `<iframe sandbox="" referrerpolicy="no-referrer">` with no `allow-*`, in the reader and beneath a message being forwarded alike | `src/features/message-reader/MessageBody.test.tsx`, `src/features/composer/ForwardedOriginal.test.tsx`, `scripts/check-layering.sh` |
| The application's own policy is never `null`, in development too, and lets no frame or picture from the web in | `scripts/check-layering.sh` |
| Each render answers to a name of its own, 32 random bytes, only while its message is open | `names_are_never_shared_between_renders`, `a_name_answers_while_the_message_is_open_and_not_after` |
| A script cannot be put into every frame, under any of the names Tauri ships that ability under | `scripts/check-layering.sh` |
| The window holds exactly the permissions it uses, and none by default | `src/shared/ipc/capability.test.ts` |
| A link opens only after its real address is shown, read by the same parser that opens it | `the_host_a_person_is_asked_about_is_the_host_that_opens`, `an_address_nothing_can_read_is_not_offered` |
| An address written alone in text opens only as `mailto:` and the address itself, a name of ASCII letters, digits and `._+-` and a domain of letters, digits, dots and hyphens, so it carries no header and no second address | `every_shared_example_is_found_as_written_and_opens_what_it_says`, `src/shared/ui/links.test.ts` |
| A link in a message's text is drawn left to right and set apart, so a character that turns text around cannot show one address over the one that opens | `an_address_after_a_character_that_turns_text_around_is_drawn_as_it_opens` |
| An address a message names is shown without the characters that turn text around, so one built for them cannot read as somebody else's | `an_address_is_shown_without_the_characters_that_turn_text_around` |
| `unsafe` Rust stands in one file, for one call into AppKit | `scripts/check-layering.sh` |

## The mail is not lost

| Defense | Held by |
| --- | --- |
| Mail is removed here only on the server's exact report, within a window it listed whole, or with a folder a whole listing of the account's mailboxes leaves out; an answer cut short removes nothing | `unknown_never_deletes`, `a_window_bounds_what_a_listing_can_delete`, `a_listing_refused_halfway_removes_nothing`, `a_listing_cut_off_by_the_connection_ending_removes_nothing`, `a_mailbox_missing_from_a_whole_listing_goes_with_its_copies_and_its_messages_stay` |
| A mass deletion in a large folder is put to the person first | `a_mass_deletion_in_a_large_folder_is_referred_to_the_user` |
| A folder the server renumbered is read again rather than emptied | `a_changed_generation_forces_a_resync_instead_of_deletions`, `a_mailbox_that_renumbered_is_not_read_by_a_number_from_before` |
| A removal reported for the folder being closed is never applied to the next | `what_left_one_mailbox_is_not_taken_for_what_left_the_next` |
| A message is named by an id of its own, never by the number a server gave it | `a_message_has_no_uid_column` |
| What arrives is written together with how far the folder was read, in one transaction | `arrivals_are_applied_together_with_the_new_cursor` |
| Drafts, the outbox, and the settings are written with `synchronous = FULL`, and every write begins `IMMEDIATE` | `applies_pragmas_to_every_pooled_connection`, `scripts/check-layering.sh` |
| A message is in the outbox before the call that wrote it answers | `a_message_is_committed_before_the_call_that_wrote_it_answers` |
| A message a server took is never handed over again | `a_message_is_taken_to_be_handed_over_once`, `a_message_a_round_took_and_never_finished_is_never_handed_over_again` |
| A message the outbox gives back returns to the drafts whole, with its files | `a_message_that_came_back_brings_the_files_it_carried`, `a_message_comes_back_whole_or_not_at_all` |
| What is being written is kept as a draft when the application ends | `a_note_is_written_down_as_a_draft_when_the_application_ends` |
| A connection opened to read cannot change a mailbox, whatever command it is handed; a mailbox is made, renamed, or deleted only over a connection opened for that one change a person asked for, which changes no message and opens no mailbox, not even to read it; and no connection names a message by its position or expunges one it did not name | `a_command_that_changes_the_server_never_leaves_the_machine`, `nothing_may_replace_a_message_whatever_it_was_opened_for_or_names_it_by`, `a_connection_opened_to_read_opens_a_mailbox_only_to_read_it`, `only_a_connection_opened_to_arrange_makes_renames_or_deletes_a_mailbox`, `a_connection_opened_to_arrange_changes_no_message_and_opens_no_mailbox`, `even_a_connection_opened_to_act_may_not_name_a_message_by_its_position`, `a_bare_expunge_is_refused_on_every_connection_there_is`, `scripts/check-layering.sh` |
| A folder name never ends the command that carries it and begins another: it goes to the server quoted, in the protocol's own spelling for names, where every character outside printable ASCII is written as printable text, and a quoted name no line can carry sends nothing; a name holding a control character is refused before that, since nobody could tell it from the name without one | `a_line_break_or_another_control_character_is_no_part_of_a_name`, `a_name_no_line_can_carry_sends_nothing`, `a_quote_or_a_backslash_in_a_name_is_quoted_as_the_protocol_quotes_it` |
| Only a folder the server does not mark for a purpose is renamed or deleted, never the inbox, nor the inbox handed to the server under another spelling; and a folder is not deleted while a message is still on its way out of it, whose filing is sent at once instead | `the_inbox_and_a_folder_the_server_marks_are_never_renamed_or_deleted`, `the_inbox_is_neither_renamed_nor_deleted_whatever_it_is_spelled_like`, `a_folder_a_message_is_still_leaving_is_not_deleted_and_the_message_goes_at_the_next_push`, `a_filing_out_of_a_folder_the_server_has_not_carried_out_holds_its_deletion_back`, `a_delete_waiting_or_sent_back_to_be_found_holds_a_folders_deletion_back_and_a_flag_does_not`, `a_filing_out_of_a_folder_held_back_for_a_moment_is_due_again_once_hurried` |
| A folder is deleted from its server only once its name is typed, under the sentence saying its messages go with it, and the panel can be neither cancelled nor left once the server is asked | `src/features/mailbox-tree/DeleteFolder.test.tsx` |
| On a pass, a folder leaves this device only when a whole listing from its server leaves it out, never on a listing cut short or one without the inbox, and its messages stay until the pass has read every other folder | `a_list_of_folders_cut_short_is_no_list_of_folders`, `a_mailbox_missing_from_a_whole_listing_goes_with_its_copies_and_its_messages_stay`, `a_listing_without_the_inbox_removes_nothing`, `what_a_folder_gone_from_the_listing_took_is_kept_while_another_cannot_be_read` |
| A folder with another inside it is deleted on no server, so nothing inside it goes with it and no name is left behind over the rest: the server is asked what is inside it right before, and one that will not say is asked to delete nothing. The places inside it that hold nothing, which the sidebar never shows, are deleted before it, the deepest first, and one the server will not delete keeps the folder where it is | `a_folder_with_another_inside_it_is_deleted_on_no_server`, `a_folder_below_a_place_inside_a_folder_holds_its_deletion_back`, `places_inside_a_folder_that_hold_nothing_go_before_it_the_deepest_first`, `a_place_the_server_says_is_gone_already_is_passed_over`, `a_place_the_server_will_not_delete_keeps_the_folder_where_it_is`, `names_a_pattern_answers_for_are_neither_the_folder_nor_inside_it`, `a_server_that_cannot_say_what_is_inside_a_folder_is_asked_to_delete_nothing`, `a_folder_is_made_renamed_with_what_is_inside_it_and_deleted_on_a_real_server` |
| A folder this device has read is renamed or deleted only while the server's mailbox under its name is the one it read, so a folder made again elsewhere under the same name is never changed in its place; and a folder the server no longer has under its name is refused rather than taken for deleted, since one renamed elsewhere still holds its mail | `a_rename_and_a_deletion_name_the_reading_this_device_has_of_the_folder`, `a_folder_made_again_under_its_name_is_neither_renamed_nor_deleted`, `a_server_that_cannot_say_which_mailbox_a_name_is_is_asked_to_change_nothing`, `a_folder_the_server_has_no_longer_under_its_name_is_refused_and_left_to_the_pass` |
| A folder renamed here takes the folders inside it along to its new name, each keeping its messages and how far it was read; on a server that divides no names, it is renamed alone | `the_folders_inside_a_renamed_folder_are_renamed_with_it_and_keep_everything_else`, `the_folders_inside_a_renamed_folder_go_on_under_its_new_name`, `a_server_that_divides_no_names_renames_the_folder_alone`, `a_rename_says_what_the_server_divides_names_by_and_nothing_where_it_divides_none` |
| A change to a folder holds its account for as long as it takes, so no read of the account runs beside it, and a listing taken before the change is never recorded after it | `src-tauri/src/commands/folders.rs` |
| A move or a delete reaches only a folder of the message's own account | `a_folder_is_only_what_it_is_for_inside_the_account_that_owns_it`, `a_move_is_refused_whole_into_another_accounts_folder_or_one_that_means_something_else` |
| A move, or a deletion to the trash, that the server was told of out of a folder a listing has since left out is taken as done only once the message is found where it was going: one not found there, or whose destination is gone too, is shown to the person, and while the server cannot say, it waits | `a_move_told_from_a_folder_since_gone_is_done_once_it_is_found_where_it_was_going`, `a_move_told_from_a_folder_since_gone_and_not_found_where_it_was_going_is_shown`, `a_move_told_from_a_folder_since_gone_that_cannot_be_looked_for_is_shown_without_asking`, `a_move_told_from_a_folder_since_gone_waits_while_the_server_cannot_say`, `a_move_whose_folder_is_gone_is_looked_for_where_it_was_going`, `a_destination_the_server_will_not_open_leaves_the_move_untold` |
| A notification's buttons act only on the message it shows, and a press counts only for a button that notification carried | `a_notice_that_shows_nothing_of_the_message_offers_nothing_to_do_with_it`, `a_press_is_taken_only_for_a_button_the_notice_carried`, `a_press_that_is_not_a_button_puts_nothing_away` |
| A notification's trash button asks for the delete the window's own trash button asks for, which never deletes for good: with nowhere to keep the message, it stops instead | `move_to_trash_asks_for_the_delete_the_windows_own_trash_button_asks_for`, `deleting_to_the_trash_needs_somewhere_to_put_it` |
| A press on a notification asks for nothing once its message has left the folder the notification saw it in, or once its account has nowhere to put it | `a_message_no_longer_where_the_notice_saw_it_is_left_alone`, `a_place_the_account_no_longer_keeps_asks_for_nothing` |
| A notification's buttons do nothing until the Mac is unlocked | `every_button_asks_for_the_mac_to_be_unlocked` |
| The words the window hands a notification are each one short line with no control character | `what_is_not_one_line_of_words_is_refused` |
| The folders the window hands the menu bar's Move To are folder numbers it could have named, at most ten thousand, and a name that is not one line of text with no control character never reaches the menu | `a_folder_the_window_could_not_have_named_refuses_the_whole_list`, `a_name_that_is_no_line_of_text_leaves_its_folder_out_and_the_rest_in` |
| A database a newer version wrote is refused, never set aside, and left byte for byte as it was, with the log beside it | `a_profile_a_newer_build_wrote_is_refused_with_its_own_code_and_left_alone`, `a_file_a_newer_build_wrote_is_refused_and_left_at_its_version` |
| A database another build wrote opens in this one, whichever library encrypted it, the write-ahead log included | `a_database_another_build_wrote_opens_in_this_one` |

## Secrets stay secret

| Defense | Held by |
| --- | --- |
| Passwords and the database key live only in the system's keychain, or on a Linux desktop without one in a file a master password opens | `scripts/check-layering.sh` |
| Every page of every database is encrypted, by the system's CommonCrypto on macOS and by OpenSSL built in on Windows and Linux, and a file opens only under the key it was written with | `a_file_does_not_open_under_a_key_it_was_not_written_under`, `the_databases_are_encrypted_by_the_library_this_system_is_built_with`, `scripts/check-machine.mjs`, `scripts/release-macos.sh` |
| Message bodies are sealed again inside that, under a key of their own | `another_key_does_not_open_it`, `bytes_that_were_never_sealed_do_not_open` |
| The data folder and its databases are this person's alone | `a_database_is_unreadable_by_anybody_else_from_the_first_run`, `the_data_directory_is_this_persons_alone_however_it_was_made` |
| What SQLite sorts stays in memory, and what it frees is overwritten | `keeps_what_it_sorts_in_memory_and_overwrites_what_it_frees` |
| A new key is never made over databases that exist | `a_store_that_says_it_holds_no_key_over_its_databases_is_not_given_one` |
| A secret moved in the keychain is written before the old item goes | `a_moved_secret_is_written_before_the_item_it_was_read_from_goes` |
| No library in the binary can log what it sends: logging is compiled out | `nothing_in_this_binary_can_be_made_to_write_down_what_it_sends` |
| The log holds numbers and words this build chose, never a word of a message | `nothing_a_message_wrote_reaches_the_journal` |
| A password crosses a connection in the clear only to this machine | `a_server_off_this_machine_set_to_plain_text_is_refused_before_anything_is_opened`, `plain_text_may_go_to_this_machine_and_nowhere_else` |

## Nothing leaks

| Defense | Held by |
| --- | --- |
| Pictures from the web load only when asked, and the frame itself reaches no network | `src/features/message-reader/MessageBody.test.tsx`, `the_policy_says_no_to_everything_and_spells_out_the_three_style_directives` |
| A picture is fetched by the core, naming the product alone, with no cookies and no referrer | `the_request_says_nothing_about_this_machine` |
| No address outside the public internet is asked, every redirect is judged again, and none leaves encryption | `every_address_that_is_not_the_public_internet_is_refused_by_the_shipped_client`, `a_redirect_to_this_machine_is_refused_and_nothing_is_sent_there`, `a_redirect_never_leaves_encryption` |
| An IPv4 address carried inside an IPv6 one is judged as what it carries | `an_ipv4_address_carried_inside_an_ipv6_one_is_judged_as_what_it_carries` |
| On macOS, checking a certificate fetches nothing the certificate names | `the_evaluation_is_made_to_fetch_nothing_before_it_runs` |
| A reply carries a bounded chain of references, and a message's boundary says nothing about anybody | `a_chain_that_fits_is_kept_whole_and_one_more_costs_the_name_after_the_oldest`, `a_message_with_a_file_is_cut_by_a_boundary_that_says_nothing_about_anybody`, `every_boundary_of_a_message_says_nothing_about_anybody`, `every_boundary_of_a_message_passed_on_says_nothing_about_anybody` |
| A sent message leaves nothing of itself on this device once its copy is filed | `a_message_whose_copy_is_filed_leaves_nothing_of_itself_behind_once_read_back` |
| A copy looks for an update only after a yes, at most once a day, and its request carries no version | `a_fresh_install_looks_for_no_update_until_somebody_says_it_may`, `a_copy_that_asked_recently_waits`, `the_manifest_and_its_seal_are_asked_for_naming_the_product_alone` |
| A server is greeted as `[127.0.0.1]`, and a message is named after its sender's domain, never the machine | `the_server_is_greeted_with_a_name_that_says_nothing_about_this_machine`, `a_message_is_named_after_the_sender_rather_than_the_machine` |
| Where an address's mail lives is answered here first, asking nobody | `an_account_here_at_the_same_domain_answers_before_anybody_is_asked`, `a_provider_this_build_carries_is_answered_without_asking_anybody` |

## Files

| Defense | Held by |
| --- | --- |
| A file is saved only through the system's dialog and opened only from a copy the core writes: no path comes from the window | `scripts/check-layering.sh` |
| A saved file's name is made rather than taken: every character that reorders text goes, and a name Windows keeps for a device is refused | `every_character_that_reorders_text_is_removed`, `a_name_windows_keeps_for_a_device_is_not_offered` |
| A saved file never keeps a leading dot | `a_space_between_the_dots_does_not_keep_one_of_them` |
| A saved file carries the mark of a download, on macOS and on Windows | `a_file_saved_out_of_a_message_carries_the_mark_of_a_download`, `a_file_saved_out_of_a_message_carries_the_mark_of_the_internet_on_windows` |
| A link under the chosen name is replaced, never written through | `a_link_under_the_chosen_name_is_replaced_rather_than_written_through` |
| A file's row shows its real name and size, not the type its sender declared | `a_file_crosses_as_where_it_sits_what_it_is_called_how_large_it_is_and_whether_it_opens` |
| A file opens only when its first bytes are a PDF or a picture, read as the message is drawn and again as it opens, never by its name or declared type | `what_runs_or_holds_other_files_does_not_open`, `a_header_almost_right_or_not_at_the_start_does_not_open`, `a_file_opens_when_its_own_bytes_are_a_document_of_pages_or_a_picture`, `a_program_called_a_pdf_is_not_opened_and_nothing_is_written` |
| The first bytes refuse a picture in HEIF whose first box says it is AVIF, however long the box says it is, and a Canon camera's raw picture | `a_picture_in_heif_that_says_it_is_avif_does_not_open_as_heic`, `a_first_box_whose_size_is_nought_or_one_is_read_as_far_as_it_goes`, `a_raw_picture_from_a_camera_does_not_open_as_a_tiff` |
| A name only takes opening away: other cameras' raw pictures stay files to save, and so does anything named as a message | `a_name_takes_opening_away_and_never_gives_it`, `a_raw_picture_from_a_camera_does_not_open_as_a_tiff`, `a_message_carried_inside_is_not_opened_whatever_its_bytes_begin_with` |
| A message carried inside another is told by what it is, offered under the name the row shows, and never opened, whatever it is called | `a_message_carried_inside_is_taken_out_as_the_listing_names_it_and_says_what_it_is`, `a_message_carried_inside_is_not_opened_whatever_it_is_called` |
| An opened file's copy is named for what its bytes are, so the system opens it with the program for that kind, and never under a name Windows keeps for a device | `any_other_name_is_given_the_ending_its_bytes_say_after_its_own`, `a_file_is_named_for_what_its_bytes_are_whatever_the_message_called_it`, `a_cut_that_would_leave_a_name_windows_keeps_for_a_device_leaves_none` |
| An opened file's copy is written in a folder of its own, marked as a download on macOS and Windows, and read-only with its folder; a copy the disk would not mark is not opened | `every_copy_is_written_in_a_folder_of_its_own_under_the_name_given`, `a_copy_carries_the_mark_of_a_download`, `a_copy_and_its_folder_are_read_only_and_the_folder_for_copies_is_its_owners`, `src-tauri/src/infrastructure/opening/mod.rs` |
| The folder for copies, and the folder above it, are written into only where each is a folder, not a link or a file, and on Unix the person's own, made theirs alone | `a_folder_for_copies_that_is_a_link_is_not_written_into`, `a_file_where_the_folder_for_copies_should_be_is_not_written_into`, `a_folder_above_the_copies_that_is_a_link_is_not_written_into`, `a_folder_above_the_copies_that_others_could_write_in_is_made_this_persons_alone`, `src-tauri/src/infrastructure/opening/mod.rs` |
| The copies held at once weigh at most eight messages together, each counting for at least 64 KiB, and the oldest go first; one opening writes at a time | `the_oldest_copies_go_first_once_the_copies_would_weigh_more_than_they_may`, `copies_of_a_few_bytes_are_bounded_by_their_number`, `the_copies_held_at_once_are_bounded_by_what_eight_messages_weigh_and_by_their_number`, `src-tauri/src/infrastructure/opening/mod.rs` |
| Every opened copy goes at the next start, and the sweep takes only what it made and follows no link | `the_start_takes_away_every_copy_an_earlier_run_opened_and_nothing_else`, `a_folder_for_copies_that_is_a_link_is_not_looked_into` |
| A file chosen to attach is read within a bound, and a device or a pipe is refused | `a_file_heavier_than_a_message_may_be_is_refused_as_it_is_chosen`, `a_device_that_never_ends_is_refused_rather_than_read`, `a_pipe_is_refused_without_waiting_for_somebody_to_write_into_it` |

## A message cannot exhaust the application

| Defense | Held by |
| --- | --- |
| A message larger than this build reads is refused before it is parsed | `a_message_larger_than_this_build_reads_is_refused_rather_than_parsed` |
| A file is taken out of a message, to be saved or opened, within the bounds a body is drawn within, and a message the index measured past them is refused before it is fetched | `a_file_is_taken_out_of_a_message_behind_the_guards_showing_it_passes`, `no_file_is_taken_out_of_a_message_past_what_this_build_reads`, `a_message_measured_past_what_is_read_is_refused_before_a_file_is_taken_out_of_it` |
| Nesting is measured before parsing, and a document deeper than an engine builds is not drawn | `a_document_as_deep_as_an_engine_builds_is_drawn_and_one_level_deeper_is_not` |
| A message of more than 8,000 elements is shown as text | `a_message_of_tens_of_thousands_of_elements_is_shown_as_text` |
| A message forwarded in its own form is read within the bounds a body is drawn within, and is forwarded as text past them | `markup_past_what_a_body_is_drawn_within_is_not_cut_down` |
| A header naming a crowd reaches the window as a hundred addresses and a number, none of them longer than an address can be | `a_header_naming_a_crowd_is_shown_as_its_first_hundred_and_a_number`, `what_is_longer_than_an_address_can_be_is_counted_and_not_shown` |
| Finding an address written alone, and where the columns of a text matter, costs what the text's length costs, in the core and in the composer | `text_made_of_almost_names_costs_what_its_length_costs`, `finding_where_columns_matter_costs_what_the_text_s_length_costs`, `src/shared/ui/links.test.ts` |
| Marks after an address are left behind in one pass, and a stretch of text is read for at most four beginnings that open nothing, in the core and in the composer | `a_run_of_marks_after_an_address_costs_what_its_length_costs`, `a_stretch_of_beginnings_that_open_nothing_costs_what_its_length_costs`, `src/shared/ui/links.test.ts` |
| A message the parser panics on costs only itself, and the pass goes on | `a_message_the_parser_panics_on_is_read_once_and_whoever_asked_goes_on`, `scripts/check-layering.sh` |
| An answer from a mail server is bounded in what it makes the application hold | `an_answer_past_what_it_may_hold_is_refused` |
| A host that trickles is given up on, and so is a server that never greets | `a_host_that_keeps_trickling_is_given_up_on_all_the_same`, `a_server_that_takes_the_connection_and_never_greets_is_given_up_on` |
| A mail server that keeps talking instead of answering what it was told is given up on | `a_server_that_keeps_talking_instead_of_answering_is_not_listened_to_for_ever`, `a_server_that_keeps_talking_instead_of_answering_the_search_adds_no_copy`, `a_server_that_keeps_talking_instead_of_answering_a_change_is_not_listened_to_for_ever`, `a_change_not_asked_or_not_confirmed_ends_the_conversation_without_a_sign_out` |

## Writing and sending

| Defense | Held by |
| --- | --- |
| Nothing a caller supplies can become a second header | `nothing_a_caller_supplies_can_become_a_second_header` |
| What a person types goes out as markup that says what the text says: every character escaped, a link only where the window marks one, to a scheme this build opens, and none on a line holding a character that turns text around | `what_means_something_to_markup_is_written_as_itself`, `what_only_looks_like_an_address_stays_text`, `a_line_that_turns_text_around_carries_no_link`, `the_markup_says_what_the_text_says_and_no_more` |
| A message's text counts twice toward what it may weigh, and markup with no room under that goes nowhere | `what_a_message_weighs_is_its_text_twice_and_everything_attached`, `a_message_whose_files_leave_no_room_for_its_markup_goes_as_its_text`, `markup_with_no_room_for_it_is_left_out_and_the_text_goes_alone` |
| A picture a forwarded message draws goes inside it only when its markup draws it, once, and under a name and a label that cannot write a header | `a_picture_its_markup_does_not_draw_stays_a_file`, `a_picture_a_style_draws_goes_inside`, `a_name_drawn_twice_takes_the_last_picture_inside`, `a_picture_whose_name_cannot_be_written_back_as_it_was_stays_a_file`, `a_picture_whose_label_or_name_could_write_a_header_is_left_out` |
| A message forwarded in its own form counts toward what a message and its draft may weigh | `what_a_message_passes_on_counts_towards_what_it_weighs`, `files_and_what_a_draft_passes_on_together_are_held_to_what_a_message_may_weigh`, `what_a_draft_passes_on_counts_towards_what_its_account_may_keep`, `src/features/composer/Composer.test.tsx` |
| A message goes only as an account on this device, from an address that account owns | `a_message_from_one_account_cannot_be_sent_under_another`, `a_message_claiming_an_address_the_account_does_not_own_is_refused` |
| A message is bounded in size and in recipients before anything is committed | `a_message_too_large_to_write_down_is_refused_before_anything_is_committed`, `a_message_addressed_to_more_people_than_this_build_writes_is_refused` |
| A kept draft is bounded, and so are an account's drafts together, in number and in weight | `the_three_lines_of_addresses_are_bounded_together`, `an_account_keeps_as_many_drafts_as_it_may_and_writes_no_more`, `a_draft_that_would_take_the_drafts_past_what_they_may_weigh_is_refused_whole` |
| The composer offers only people its account has written to, from that account's mail alone and at most six at a time, out of fifty thousand kept at most: each address one this build sends to and one the line of addresses reads back as one, with no character that turns text around or takes no room, beside a name with none of those and no `@` | `an_address_the_line_of_addresses_would_split_refuse_or_misread_is_not_gathered`, `a_name_is_shown_on_one_line_without_the_characters_that_turn_text_around`, `a_name_holding_an_address_or_too_long_to_be_a_name_or_empty_is_not_shown`, `somebody_who_only_wrote_to_the_mailbox_is_not_offered`, `the_people_a_message_anywhere_else_went_to_are_not_offered_nor_who_sent_it`, `what_one_account_has_written_is_never_offered_for_another`, `at_most_six_are_offered_the_most_written_to_first`, `the_first_hundred_of_each_header_are_counted_and_no_more`, `past_the_most_kept_nobody_new_is_counted_and_everybody_counted_still_is` |

## Updates

| Defense | Held by |
| --- | --- |
| A copy takes only a manifest under the project's seal, and only files the seal covers—the archive it names, held to its size and SHA-256 | `a_manifest_without_its_seal_is_not_handed_over`, `a_file_with_no_seal_on_it_is_refused`, `a_file_that_was_changed_after_it_was_sealed_is_refused`, `only_the_archive_the_manifest_names_is_taken`, `a_different_file_and_nothing_else_is_said_to_be_not_ours` |
| An archive comes only from the releases folder, under a plain name, and only the version offered is installed | `a_file_that_is_not_a_plain_name_in_the_releases_folder_is_refused`, `a_bundle_of_another_version_than_the_one_offered_is_refused` |
| The replacement is checked by `codesign` against the running copy's own requirement over every file it seals, never compared as text, and a copy signed ad hoc is never replaced | `a_bundle_carrying_the_running_copys_requirement_word_for_word_is_refused`, `a_bundle_changed_after_it_was_signed_is_refused`, `a_file_added_to_a_signed_bundle_is_refused`, `a_running_copy_signed_ad_hoc_is_not_one_to_replace` |
| An archive unpacks within a ceiling, and a bundle that needs a newer system is refused | `an_archive_that_expands_past_the_ceiling_is_stopped_on_the_way`, `a_bundle_asking_for_a_newer_system_than_this_mac_is_refused` |

## The repository

| Defense | Held by |
| --- | --- |
| Every check here runs before every commit, on the machine making it, and nothing runs anywhere else | `scripts/preflight.sh` |
| Each prohibition is refused by what it does rather than how it is spelled, and every rule a planted file can trip is fed one it must refuse | `scripts/check-layering.sh`, `scripts/check-layering.test.sh` |
| Every license the application ships is collected from the tree, the C code inside crates included, and none stops the product being sold | `nothing_in_the_tree_is_licensed_in_a_way_this_product_cannot_be_sold_under`, `a_refused_licence_is_caught_in_either_spelling`, `scripts/collect-vendored-licences.mjs` |
| Nothing in the tree identifies anybody, and a database kept as a fixture holds no file, table, column, row, or page but those the generator writes | `scripts/check-anonymity.py`, `a_database_another_build_wrote_opens_in_this_one` |
| Advisories against what the tree holds are read on every run | `scripts/preflight.sh` |
| A crate version is taken only once it has been public for seven days, unless the lock already holds it, and the shared Cargo configuration that says so holds nothing of anybody's own | `.cargo/config.toml`, `scripts/check-layering.sh`, `scripts/check-layering.test.sh` |
