# What this fork changes

A fork of [rhwp](https://github.com/edwardkim/rhwp) (MIT) for speed in very long, complex documents. One person maintains it.
[README.md](README.md) compares both versions in numbers. This page lists each change. rhwp is the work of Edward Kim and its contributors.

Based on rhwp `915ddb6e8` of 25 December 2026 (v0.9.3 and later repairs).

Each change of the engine is one commit with a test that fails without it. The fork takes no new versions of rhwp.

## Repairs

| What was wrong | State | Commit and test | In rhwp |
| --- | --- | --- | --- |
| Text of a merged cell that is longer than the page was not drawn on the next page | Done | `112e1e3e96` `0bcc751279`: `merged_cell_at_the_end_of_a_table_continues_on_the_next_page`, `merged_cell_beside_rows_of_several_lines_continues_on_every_page` | No, reported by somebody as [#10904](https://github.com/edwardkim/rhwp/issues/10904) |
| A row higher than a page was not divided. This occurred beside a merged cell, in an inner table and in a group of joined rows | Done | `fa894c9ee0` `bb4adc0b08` `d6cefd26c8` `6ba7459456`: `a_row_higher_than_a_page_is_split_inside_the_table_that_fills_it` | No |
| Joined rows were cut below the edge of the page | Done | `2a9e70c3da`: `a_long_row_joined_to_the_row_above_it_is_cut_at_the_edge_of_the_page` | No |
| A row of merged cells only got no height, so its text was not drawn | Done | `cde3eb37e3`: `a_row_of_merged_cells_only_keeps_its_height_where_the_page_cuts_it` | No |
| The last lines of a page in a long cell were hidden, because a blank line before a box was not counted | Done | `b40bc76e86`: `blank_lines_before_boxes_count_in_every_part_of_a_long_cell` | No |
| An inner table without stored lines lost one line at each page border, only from `.hwpx` | Done | `21c59a7db2`: `an_opened_inner_table_without_stored_lines_keeps_the_line_at_each_page_border` | No |
| An inner table that is not kept inside the page got one line on each page | Done | `efd7748e70`: `an_inner_table_that_is_not_kept_inside_the_page_fills_each_page` | No |
| Lines below an inner table that crossed the page got a page of their own | Done | `440a4334c2`: `lines_below_an_inner_table_that_crossed_the_page_stay_on_its_page` | No |
| The last row of a table slipped to a page of its own, only from `.hwpx` | Done | `7e06098b55`: `a_table_breaks_at_the_same_rows_in_both_formats` | No |
| Typing in an inline table that is as long as the page stopped the engine | Done | `6f6a5bf794`: `typing_into_an_inline_table_as_long_as_the_page_never_stops_the_engine` | No |
| An inline picture was drawn on two pages | Done | `c2717390a8`: `two_inline_pictures_on_two_lines_are_drawn_once_each` | No |
| A picture moved to the next page because only the space below it did not fit | Done | `e442797d8c`: `an_inline_object_that_closes_a_page_leaves_its_line_spacing_behind` | No |
| A table that became longer than a page after an edit moved to the next page without end, and the engine stopped | Done | `761c3551`: `a_table_that_became_longer_than_a_page_is_divided_with_all_of_its_text` | Not checked |
| The cells of a table in a later section, or of a table in a cell, were those of another table | Done | `9d321922` `930c6e47`: `cells_of_a_table_are_found_in_its_own_section.rs` | Not checked |
| A table whose outer margins are less than zero stopped the engine when it was laid out without its saved lines | Done | `6116757f`: `negative_table_margins_never_stop_the_engine.rs` | Not checked |
| Vertical text in a cell with a floating picture or shape stopped the engine | Done | `79887102`: `vertical_text_beside_a_floating_object_never_stops_the_engine.rs` | Not checked |
| A change of a text color, an underline, a strikeout or a shade moved text on other pages. An edit in one section moved text in other sections | Done | `1d09c383`: `a_color_change_moves_no_text.rs` | Not checked |
| Later sections kept their old page numbers, headers, footers and margins after an edit in an earlier section | Done | `87725a2b`: `later_sections_follow_an_edit_in_an_earlier_section.rs` | Not checked |
| A letter, a Return or a join in body text gave a different page count until the document was opened again | Done | `d401f122` `80027514` `d0854efc` `8b844325`: `a_typed_letter_keeps_the_pages_of_the_saved_file.rs` | Not checked |
| A page that started at another line than in the saved layout put the floating pictures of many pages on each other | Done | `ea4f5764`: `a_page_that_starts_at_another_line_keeps_the_places_of_objects.rs` | Not checked |
| The first layout of a file did not use the saved lines of its tables, or the font types of an HWPX file. Each later layout did | Done | `1e0f36d7`: `a_file_opens_with_one_layout.rs` | Not checked |
| A control character in pasted text took the seven letters after it away in an HWP file | Done | `f04a83f5`: `a_control_character_in_the_text_loses_no_letters` | Not checked |
| Entities in pasted HTML were decoded two times or not at all | Done | `854de89d`: `entities_in_pasted_html_are_decoded_one_time` | Not checked |
| The editor refused a document if a page gave its frame no height or hid it | Done | `1748506b`: `rhwp-studio/e2e/embed-svg-profile.test.mjs`, `hwpctrl-nested-caret.test.mjs` | No |
| Outline levels 8 to 10 were lost from HWPX files with a newer name of the switch | Done | `a0847e56`: `outline_levels_8_to_10_of_every_hwpx_form_are_read` | Not checked |
| Vertical text in a text box changed its direction in a save from HWP to HWPX or back | Done | `68945337`: `vertical_text_in_a_text_box_keeps_its_direction` | Not checked |
| A save as HWP lost the new size, place and caption of a chart from an HWPX file | Done | `4306a847` `b07e8c2d`: `an_edited_chart_keeps_its_place_in_an_hwp_file` | Not checked |
| Undo of a joined empty line gave the empty line the letter size of its neighbor | Done | `8c542e52`: `undo_of_a_join_gives_back_the_letter_formats.rs` | Not checked |
| Undo of Backspace or Delete gave the letters back without their own format | Done | `e75d3bf1`: `undo-delete-format.test.ts` | Not checked |
| Undo of a deleted emoji put the caret one place too far | Done | `4f7a0313`: `undo-delete-caret.test.ts` | Not checked |
| Backspace at the start of a paragraph used a wrong joint if the paragraph before had a footnote or an inline object | Done | `3d01df04`: `merge-paragraph-joint.test.ts` | Not checked |
| Tab and Shift+Enter went to a wrong place after a footnote or an inline object, and undo left the tab in the text | Done | `5c445ee9`: `tab-line-break-caret.test.ts` | Not checked |
| A new footnote, endnote, equation, bookmark or number went too far to the right after an inline object | Done | `5488fe75`: `insert-object-caret.test.ts` | Not checked |
| Letters typed quickly in two cells of a nested table became one undo step, so undo deleted a wrong letter | Done | `ff0bfc45`: `undo-merge-nested-cell.test.ts` | Not checked |
| A second color on a table or a paragraph with an object turned the rules for the saved layout off, so text moved | Done | `74a8fc81`: `each_color_change_keeps_the_saved_layout.rs` | Not checked |
| An undo lost the mark that tells if the saved layout of a section is still valid | Done | `ec9fe1f1`: `an_undo_lays_out_the_changed_sections.rs` | Not checked |
| Some long cells lost lines: with an inline nested table, with centered text beside a nested table, or in rows of merged cells only. In 100 random documents, 3,799 of 17,323 lines were lost, now none. An inline nested table higher than a page continues on the next page, but the program of Hancom cuts it and loses lines | Done | `6fdb1181` `08418e9f` `f36a3257` `5ebda442` `f97364e9`: `a_long_table_in_a_cell_continues_on_the_next_pages.rs` | Not checked |
| Long tables with merged cells and nested tables lost lines at the end of a page and in the last part of a merged cell. In 5,000 random documents, 3,654 of 848,729 lines were on no page, now 6. On top of another line were 68, now 2. `samples/long-nested-tables` has a document for each repair | Done | `25ec5b130d` `0a0c0b7261` `12c40bbf23` `aaa04996a6` `bf4a931e88` `96ff080e4d` `7d13916af8` `a9c3f51cf8` `27840a8a49` `7af725d70d` `cecc66b016` `ae4f480506` `f6a11c2b37` `5762f53a30` `42024c4751` `2565a52adf` `bb11f377d2`: `each_document_of_the_folder_shows_each_line` | Not checked |
| If an HWP file declared too little height for a nested table, the growth of the table counted two times. The table was painted too high, and lines went below the paper | Done | `80731f3249`: `a_nested_table_with_a_low_declared_height_counts_one_time` | Not checked |
| A row that was higher than a page kept this height after most of its text was deleted. The table kept its pages, and the text left the paper | Done | `a39f390e05`: `a_deletion_in_a_row_higher_than_a_page_gives_the_pages_of_a_new_layout` | Not checked |
| A damaged file with a table that says it has no rows was not drawn | Done | `b59a7922`: `a_table_without_rows_is_drawn.rs` | Not checked |
| A table in a cell that starts in the middle of a page was cut at a wrong place. An inner table was on no page | Done | `bd3f3058`: `a_table_in_a_cell_is_cut_at_its_saved_break.rs` | Not checked |
| A picture without data, for example a link to a file on another computer, lost its caption | Done | `e1a0bf7a`: `a_picture_without_data_keeps_its_caption.rs` | Not checked |
| An HWP file lost the saved lines of zero height | Done | `0cffa502`: `a_saved_line_of_zero_height_stays_in_hwp.rs` | Not checked |
| An object with the wrap TIGHT or THROUGH became square after a save as HWP | Done | `48f460b5`: `an_object_keeps_its_wrap_in_hwp.rs` | Not checked |
| A column band below a frame of the page did not start a new page if it had no space there | Done | `c6f69b90`: `a_form_with_objects_in_the_text_keeps_its_pages_as_hwp.rs` | Not checked |
| A second section definition in one stream of an HWP file did not start a new page | Done | `e4e97405`: `a_section_inside_a_stream_starts_a_new_page.rs` | Not checked |
| The last lines of a page moved to the next page after a save as HWPX | Done | `608a4cab`: `the_last_lines_of_a_page_stay_after_saving_as_hwpx.rs` | Not checked |
| A split cell had other pages after a save as HWPX | Done | `7397bec5`: `a_split_cell_keeps_its_pages_after_saving_as_hwpx.rs` | Not checked |
| A paste of several paragraphs went one place too far to the left after an object in the line. A deletion of the pasted text also deleted a picture behind it | Done | `03ecdcbc`: `a_pasted_range_can_be_deleted.rs` | Not checked |
| A document whose text uses an undefined letter format could not be saved as HWPX | Done | `b03d0757`: `a_document_with_an_undefined_letter_format_can_be_saved` | Not checked |
| A save as HWPX lost the marks of tracked changes of an HWP file. Deleted sections got empty pages, and joined paragraphs lost their saved lines | Done | `9f95ba67` `7af0f2ba` `78ce01bc`: `deleted_text_stays_deleted_in_hwpx` | Not checked |
| Six HWPX documents had another number of pages after a save | Done | `40da68c4`: `a_saved_hwpx_document_keeps_its_pages` | Not checked |
| In some HWPX files, a page was drawn on the page before it, because a table that opens a page in the file did not start a new page | Done | `1b9df33c`: `the_public_documents_match_hancom.rs` | Not checked |
| An empty line below a table counted two times, so the next tables were too low and could go below the page | Done | `60e052c4`: `the_public_documents_match_hancom.rs` | Not checked |
| The first format after a file was opened measured all tables again, without their saved heights. A report of 173 pages then had 171, and Hancom's program keeps 173 | Done | `01a07616af`: `the_first_format_keeps_the_measurements.rs` | Not checked |
| The text after two pictures or tables of one paragraph was not always at the same place. One of the two gave the place, but not the same one each time | Done | `5268105b3e`: `two_pictures_of_a_paragraph_give_one_end.rs` | Not checked |
| After an edit made a saved page too long, its last lines got a page of their own, which was almost empty. The next saved page now starts after these lines. Six page counts of edited files are now those of HWP for Mac | Done | `fc66cc6ced`: `added_text_goes_on_with_the_next_saved_page.rs` | Not checked |
| A table that a batch changed kept its old height if the same batch added or removed a paragraph after it | Done | `ebd093ab9f`: `a_batch_measures_a_changed_table_again.rs` | Not checked |
| A table in a text line kept the old height of its line if the same batch also added or deleted another table | Done | `fd7ca9e0fb`: `a_new_or_deleted_object_keeps_the_other_tables.rs` | Not checked |
| A format in a batch turned the rules for the saved layout off. The same format alone did not | Done | `02bb77d555`: `a_batch_does_not_repeat_work_for_each_edit.rs` | Not checked |
| A format that moved lines gave other pages on the screen than in the saved file, and other pages than the same format in a batch. After larger letters, 3 of 186 sample documents have another number of pages when the saved file is opened again. In rhwp, 18 do | Done | `a4d280304e`: `a_typed_letter_keeps_the_pages_of_the_saved_file.rs`, `a_batch_does_not_repeat_work_for_each_edit.rs` | No |
| After a letter in a cell, the rows of another table could have a wrong height | Done | `06a40cf393`: `a_letter_gives_the_other_tables_their_new_lines.rs` | Not checked |
| A table over the text can continue on the next page. The screen did not show a letter or a format in this part before the next layout | Done | `4c111a3621`: `the_rest_of_a_table_over_the_text_shows_an_edit.rs` | No |
| If the first line of a page has a large saved position, a table was up to 277 pixels too low. After an edit, a save or an undo, it was at another place. The page is now that of Hancom's program. Example: `issue6190/center_align_first_line_indent.hwp` | Done | `227a571c08`: `a_typed_letter_leaves_the_other_lines_in_place.rs` | Yes |
| The first paragraph had its saved position as an empty space above it. A letter in it then went below the next paragraphs | Done | `e99a80114b`: the same test file | Yes |
| After a letter in the paragraph of a table, the saved positions had no place for the table. An undo did not give the first page again | Done | `4f2784c869`: the same test file, with a file that Hancom's program saved | Not checked |
| A drag of a corner changed the ratio of a picture. A corner keeps the ratio now, and Shift makes the width and the height free, also in the middle of a drag. Shapes and charts stay free, but not in a selection with a picture | Done | `rhwp-studio/tests/picture-resize.test.ts`, `rhwp-studio/e2e/picture-resize-ratio.test.mjs` | Yes |
| The frame and the handles of a turned picture did not lie on the picture, and a new size gave it a wrong ratio | Done | `turned_picture_size.rs`, `rhwp-studio/e2e/picture-rotate-selection.test.mjs` | Yes |
| After a new size of a picture, the file had a scale of 1. A new picture had the number of another one and its shown size as the original size. The file now has the values that Hancom's program writes | Done | `picture_scale_in_file.rs` | Yes |
| A change of one picture in an opened document moved other text, because the engine did not use the saved positions of the page after it. A cell also lost its own height. Now a change of the look moves nothing, and a new size moves the rest of the page by no more than the change | Done | `picture_settings_keep_places.rs` | Yes |
| A larger picture in the text of a cell covered the text around it | Done | `picture_settings_keep_places.rs` | Yes |
| Pictures behind the text and in front of it were painted in the order of the text, not in the order that the file stores | Done | `picture_order_and_replace.rs` | Yes |
| If a new table was longer than a page, its last rows were on no page. A new table continues on the next page now | Done | `new_table_page_break.rs` | Yes |
| A picture with the wrap "square" moves no text if its place is on the paper and not at its paragraph | Known | | No |
| A picture that left the text with the wrap "top and bottom" covered a line of its paragraph | Done | `picture_between_lines.rs` | Yes |
| In a table cell, a picture with the wrap "top and bottom" covers text of its paragraph. In an opened document, it does so in the body too if the picture is between two lines and gets another place | Known | | No |
| A table from another program is a letter of the text after a paste. If it is longer than a page, its last rows are on no page | Known | | Not checked |
| A bracket lies on the next letter in vertical text of a narrow cell | Known | | No |
| Inline pictures stand about 2 mm too high | Known | | No |
| A table placed slightly above the text area is drawn there. Hancom's program keeps it inside | Known | | No |
| In 2 of 5,000 random documents with long tables, 6 of 848,729 lines are on no page. In one more, a line is on top of another line | Known | | Not checked |
| In 138 of these 5,000 documents, 449 lines are at the end of a page and again at the start of the next page | Known | | Not checked |
| In Chrome on macOS, Korean letters lose their top strokes if the font file `HBatang.TTF` of Hancom is installed. The file stores wrong boxes for 10,749 of 11,172 letters, and Chrome cuts each letter to its box. The engine uses this font if the font of a document is missing. `HDotum.TTF` has the same wrong boxes | Known | | Not checked |
| A row that is not higher than a page keeps its height after most of its text was deleted. The table can then have too many pages | Known | | Not checked |
| After an edit in a cell, some pages differ from those of a full layout. In 27,340 random edits of short samples, 1,513 in 197 documents do. In 10 documents, the number of pages is different | Known | | Not checked |
| One letter at the start gives some documents one page more. 34 of 88 sample documents have the page count of Hancom's program after it. Before the repairs there were 26 | Known | | Not checked |
| The dialogs for fields and hyperlinks use a wrong place after an inline object | Known | | Not checked |
| A footnote or a bookmark that is added from a table cell uses the number of a wrong paragraph | Known | | Not checked |
| Movement by words, the selection with F3, and joins in headers and notes go to a wrong place after an inline object | Known | | Not checked |
| The layout uses the page margins of the first section for all sections of some HWPX files. One form then has 20 pages, and 18 in Hancom's program | Known | | Not checked |
| Document 24 of `samples/public` has two pages more than in Hancom's program, as HWPX and as HWP. The rows of a long table on page 4 have other heights | Known | `the_public_documents_match_hancom.rs` | Not checked |
| If a section with tracked changes is edited, a save keeps only its visible text. The engine gives a warning | Known | | Not checked |
| A save as HWP does not keep a changed drop cap of a chart. A save as HWPX keeps the old size in some chart objects | Known | | Not checked |
| After larger letters, some documents have another number of pages when the saved file is opened again. Examples: `k-water-rfp-2024.hwp` and `issue8715/20579561_sangju_ltc_designation_criteria.hwp` | Known | | No |
| After the undo of a deleted table, a row of this table can be lower than before. A saved state for undo does not have the row heights of the opened file. This changed the page in 16 of 35,216 undos and redos of random edits | Known | | Not checked |

`random_tables_keep_every_line_on_a_page` (`a4fd8e3f94`) checks that every line of 399 random tables is on a page.

## Speed

[docs/BENCHMARKS.md](docs/BENCHMARKS.md) compares rhwp, this fork and HWP for Mac.

| What was slow | State | Before and after | Commit and test | In rhwp |
| --- | --- | --- | --- | --- |
| Every letter measured all lines and cells of the document again | Done | A letter, 72 pages made by a script: 266 → 67 ms | `f681fa73d9` `2530b89b2b` `48f73b1414` `b5322124ae`: `kept_measures_match_a_complete_run`, `a_letter_does_not_measure_the_other_tables_again` | No |
| Every letter broke the lines of all paragraphs again | Done | In the line above. A new row: 921 → 133 ms | `0e49f7b2e6` `358b459385`: `a_letter_keeps_the_lines_of_other_paragraphs` | No |
| Every letter copied all paragraphs of a section to look for formulas | Done | In the line above | `bb76fa009b`: `a_letter_copies_no_section_for_unchanged_formulas` | No |
| A letter in a cell resolved all styles several times | Done | Less than the noise | `ec2912aaeb` | No |
| A letter in a plain line drew its whole page again | Done | 78 pages: letter 3.4 ms, caret 0.2 ms | `d004ad3fbf`: `an_edited_line_keeps_the_tree_of_its_page` | No |
| A letter in a table in a table was shown only after all page breaks | Done | 457 → 133 ms | `39b126d9a0`: `a_letter_in_a_nested_table_is_drawn_before_the_pages` | No |
| A part of a page was painted on fractions of pixels | Done | A thin line no longer stays beside the part. It is not faster | `6034e0c62c`: `a_part_of_a_page_is_painted_on_whole_pixels` | No |
| A picture was copied whole before it reached the canvas | Done | Memory for a photo of 7,000 × 4,500 pixels: 231 → 106 MB | `65ae7afcb2` | No |
| An edit made the normalized copy of the full section again. Now only the paragraphs near the edit go through these steps | Done | A letter, 173 pages: 13.9 → 8.4 ms, together with the next row | `cccef9db` `87e7e2fd`: `a_letter_normalizes_only_the_paragraphs_near_it.rs` | Not checked |
| A Return laid out the full section again. Now the layout starts at a kept point near the edit | Partly | A Return, 252 pages: 20.9 → 14.5 ms | `d08d91c2`: `the_layout_starts_again_near_an_edit.rs` | Not checked |
| An edit in a table laid out the full section again. Now the pages before the table stay | Partly | A new row, 252 pages: 42.6 → 25.1 ms, together with the row about table edits | `6e536360`: `an_edit_in_a_table_keeps_the_pages_before_the_table.rs` | Not checked |
| An edit in a large cell measures only the changed paragraphs. The height of a page does not need a scan of the full cell | Done | A letter in one giant table: 50.8 → 38.2 ms. Units that the first layout scans: 2,987,451 → 182,196 | `cf53eae5`: `a_giant_cell_is_measured_by_paragraph.rs` | Not checked |
| Each letter in a nested table did a full layout before it was shown. Now the letter is shown first | Done | Until the letter is visible, 82 pages, from rhwp to now: 52 → 8.7 ms | `3b687d1a`: `nested-cell-deferred.test.ts` | Not checked |
| The layout read its diagnostic variables from the environment for each paragraph, line and page. Now it reads them one time | Done | In the line about the first layout | `a1340432`: `diagnostic_variables_are_read_once.rs` | Not checked |
| The editor gets the browser widths before the first layout, so that a file opens with one layout | Done | Open the document, 252 pages: 214 → 170 ms, with all changes for the opening of a file | `4736b76a`: `a_file_opens_with_one_layout.rs` | Not checked |
| After an edit, only the changed paragraphs are searched for characters that need a width from the browser | Done | After an edit: a scan of the full document, 338 ms, → a scan of the changed paragraphs | `15e5bfd9`: `a_letter_does_not_scan_the_document_for_widths.rs` | Not checked |
| This search builds a key one time for each character and style | Done | A full scan, 252 pages: 338 → 67 ms | `11416120`: `the_width_scan_builds_each_key_once.rs` | Not checked |
| A host that supplies fonts gets the list of fonts from the engine, not from all pages as JSON | Done | Not measured alone. After a Return, only the changed pages build their lists again | `447d589a` `cd47288c` `e302cfaf`: `the_fonts_of_a_page_need_no_json.rs` | Not checked |
| An export of pages one at a time does one more layout, not two for each page | Done | Layouts for an export of 27 pages: 54 → 1 | `62109161`: `an_export_keeps_the_layout_of_the_screen.rs` | Not checked |
| The commands that export SVG, PDF or PNG lay out the pages one time, after they set the fonts of the output. Before, they did it two times | Done | Export as SVG, 315 pages with a giant table: 16.2 → 10.6 s | `166aec09ba`: `an_export_lays_out_the_pages_one_time` | Not checked |
| The layout reads the first rows and the row heights of a table one time. Before, it read all cells again for each row | Done | Export as SVG, 315 pages with a giant table: 10.6 → 8.2 s | `3091ffeabf`: `each_row_does_not_read_the_whole_table_again.rs` | Not checked |
| A letter format on several body paragraphs did one layout for each paragraph. Now it does one layout | Done | Layouts for 30 paragraphs: 30 → 1 | `70a5e403`: `body-format-batch.test.ts` | Not checked |
| A format of one paragraph keeps the measurements of the tables and composes only this paragraph | Done | Bold, 252 pages: 105.7 → 14.2 ms | `4c99a0b7` `0d02a08e` `eba503a9`: `a_format_keeps_the_measured_tables.rs` | Not checked |
| A format of many cells resolves the styles and calculates the paragraph numbers only after a change of the style tables | Done | Bold on many cells of four documents: 2,080 → 242 ms | `749ab4e1`: `a_batch_of_cell_formats_resolves_the_styles_once.rs` | Not checked |
| Replace All and a paste into a cell resolve the styles once, not for each paragraph | Done | Replace All with four documents: 463 → 129 ms | `023564c7`: `a_command_for_many_cells_resolves_the_styles_once.rs` | Not checked |
| A table edit composes the lines of the paragraph with the table, not of all paragraphs of the section | Done | A new row, 27 pages: 5.4 → 2.8 ms | `17b34dbd`: `a_table_edit_composes_one_paragraph.rs` | Not checked |
| The places of a table and of a position in a cell come from a record for each table. Before, the engine searched all pages | Done | The places of 357 tables: 69,196 → 785 ms | `b38b7378`: `a_table_is_found_from_its_pages.rs` | Not checked |
| Undo and redo find the changed sections and make only these again, not the full document | Done | Go back to a saved state, 252 pages: 130 → 8.4 ms | `a87e4eed` `ec9fe1f1`: `an_undo_lays_out_the_changed_sections.rs` | Not checked |
| A snapshot for undo copies only the paragraphs that changed after the snapshot before it | Done | Memory for 98 saved states, 252 pages: 1,452 → 23 MB. One saved state: 3.3 → 1.4 ms | `126b02a3`: `a_snapshot_shares_equal_paragraphs.rs` | Not checked |
| Each section is hashed one time when a file is opened, not two times | Done | In the line about the first layout | `a0bb3b94`: `a_section_is_hashed_one_time` | Not checked |
| The web build uses the SIMD instructions of the browser for its hashes | Done | Open the document in the browser build, 252 pages: 260 → 246 ms | `79a2ff40`: `the_web_build_uses_simd_for_its_hashes` | Not checked |
| A save as HWP checks each unchanged section one time, not four times | Done | Open and save as HWP, 252 pages: 352 → 245 ms | `0af27649`: `a_section_is_hashed_one_time` | Not checked |
| A save as HWPX decompresses an unchanged image one time at most for all saves | Done | Open and save as HWPX, 252 pages: 596 → 448 ms. A save of a file with 27 images, from rhwp to now: 421 → 21 ms | `e77891f9`: `an_unchanged_image_is_decompressed_one_time` | Not checked |
| A save writes the compressed images of an HWPX file as they are. Before, it compressed each image again | Done | Save as HWP, 27 images: 600 → 88 ms, and again: 601 → 7.5 ms. Save as HWPX, file of 42 MB: 534 → 119 ms | `662a6cf483`: `images_go_from_hwpx_to_hwp_without_a_new_compression.rs` | Not checked |
| A save as HWPX looks at each cell of a table one time. Before, it searched all cells for each row | Done | Save one giant table as HWPX: 611 → 295 ms | `410b8580ed`: `a_save_copies_no_unchanged_document.rs` | Not checked |
| A save as HWP makes no copy of an unchanged document | Done | Save as HWP, 252 pages: 73 → 65.5 ms | `410b8580ed`: `a_save_copies_no_unchanged_document.rs` | Not checked |
| The engine reads a file from one copy, and each part of an HWPX file one time. It reads the sections of a large HWPX file in parallel, but not in the browser | Done | Read an HWPX file of 14 MB: 111 → 31 ms, or 67 ms without threads. Read an HWP file, 252 pages, together with the next row: 67 → 34 ms. `CottonCandy-350` with 350 pages, all changes to files together: read HWPX 305 → 175 ms and HWP 173 → 90 ms, save HWP as HWP 164 → 75 ms | `b6074363f1`: `a_file_is_opened_from_one_copy.rs` | Not checked |
| The hash of a section does not contain the names of its fields | Done | In the line above. Save as HWP, 252 pages: 63.7 → 36.7 ms | `d00e31010b`: `src/model/raw_provenance/digest_encoding.rs` | Not checked |
| The check for half-width ASCII letters measures only the letters that can change its result, each one time | Done | In the line about the first layout | `ef36a1c7`: `half_width_letters_are_measured_one_time` | Not checked |
| The programs `rhwp`, `rhwp-q` and `rhwp-agent` use the memory allocator mimalloc. In the browser, another allocator was not faster | Done | A letter in the program, 252 pages: 14.4 → 11.2 ms. Open: 167 → 142 ms. Memory for an export: 584 → 531 MB | `7f323c27` | No |
| The build uses Rust 1.101.0 | Done | Build of the browser package: 668 → 520 s. Open in the browser, 82 pages: 117 → 113 ms | `9948ed87` | No |
| A letter that keeps the lines of its paragraph keeps all pages, also in a cell and in a table in a cell | Done | A letter, 252 pages: 18.2 → 0.13 ms. In a cell: 19.2 → 1.1 ms | `253e18588e` `9375434ad4`: `a_letter_that_keeps_its_lines_keeps_the_pages.rs` | Not checked |
| The first format after a file was opened keeps the measurements of all tables | Done | The first bold letters, 252 pages: 134 → 39 ms | `01a07616af`: `the_first_format_keeps_the_measurements.rs` | Not checked |
| A new, changed or deleted table or picture composes and measures only the changed paragraphs | Done | A new table, 252 pages: 135 → 19 ms. Delete it: 51 → 17 ms. One batch with tables, pastes and letters of 20 people: 3,418 → 100 ms | `fd7ca9e0fb` `bef41b6cdb`: `a_new_or_deleted_object_keeps_the_other_tables.rs` | Not checked |
| A format resolves only the new letter and paragraph shapes. All others keep their styles | Done | One batch of 10,000 formats of 14 types, 252 pages: 6,192 → 1,250 ms, together with the next two rows | `17828dbe39`: `new_entries_have_the_styles_of_a_full_resolution` | Not checked |
| The engine makes each letter style of a paragraph one time when it breaks the lines. It keeps the measured width of each letter with this style | Done | One batch of 10,000 words, 20 pages in two columns: 2,214 → 487 ms. In cells: 5,153 → 665 ms | `0cd87adc2d` `0d4d0191d8`: `a_batch_does_not_repeat_work_for_each_edit.rs` | Not checked |
| A format in a batch keeps the measurements of the tables | Done | In the line before the last one | `02bb77d555`: `a_batch_does_not_repeat_work_for_each_edit.rs` | Not checked |
| An undo or a redo makes only the changed paragraphs again, and resolves no styles | Done | Undo, 252 pages: 143 → 20 ms. Redo: 62 → 21 ms | `807408e559`: `an_undo_makes_only_the_changed_paragraphs_again.rs` | Not checked |
| The engine keeps the measurements of the tables with the rules for the saved layout and without them. A paste turns these rules off, and its undo turns them on again | Done | After a format, 252 pages: the undo of a paste 84 → 52 ms, and each later paste 68 → 37 ms | `69396ef40b`: `an_undo_makes_only_the_changed_paragraphs_again.rs` | Not checked |
| The editor waits for all pages after a Return in body text. A trial that lays out the visible page first made the next letter slower | Known | | | Not checked |
| After an edit that moves lines, the engine lays out only the pages near it. It stops where a page starts as before, and takes the pages after it from the last layout | Done | A Return, 252 pages: 21.3 → 6.4 ms, and 2,960 → 113 paragraphs. Bold: 22.1 → 7.4 ms. With the paint in the browser: 24 → 10 ms for both, and 21 → 9.4 ms for a new row. An edit that lays out all pages is 3 to 9 % slower | `325726af2e`: `an_edit_keeps_the_pages_after_it.rs` | Not checked |
| In a section with endnotes, an edit that moves lines still lays out all pages after it. An edit in one giant table still lays out the full table. A new picture, and the first format after a file is opened, still lay out all pages | Known | | | Not checked |
| A letter that keeps its lines keeps all pages, also after a page break or a column break, and beside a note, a bookmark, a field or a header | Done | A letter with its paint, 252 pages: 26 → 4.2 ms. The slowest of 24 pages in the K-water request: 16 → 9.4 ms | `be4946fe73`: `a_letter_that_keeps_its_lines_keeps_the_pages.rs` | Not checked |
| An underline, a strikethrough, a highlight or a color in a table cell keeps all pages. An object or a table in the same paragraph stays | Done | An underline, 252 pages: 19.7 → 0.3 ms, and 22 → 5.7 ms with its paint in the browser. A color: 19.6 → 0.2 ms | `72c257532f` `922ccdf1be`: `a_format_in_a_cell_that_only_paints_keeps_the_pages.rs` | Not checked |
| An undo of an underline, a strikethrough, a highlight or a color keeps all pages, also if the letters have two sizes or fonts | Done | Page layouts for one undo: 1 → 0 | `2ae4231e7f`: `a_format_in_a_cell_that_only_paints_keeps_the_pages.rs` | Not checked |
| A letter in a paragraph with a table, a picture or another object makes the pages of the section again, also if no line moves | Known | | | No |
| In some documents, an underline or a color still lays out the section again. The engine rounds the width of each group of letters, so the line can become one pixel wider. An underline, 82 pages: 2.0 ms, and 0.2 ms in other documents | Known | | | Not checked |
| An edit normalizes only the paragraphs near it, also in a document whose saved lines do not start again on each page | Done | A Return, 82 pages, together with the row about the pages after an edit: 16.2 → 1.9 ms. Normalized paragraphs: 839 → 9 | `fde235f4f4`: `an_edit_normalizes_few_paragraphs_without_saved_lines` | Not checked |

## The interface of the editor

The model is a plain word processor in the browser. The names, the menus and the shortcuts of Hancom's program stay.

| What | State | Test | In rhwp |
| --- | --- | --- | --- |
| A switch automatic / light / dark in the top bar. All colors, corners and heights are tokens of `base.css` and `brand.css`. The two other skins are only sets of colors now | Done | `e2e/theme-switch.test.mjs`, `tests/theme-skin.test.ts` | In a submenu |
| The name of the document above the menus. A click changes it, and the text beside it says if the document is saved. The menus work with F10 and the arrow keys, and each command is in a menu. All icons are our own drawings in `src/icons` | Done | `e2e/top-bar.test.mjs`, `tests/every-command-stays.test.ts`, `tests/menu-position.test.ts`, `tests/document-name.test.ts` | No name, no keys. The icons were like those of Hancom's program |
| One toolbar in place of two rows, from the search of the menus to "clear format". It has the style, the script, the font, the size and the line spacing in percent. What does not fit goes into the panel "More tools". New: indent, clear format, a palette for the letters and any line spacing | Done | `e2e/toolbar.test.mjs`, `tests/toolbar-layout.test.ts`, `e2e/responsive.test.mjs` | Two rows with buttons to scroll |
| A panel at the left with the headings of the document. Most real documents have no outline styles. For them, the panel finds signs such as "제1장", "Ⅰ.", "□" and numbers in small tables: 229 headings of 252 pages in 11 ms. It reads the document only after a pause in the edits | Done | `e2e/outline-panel.test.mjs`, `tests/document-outline.test.ts` | No |
| The tools of a table show only while the caret is in a table, and no other tool moves. The rulers, the border of the page and the status bar are quiet. A ruler shows only the page, and its numbers stand between the lines | Done | `e2e/context-tools.test.mjs`, `tests/context-tools.test.ts`, `tests/ruler-label-geometry.test.ts` | No table tools. Dark lines around the rulers |
| The dark theme is near black, and its greys have no tint. Each text has the contrast of WCAG AA on each surface. The dialogs have the same quiet frame as the panels, without a colored title | Done | `tests/dark-theme.test.ts` | No |
| A quiet rail at the right opens side panels, one at a time. The first one is the page setup: paper, background and border. Each change is in the document at once, as one step of undo, for this section or for the whole document. Each section keeps its other values. A paper has the size of Hancom's program, also B4, B5, Letter and Legal | Done | `e2e/page-panel.test.mjs`, `tests/page-scope.test.ts` | No |
| The dialog of the page setup did not use its scope, and from the File menu it always changed the first section. It now changes the section of the caret or the whole document, and only the values that the user changed | Done | `e2e/page-setup-dialog.test.mjs` | No |
| The nine entries of `캡션 넣기` and the entry `문단 띠` never ran, and `현재 쪽만 감추기` changed only the screen. A caption now goes to eight places of a table, a picture or a shape, or goes away. The line is a drawn shape as wide as the text. A page that hides its header keeps this in the document. Each one is one step of undo | Done | `e2e/caption-band-hide.test.mjs`, `tests/page-hide.test.ts` | No |
| The menu bar has the menus of Hancom's program, in the same order and with the same Korean names. The English names are those of Word and Google Docs. New entries: `머리말/꼬리말` as one dialog, `이전 찾기`, the password of the document, and `표 나누기` and `표 붙이기`. The search of the menus finds a command under its Korean and its English name, and under the names that Word and Google Docs use | Done | `e2e/menu-bar.test.mjs`, `tests/every-command-stays.test.ts` | No |
| Sections, numbers and notes of Hancom's program: `구역 나누기`, `쪽 번호 매기기` at ten places, `감추기` with six choices, and `주석 모양` for footnotes and endnotes. Each one is one step of undo | Done | `e2e/notes-numbers-sections.test.mjs` | Only the shape of endnotes |
| Small functions of Hancom's program that the engine had, but no menu: `문서 정보` with the count of the words, `글자 겹치기`, `덧말 넣기`, `조판 부호 지우기`, the text of the document as a file, the number of the page in the text, the outline of letters, quick sums of a table, and what the window shows. The right-click menu of the text also has the style, the link and `모두 선택`. The status bar names the cell, and a click there changes between insert and overwrite. A new document has no name of a person in it | Done | `e2e/hancom-small-tools.test.mjs` | No. A new document named its first author |
| The keys of Hancom's program for text, cells and objects, also keys of two strokes such as Ctrl+N, H. On a Mac, Control and Command are separate, as there: Control+Shift+C centres the text, and Command+Shift+C copies without formatting. `단축키` in the Help menu (F1) is a list of all keys with a search | Done | `e2e/hancom-keys.test.mjs`, `tests/hancom-keys.test.ts` | Some keys for colours, bookmarks and the size of cells |
| `자릿점 넣기` and `자릿점 빼기` in the menu Table changed the decimal places. They put in and remove the commas now, as in Hancom's program. They and the two commands for decimal places change each number in the selected cells, also of a table in a cell, as one step of undo | Done | `e2e/cell-numbers.test.mjs`, `tests/undo-cell-number-format.test.ts` | Only a text that is one number changes |
| Four more panels at the right: text, object, find and review, and tabs for pages and bookmarks beside the headings at the left. The text panel has the format and the styles. The object panel shows the selected table, cell, picture or shape. The find panel lists all results, also in notes and in headers, and replaces them. The review panel lists the memos, and opens the history and the comparison of documents. Each change is in the document at once, as one step of undo | Done | `e2e/panels.test.mjs`, `e2e/outline-panel.test.mjs`, `tests/cell-size.test.ts`, `tests/find-text.test.ts` | A width that a person types for a cell changes the full column |
| After a change of the size or of the alignment, the caret stayed at its old place on the page | Done | `e2e/panels.test.mjs` | No |
| The status bar showed the name of the file and the first number of pages all the time. It shows only short messages now, such as the progress of a file, a save or a fault, and each one goes away after 5 seconds | Done | `e2e/status-message.test.mjs` | No |
| Pasted content can keep its format, take the format of its place, or be text only. A small button at its end, the paste button of the toolbar and `골라 붙이기` offer the three choices. The toolbar also has a button for one, two or three columns | Done | `e2e/paste-choices.test.mjs` | No |

## Additions

| What | State | Commit | In rhwp |
| --- | --- | --- | --- |
| The Korean texts of the editor are the words of Hancom's program, for example `진하게`, `불러오기` and `최근 사용 문서` | Done | `rhwp-studio/tests/i18n-korean-words.test.ts` | No |
| The English texts of the editor use the words of Word and Google Docs, and those of Hancom for its own features, for example `Comment`, `In line with text` and `Weight` | Done | `rhwp-studio/tests/i18n-english-words.test.ts` | No |
| The interface of the editor has 17 languages. It starts in the language of the system, and in English if it does not have it | Done | `rhwp-studio/tests/i18n-resolve.test.ts`, `i18n-catalogs.test.ts`, `rhwp-studio/e2e/interface-languages.test.mjs` | No |
| The editor loads only the texts of the language in use | Done | `rhwp-studio/e2e/interface-languages.test.mjs`, `rhwp-studio/tests/i18n-locale-init.test.ts` | No |
| A setting for the language of the interface, in the options | Done | `rhwp-studio/tests/language-setting.test.ts` | No |
| The interface goes from right to left in Arabic and Urdu. The page of the document stays as it is | Done | `rhwp-studio/e2e/interface-languages.test.mjs` | No |
| The new top bar, toolbar, outline, menus and status bar also have the 17 languages. In Arabic and Urdu they start at the right, and the arrow keys follow | Done | `rhwp-studio/tests/menu-position.test.ts`, `rhwp-studio/e2e/interface-languages.test.mjs` | No |
| A globe in the top bar and the menu Tools > Language show the languages. A choice starts the editor again and opens the same file, if it can read the file without a question | Done | `rhwp-studio/tests/language-setting.test.ts`, `rhwp-studio/tests/document-of-restart.test.ts`, `rhwp-studio/e2e/interface-languages.test.mjs` | No |
| The start, autosave and a file that does not open have texts in the language of the interface. The user reads the reason in one sentence, and the text of the engine goes to the console | Done | `rhwp-studio/tests/user-error.test.ts`, `rhwp-studio/e2e/unsupported-format-error.test.mjs` | No |
| The dialogs of recovery, comparison, history, PDF import, chart data, equation, hyperlink and print, the descriptions of the functions, and the messages for the desktop program have texts in the language of the interface | Done | `rhwp-studio/tests/compare-texts.test.ts`, `rhwp-studio/tests/recovery-ui.test.ts`, `rhwp-studio/e2e/interface-languages.test.mjs` | No |
| If an action does not work, the user reads which one in the language of the interface, and the reason only if it helps. The text of the engine goes to the console. This is also true for the commands of a table and of a menu, which said nothing before | Done | `rhwp-studio/tests/user-error.test.ts` | No |
| A test refuses Korean texts in the code of the editor outside the language files, so that no new text shows in Korean only | Done | `rhwp-studio/tests/korean-texts-in-code.test.ts` | No |
| In Arabic and Urdu, a comparison keeps the left document at the left, and the mark of a change is at its place in the page | Done | `rhwp-studio/e2e/interface-languages.test.mjs` | No |
| In Arabic and Urdu, the rail and its panel are at the left, and the page moves to the right. The arrow keys of the tabs and the edge of the panel follow this. The buttons for the borders, the captions and the page numbers stay at their real side | Done | `rhwp-studio/e2e/interface-right-to-left.test.mjs` | No |
| In Arabic and Urdu, the five panels, the list of the keys, the tabs of the headings, pages and bookmarks and the menu of the paste button go from right to left. Each key combination stays from left to right, the alignment buttons stand at their real side, and a text of the document keeps its own direction | Done | `rhwp-studio/e2e/interface-right-to-left.test.mjs` | No |
| The ten menus have the whole width of a window with less than 1,100 pixels, so that long words fit, as in Russian and German. Before, the last menus were outside the window | Done | `rhwp-studio/e2e/interface-languages.test.mjs` | No |
| The panel at the left is as wide as the names of its three tabs need. Before, the last name was cut in ten languages, for example Russian and Japanese | Done | `rhwp-studio/e2e/interface-languages.test.mjs` | No |
| The search of the commands finds a command by its name in the language of the interface, in Korean and in English. The two other languages load when the search opens | Done | `rhwp-studio/e2e/command-search-languages.test.mjs` | No |
| The dialogs of the page setup and the page border have their texts in the language of the interface, with the same words as the side panel. The reason why margins are too large also has. Before, 40 texts were Korean only | Done | `rhwp-studio/tests/korean-texts-in-code.test.ts`, `rhwp-studio/tests/page-body-limits.test.ts` | No |
| Each text of the language files is in use, so that no person translates a text that nobody sees | Done | `rhwp-studio/tests/i18n-keys.test.ts` | No |
| The English menus, titles and hints start with one capital letter, as in Google Docs. Before, some had more, for example `Select All` | Done | `rhwp-studio/tests/i18n-english-words.test.ts` | No |
| The menus, the dialogs and the side panel that came with the structure of Hancom's program have their 218 texts in all 17 languages. The Indonesian and Turkish menus also start with one capital letter | Done | `rhwp-studio/tests/i18n-catalogs.test.ts` | No |
| The five panels, the list of the keys, the paste choices and the tabs at the left have their 196 texts in all 17 languages. The commands for the commas between the thousands (자릿점) have other names than those for the decimal places in each language | Done | `rhwp-studio/tests/i18n-catalogs.test.ts` | No |
| Each key has the name that is on the keyboard of the language: `Strg+Umschalt+S` in German, `Ctrl+Maj+S` in French and `Ctrl+Mayús+S` in Spanish. The menus, the list of the keys, the tooltips and the sentences use the same names. On a Mac, the buttons of the top bar show the signs too, as the menus do | Done | `rhwp-studio/tests/key-names.test.ts` | No |
| The dialogs of the document history and the comparison have no technical words, for example `stable_id` or `identity`, in all languages | Done | `rhwp-studio/tests/i18n-catalogs.test.ts` | No |
| [Description of the HFT font format](docs/HFT-FONT-FORMAT.md) | Done | `263e0950` | No |
| Help and error texts of the command line in English. `RHWP_LANG=ko` prints the Korean texts | Done | `src/english.txt`: `the_help_of_each_command_is_in_english` | No |
| Measurements of speed and layout: [measure](measure) | Done | `measure/run.mjs`, `measure/layout.py`, `measure/tables.mjs` | No |
| A public module that paints pages in a worker, without the editor | Done | `d501bbf4`: `src/viewer.rs`, `a_viewer_paints_without_the_editor.rs` | Not checked |
| Tests that compare the page counts of 89 documents with HWP for Mac, and the tools that drive it: [tools/hancom_mac](tools/hancom_mac) | Done | `a37b58d1`: `the_page_counts_of_hancom_for_mac` | No |
| Measurements of batch edits, of several people and of HWP for Mac, also for formats of letters and for tables, with their charts | Done | `fbb60260` `03805d95` `b56aca5f` `6ae8777a`: `measure/cases/batch.mjs`, `measure/cases/program.mjs`, `measure/charts.mjs` | No |
| After a changed line, the build and the run of all 15,275 engine tests are faster: 579 → 299 seconds. The build alone: 348 → 22 seconds | Done | `Cargo.toml`: `[profile.release-test]` | No |
| All 15,543 engine tests run in 215 seconds, not in 380. One pass over the samples does the work of four, with the same counts, and the longest tests start first. The longest test needs 54 seconds, not 84. The number of processors of the computer decides how many tests run at the same time | Done | `8eac91249b` `803242fe3d` `defb20a03a`: `page_limits_of_all_samples.rs`, `tests/common/parts.rs`, `.config/nextest.toml` | No |
| All 202 browser tests run in 329 seconds, not in 480. The processors and the memory of the computer decide how many run at the same time, and the longest tests start first | Done | `1b6ce28998`: `rhwp-studio/e2e/run.mjs` | No |
| A check that types a letter, then compares the screen with the saved file and with the page after an undo. It found the faults of tables above. 5,912 letters need about one minute | Done | `fbded9cb4f`: `measure/saved_letters.rs` | No |
| Tests and measurements of 14 formats of letters, for example italic, underline, highlight, size and font. Random edits of all types are compared with a full layout | Done | `43d6e000b7` `83a9aad7e3`: `each_letter_format_is_shown_saved_and_undone.rs`, `edits_of_all_types_give_the_pages_of_a_full_layout.rs`, `measure/edits.rs`, `measure/cases/formats.mjs` | No |
| One command for all browser tests of the editor, on each computer with Chrome. 41 of 204 failed on a Mac before | Done | `50a4d885`: `rhwp-studio/e2e/run.mjs` | No |
| The browser tests can use the KoPub fonts and the other fonts of `ttfs/redistributable`, and nobody installs a font on the Mac. One test more passes | Done | `rhwp-studio/e2e/test-fonts.mjs`, `local-font-partial-enumeration-issue4741.test.mjs` | No |
| One command measures the speed, and it uses the saved times of rhwp and HWP. A full run: about 50 → 4 minutes. With the longest document only: 25 seconds | Done | `measure/run.mjs`, `measure/cases` | No |
| The comparison of all pages with the PDFs of Hancom, for two builds: about 15 → 3 minutes, with the same results. It leaves out the names of fonts before it searches a page, and it keeps the result of each page that does not change | Done | `measure/layout.py` | No |
| The sentence that Hancom requires from each program that follows its format documents. The status bar shows it with the authors when the pointer is on the ©, and the About window has it as small text | Done | `src/lib.rs`: `hancom_requires_a_sentence.rs`, `rhwp-studio/e2e/credits.test.mjs` | Yes, in a box of the About window |
| Crop of a picture in the editor (`자르기`), also in cells, text boxes, headers and footers. The file keeps the full picture, so that a crop can become larger again | Done | `picture_crop.rs`, `rhwp-studio/e2e/picture-crop.test.mjs`, `picture-crop-places.test.mjs` | No |
| A pasted, dropped or inserted picture goes into the text at the cursor, also in a table cell. `insertPicture` does the same if it gets no place on the paper | Done | `inline_picture.rs`, `rhwp-studio/e2e/picture-in-text.test.mjs` | No, it floats |
| A right-click menu for pictures: crop, replace, save, text wrap, order, rotation, caption and description. The paste command of the menus works in a web page | Done | `picture_order_and_replace.rs`, `rhwp-studio/e2e/picture-context-menu.test.mjs` | No |
| The text that other programs get from a copy did not have the text in tables, text boxes and captions. A selected table gave only the word `[표]`. The text has all of it now, with a tab between two cells | Done | `copied_text_has_objects.rs` | Yes |
| Copy without formatting (Ctrl+Shift+C) and paste without formatting (Ctrl+Shift+V), in the Edit menu and in the right-click menus. The pasted text gets the format of its place, in one step of the history. Hancom's program has no command for the copy | Done | `rhwp-studio/e2e/plain-text-clipboard.test.mjs` | No |
| Text that a user pasted while the cursor was in a footnote went into the body. It goes into the footnote now, without its format | Done | `rhwp-studio/e2e/paste-in-footnote.test.mjs` | Yes |
| If the user made or opened a document while the cursor was in a footnote, a header or a footer, the text that the user typed went nowhere | Done | `rhwp-studio/e2e/new-document-leaves-the-footnote.test.mjs` | Yes |
| New documents, tables, text boxes, headers and footers are left-aligned, not justified. The text of an opened document does not change. `setNewTextAlignment("")` gives the way of Hancom's program | Done | `new_text_alignment.rs`, `rhwp-studio/e2e/new-text-alignment.test.mjs` | No |

## What this fork does not have

The fork keeps the engine, its WebAssembly package, its command line, the editor in the browser and all tests of them. It
also keeps all test documents and PDFs. It does not have these parts of rhwp:

- The extensions for browsers and VS Code, the apps for the desktop and phones, and the packages for Flutter, Swift and C#.
- The skills and settings for coding agents, and the exercises and checkers for language models.
- Work diaries, plans, reports, news, material for releases, and rules for contributors.
- Scripts that no test, no other script and no measurement uses.
- The parts of the PDF package `pdf_oxide` that the import does not use: the converters for Office files, the writer, the
  signatures, and the interfaces for C, Python and JavaScript. An old `zip` package with known security problems went with them.
- The module `render_backend`, a common interface for the drawing code that nothing used.
- The AI panel of the editor, which sent parts of a document to a provider with the key of the user. The editor deletes a key
  that the panel stored in the browser (`tests/no-ai-panel.test.ts`).

If you need one of these, use [rhwp](https://github.com/edwardkim/rhwp).
