# Checks of the typing app

Checked on 27 December 2026 on one PC: Windows 11 Pro, release build.
"Open" means: not checked yet.

| Check | Wanted | Result |
|---|---|---|
| Program size | small | 5.2 MB, one file, no other files needed |
| Memory, hidden, typing English | 10 MB or less | 1.6 MB |
| Memory after 200 Avro words, with suggestions | 25 MB or less | open |
| Processor time while idle | under 0.1 s in 60 s | 0.000 s in 45 s |
| Rules (`cargo test`) | all pass | pass |
| Linter (`cargo clippy -- -D warnings`) | nothing | nothing |
| Two starts at once leave one running | yes | pass |
| Hiding, second start, hidden at the next start | yes | pass |
| Tray icon comes back after Explorer restarts | yes | pass, with Windows' own message sent by the test |
| Settings opens once and does not touch the clipboard | yes | pass |
| Typing into a real text box | all cases | open |
| Clicking the bar keeps the text cursor | yes | open |
| Suggestion list under the cursor | yes | open |
| Notepad, Word, Chrome, Windows search by hand | all | open |
| 150% scaling | nothing cut | pictures only; not on a real screen |
| Start with Windows | works | open |
| Windows 7, 64 and 32 bit | builds, needs nothing newer | both build (`tools/win7.py` finds nothing newer); **not tried on a real Windows 7** |

Looked at as pictures: bar, tray icon, suggestion list, every Settings page and the writing pad, each in light and
dark; the bar and the list also in high contrast.
