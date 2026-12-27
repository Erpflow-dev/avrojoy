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
| Typing into a real text box: Avro, Bijoy, Caps Lock, right Alt, a click in the middle of a word, after sleep | right text | pass |
| 200 words, one key right after the other | no letter lost | pass |
| 160,000 random runs of 12 keys, all 8 keyboards | never erase text that was there before | pass (rules only, without Windows) |
| Clicking the bar keeps the text cursor | yes | pass |
| Suggestion list under the cursor, Down picks a word | yes | pass |
| Notepad, Word, Chrome, Windows search by hand | all | open |
| Excel cells and browser address bars, which complete words by themselves | no letters left behind | open; the review expects a fault here |
| 150% scaling | nothing cut | pictures only; not on a real screen |
| Start with Windows | works | open |
| Windows 7, 64 and 32 bit | builds, needs nothing newer | both build (`tools/win7.py` finds nothing newer); **not tried on a real Windows 7** |

Looked at as pictures: bar, tray icon, suggestion list, every Settings page and the writing pad, each in light and
dark; the bar and the list also in high contrast.

## Known limits

- The first word after the program starts has no suggestions when it is typed faster than the word list loads.
- A shortcut key whose release gets lost, as when Windows asks for administrator rights, eats that letter once.
- In fixed Avro layouts the first vowel after switching to Bangla or after a click is a sign (া), not a letter (আ), as in
  the original. After a space it is a letter.
- Not tried: keyboards with an AltGr key, touch screens, screen readers in Settings and the writing pad.
