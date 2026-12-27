# Setup checks

Checked on 27 December 2026 on one PC: Windows 11 Pro, Word 2021 64-bit. Every row was a real install for the Windows user,
worked with the keyboard. Afterwards the PC was compared with a list from before (fonts, font files, registry entries, start
menu, programs): no difference.

| Check | Wanted | Result |
|---|---|---|
| Size of the public Setup: Windows 10 and 11 / Windows 7 | small, one file | 10.3 MB / 9.9 MB, with 19 free font families |
| Window appears after | at once | 0.1 to 0.6 s |
| Install without a window (`--quiet`), no fonts | fast | 0.5 s |
| Avro and Bijoy, Avro only, Bijoy only | the choice is kept, the bar starts, the Start menu leads to it | pass |
| Public Setup, both files | offers no Bijoy keyboard, installs, starts, removes | pass; the Windows 7 file was tried on Windows 11 |
| Installed apps | name, version, icon, size | pass |
| Buttons for Word | both the 64-bit and the 32-bit part load | pass; Word 2021 64-bit uses it, **not tried in a 32-bit Word** |
| Add SutonnyOMJ and RinkiyMJ | there, other fonts untouched | pass |
| Fonts that the PC has already | shown as "Installed", left alone | pass |
| A new font while Word is open | usable without starting Word again | pass: the open document used it at once |
| All 87 families of the full Setup | works | 61 s, in a test folder; Windows needs about a quarter of a second for each file |
| Update from 0.2.0 to 0.2.1 while the bar and Settings are open | both close, settings stay, the bar comes back | pass, 1.3 s |
| Update from 0.3.0 to 0.3.1 while Word still has the buttons of an older version loaded | installs, Word stays open and keeps its old buttons until it is started again | pass, with the Setup that also has Bijoy. The code of 0.3.0 failed a test of this |
| "Check for updates" and "Update now" in Settings, in a copy named 0.1.0 | finds 0.2.0 on GitHub, fetches it, opens its Setup | pass, 2.3 s; the last click in Setup was not made |
| The same in a copy with the Bijoy keyboard | says that the file on GitHub has no Bijoy, offers no update | pass |
| Remove without a window while the bar runs | everything gone except settings and fonts | pass, 0.4 s |
| Remove while Word uses the buttons | a plain message, nothing removed | pass |
| Remove together with the fonts | only fonts from Avrojoy go | pass |
| Remove a font that another program has open | that one stays and is named, the others go | pass; the next removal takes it |
| Minimise Setup, and close it twice, while it installs | it finishes | pass |
| A Setup file that is not complete | says so, installs nothing | pass |
| Typing with the program from the Setup file, 64-bit and 32-bit | the ten live tests of `app/tests/live.rs` | pass, both |
| Memory of the installed bar | small | 2.4 MB |
| Name of the Windows user or a path of the builder inside a Setup file | none | none |
| Bijoy layouts and fonts that may not be passed on, in the public files | none | none |
| Windows Defender | nothing found | nothing found in all four files |
| Rules (`cargo test`) and linter | all pass, nothing | pass, 121 tests |
| Windows 7 | needs nothing newer at the start | `tools/win7.py` finds nothing; **not tried on a real Windows 7** |

Not tried: the administrator question that Windows 7 and early Windows 10 ask for fonts, a PC without a graphics driver, other
virus scanners, the warning of Windows (SmartScreen) for a file from the internet, fonts after a restart of Windows.

## Known limits

- The Setup files are not signed, so Windows may warn before it starts a downloaded one.
- When fonts are removed with Avrojoy, there is no progress to see. With all 87 families that takes about a minute.
- When one style of a font was in use during the removal, that style stays, and Setup shows the family as "Installed".
- A second update while the same Word or Writing Pad is still open is refused with a message.
- Windows 7: removing the fonts removes them for everyone on the PC. After "No" to the administrator question the reason shown
  is not the right one.

## Do it again

`python tools/build.py` builds the files into `target/setup`. The live tests: `cargo test --release -p avrojoy --test live --
--ignored --test-threads=1`, with the screen on and nobody typing.
