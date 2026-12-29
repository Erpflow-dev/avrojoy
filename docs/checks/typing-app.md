# Checks of the typing app

Checked on 27 December 2026 on one PC: Windows 11 Pro, release build.
"Open" means: not checked yet.

| Check | Wanted | Result |
|---|---|---|
| Program size | small | 5.2 MB, one file, no other files needed |
| Memory, hidden, typing English | 10 MB or less | 1.6 MB |
| Memory after 200 Avro words, with suggestions | 25 MB or less | 16.4 MB |
| Processor time while idle | under 0.1 s in 60 s | 0.000 s in 45 s |
| Rules (`cargo test`) | all pass | pass |
| Linter (`cargo clippy -- -D warnings`) | nothing | nothing |
| Two starts at once leave one running | yes | pass |
| Hiding, second start, hidden at the next start | yes | pass |
| Tray icon comes back after Explorer restarts | yes | pass, with Windows' own message sent by the test |
| Settings opens once and does not touch the clipboard | yes | pass |
| Windows' own old OpenGL instead of a graphics driver (`--old-gl`): Settings, writing pad, Setup | they open and look the same | pass after a fix. Before, a message came instead of the window. Not tried on a real PC without a driver |
| Typing into a real text box: Avro, Bijoy, Caps Lock, right Alt, a click in the middle of a word, after sleep | right text | pass |
| 200 words, one key right after the other, in a plain text box | no letter lost | pass |
| 160,000 random runs of 12 keys, all 8 keyboards | never erase text that was there before | pass (rules only, without Windows) |
| Clicking the bar keeps the text cursor | yes | pass |
| "Number pad types 123" with Avro, in a plain text box and one like Notepad's, slow and fast: 12.50 behind and before a word | right text | pass. With Bijoy the number pad gave 123 before too |
| Suggestion list under the cursor, Down picks a word | yes | pass |
| Word: Avro, Bijoy, corrections, list, new line, middle of a line, fast | right text | pass |
| Excel: the same, also under a cell that begins the same (Excel completes the word) | right text | pass, after a fix: খাতা under কলম became কখাতা |
| Chrome: text box, rich text, address bar with a completed search, a form field that takes only Bangla letters | right text | pass, after a fix in the address bar |
| Notepad of Windows 11 | right text | pass, after a fix: quick corrections left letters behind |
| Bijoy Unicode র্ typed after its letter, in all four | right text | pass, after a fix: in Excel the র্ was lost |
| 60,000 random runs with র্ | only its own letter is typed again | pass (rules only) |
| Windows search, Edge, Firefox, LibreOffice | right text | open |
| 150% scaling | nothing cut | pictures only; not on a real screen |
| Start with Windows | works | open |
| Windows 7, 64 and 32 bit | builds, needs nothing newer | both build (`tools/win7.py` finds nothing newer); **not tried on a real Windows 7** |

Looked at as pictures: bar, tray icon, suggestion list, every Settings page and the writing pad, each in light and
dark; the bar and the list also in high contrast.

## Known limits

- Notepad of Windows 11 mixes up letters above about 20 keys a second. At 28 keys a second it does so with plain
  English and without Avrojoy too.
- Firefox can complete addresses in its address bar; corrections there are not looked after yet.
- The first word after the program starts has no suggestions when it is typed faster than the word list loads.
- A shortcut key whose release gets lost, as when Windows asks for administrator rights, eats that letter once.
- In fixed Avro layouts the first vowel after switching to Bangla or after a click is a sign (া), not a letter (আ), as in
  the original. After a space it is a letter.
- Not tried: keyboards with an AltGr key, touch screens, screen readers in Settings and the writing pad.
