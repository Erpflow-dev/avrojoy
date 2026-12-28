# Checks of the Word buttons

Checked on 27 December 2026 on one PC: Windows 11 Pro, Word 2021 64-bit, the installed add-on, always on copies.
"Same look" means: `tools/samelook.py` compares every piece of text, its size, bold, colour, tables, pictures, links,
notes and so on in the two saved files, and finds nothing different except the names of Bangla fonts.
English letters in a Bangla font count as a difference.

| Check | Wanted | Result |
|---|---|---|
| A real 5-page Bijoy document with five tables: to Unicode, back to Bijoy, two times Ctrl+Z | same look each time | pass, 1,073 pieces |
| A test document with everything (`word/tests/mixed.ps1`): sizes, lists, table, picture, link, comment, bookmark, notes, text box, header, contents list | same look each time | pass, 145 pieces |
| Text after two times Ctrl+Z | exactly as before | pass |
| 114 pages to Unicode | under 30 s for 100 pages; same look | 21 to 24 s; pass, 21,442 pieces |
| 114 pages back to Bijoy | under 30 s for 100 pages | **missed: 55 to 74 s** |
| 114 pages, there and back, then two times Ctrl+Z | same look, same text | pass |
| Some lines, or one column of a table, selected | only that changes | pass |
| Check document: Bijoy in Calibri, missing fonts, Bangla in Arial, slips such as দু:খ | found and repaired, নাম:রহিম left alone | pass, after a fix: । came out in the font Mangal |
| 172 Bijoy lines put in a wrong font | recognised | 171 |
| 1,000 English words from computer texts, each alone, in small letters / with a capital / in capitals | not ticked as Bijoy | 0 / 0 / 0; a single word in doubt gets a row without a tick |
| Labels such as (ii), (iv), No.: | not taken for Bijoy | pass |
| Another Bangla font for the whole document | only the font changes | pass with Kalpurush, Siyam Rupali and Nirmala UI |
| Numbers to English and to Bangla | right | pass |
| Send-ready | the fonts are inside the saved file | pass for SutonnyMJ and Kalpurush |
| Protected document, tracked changes in it, a locked field in the middle | a plain message, nothing changed | pass |
| No document, empty document | a plain message | pass |
| The tab, the check window and a message | as designed | pass, pressed on the real ribbon |
| Memory of Word before a button / after converting / after a check | small | 98 / 102 / 103 MB |
| Removing the add-on and installing it again | Word forgets it, then has it again | pass |
| Rules (`cargo test`) and linter | all pass, nothing | pass |
| 32-bit add-on | loads | loads in a 32-bit program; **not tried in a 32-bit Word** |
| 20 small documents for the points that two reviews raised (`word/tests/cases.ps1`): English in a style, tracked changes in a header, text boxes in a group and on a canvas, a picture selected, locked fields, bookmarks and comments, older SutonnyMJ codes and so on | as described there | pass |
| A font installed while Word is open | the list in the ribbon stays in order | pass; the new font appears after Word is started again |
| Add-on for the wrong Word (32-bit or 64-bit) | the script says so and changes nothing | pass |
| Windows 7 | needs nothing newer at the start | `tools/win7.py` finds nothing; **not tried on a real Windows 7** |
| Word 2010, 2013, 2016, 2019, Microsoft 365 | works | open |
| Send-ready with a font that may not be put inside | offers Unicode in a font that may, or a PDF | the change to Unicode: pass; the PDF: **not tried** |
| The questions for Track Changes and for characters that cannot be converted | asked, and the answer counts | pass |

Checked on 28 December 2026, on the same PC, with the add-on loaded by a Word of its own:

| Check | Wanted | Result |
|---|---|---|
| Old AdarshaLipi text to Unicode, a real 19-page document | readable, same look | pass, 3,820 words, 7,172 pieces; the pages break in other places |
| Word started by opening a file with missing fonts | one question | pass, about 3 s after the start; 4 s with the 19 pages |
| "Yes": a font to install, old Bijoy and AdarshaLipi text | the font is there, the text is readable, the file on the disk is as before | pass |
| "No" | nothing changed | pass |
| A file whose fonts are all here, or that has a font inside which Word uses | no question | pass |
| A protected file | says why the text cannot be changed | pass |
| A file from the internet | no question in Protected View, one after Enable Editing | pass |
| The tick "Check files when opened" taken away | no question | pass |
| Another program opens a file, without a window or with messages switched off | no question | pass |
| Fonts inside a file, on a PC without them | Word draws with them | Mukti, SolaimanLipi, AponaLohit, Jamrul, Bangla, BenSen: yes. **Nikosh and NikoshBAN: no**, so Send-ready no longer offers the Nikosh fonts. SutonnyMJ and Kalpurush: not tried |
| ঃ typed as a colon, after a space or a number (`নাম ঃ`) | becomes `:`; ঃ behind a letter stays | pass after a fix, on the 19-page document: 17 changed, 52 kept. Before, AdarshaLipi text kept it, and Unicode fonts draw a dotted circle there. Check document repairs files that were converted earlier |

## Known limits

- The look at an opened file goes by the names of the fonts. Bijoy text in a font such as Calibri is found by
  Check document only.

- Another font has other widths. The 5-page document became 7 pages in Kalpurush, 8 in Siyam Rupali and 6 in
  Nirmala UI. In SutonnyOMJ, the Unicode twin of SutonnyMJ, it stayed at 5.
- List and page numbers that Word writes itself keep the Bijoy font, because Word cannot write them in Bangla.
- When one Bangla letter is split between two formats, the whole letter gets the format of its first part.
- Kalpurush ANSI, Siyam Rupali ANSI and a few others have codes of their own, not those of Bijoy. Text in them is left
  alone.
- Older SutonnyMJ files use some codes in another way. They are read by the letters around them; `Ð` stays the one that
  can be taken wrongly: at the start of a word or after a number it is a hyphen, inside a word ণ্ড.
- A comment on one single letter: that letter stays in Bijoy and is reported, because Word would delete the comment.
- Lists to choose from and locked fields stay as before and are reported.
- A block selected with Alt and the mouse is refused: Word tells an add-on only the whole lines.
- On the way back to Bijoy a few codes return as twins that look the same.
- Check document offers another font for a missing one. Installing the missing font comes with Setup.
- After the first check the word list stays in memory until Word closes.

## Do it again

Close Word first. `powershell -File word\tests\buttons.ps1 <file> <folder> run:ToUnicode save:there undo:1 save:undone`
presses the installed buttons in a hidden Word. `powershell -STA -File word\tests\cases.ps1` runs the small documents. `word\tests\screen.ps1` does it on the screen and takes pictures.
