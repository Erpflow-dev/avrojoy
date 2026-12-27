# Phone checks

Checked on 27 December 2026 on two simulated phones: Android 9 (720 x 1280) and Android 17 (720 x 1600). **On a real phone
only for a short time:** its owner installed it, typed English in a chat app and reported that it works. `python tools/phone.py --check` repeats the first part: a small second app taps the real keys and reads what arrives.

| Check | Wanted | Result |
|---|---|---|
| All checks of `phone/check`, on both phones | all pass | 52 of 52 on both. Before that, one check failed twice on Android 17: Android did not open the window of the check for five seconds. The check now asks for it again |
| English, Avro, Bijoy | whole sentences are right, with joined letters and signs | pass |
| Suggestions | a tap puts the word in and is remembered; a sentence sign takes the place of the space after it | pass |
| Offered words, English | the rest of the word, a correction, the next word; also at the end of an older word and in a web page | pass |
| Offered words, Avro and Bijoy | the rest of the word; while a Bijoy sign waits for its letter, only the sign | pass |
| A tapped word where its first letters were typed earlier | it takes the place of all of them, in text boxes and web pages | failed in web pages (`আআমারও`), corrected, pass |
| A word corrected in the middle of a text | no second space, none before a full stop | failed, corrected, pass |
| Where no words may be offered | password, e-mail and address boxes, boxes that ask for none, inside a word, a selected part | pass |
| Rude words | none is offered unasked | failed (the big Bangla list had some, `খান` led to one), corrected, pass |
| Text boxes that change what is typed: capitals only, three letters at most, web pages | nothing doubled, nothing lost | pass |
| Tap elsewhere in the middle of a word, type over a selection, turn the phone, leave and come back | the word stays as it is, once | pass |
| Turn the phone in an app that turns its own page | the keys stay | failed (the keyboard was empty), corrected, pass |
| The app empties the box, as "Send" does in a chat | the old suggestions go | failed, corrected, pass |
| Password boxes | plain letters, no suggestions, nothing remembered | pass |
| Settings: height, colours, which keyboards, forgetting words | take effect at once | failed in the middle of a word (forgotten words came back), corrected, pass |
| Android's own copy to a new phone | the chosen words stay on this phone | failed, corrected, pass (Android 17) |
| 320 dp wide with the largest text, also sideways | every letter is inside its key; half of a sideways screen stays free | pass, measured in pictures |
| Contacts, Messages, search in Android's settings | Bangla arrives, the Enter key says Next, Done or Search | pass; nothing was saved or sent |
| Screen reader TalkBack, Android 17 | has a name for each key, types when the finger leaves it | failed (wanted a second tap), corrected, pass; the voice itself was not listened to |
| From the finger to the letter, 200 keys | 30 ms or less | half within 4 to 7 ms (Android 17) and 8 to 21 ms (Android 9) in Avro, 2 to 5 ms in English; nine of ten in Avro within 13 to 24 ms and, slower than wanted, 29 to 87 ms |
| Memory of the keyboard | 60 MB or less | 34 to 44 MB (Android 9), 38 to 52 MB (Android 17); it does not grow with typing or with 36 boxes opened one after the other |
| Size of the app file | 5 MB or less | 3.0 MB |
| Permissions | none, also not for the internet | none |
| Name or path of the builder in the file | none | none |
| Libraries fit phones with 16 KB memory pages | yes | yes (`zipalign -c -P 16 4`) |
| Copy without the Bijoy layouts | Avro only, all checks pass | 52 of 52 on both, for the app on GitHub. Before that, three web page checks failed: a phone that has just been started takes longer than the checks wait to open its first web page. Now they start after that page |

Not tried: Bangla on a real phone, typing fast with two thumbs, Chrome itself (its web view was used), WhatsApp, Facebook, Samsung's and
Xiaomi's changed Android, a screen reader on Android 9.

## Known limits

- Right after the phone starts, before it is unlocked for the first time, Android shows its own keyboard.
- An app that restarts its window without a cursor gets nothing typed until the box is tapped (seen on a busy Android 9).
- The next word is offered in English only. In Bangla the rest of a word is offered after two letters.
- Bijoy: when a joined letter is interrupted by a space that is taken back, র্ goes in front of its second half only.
- Words come from fixed lists. The keyboard learns the words that are tapped, not those that are typed.
- No swipe typing, voice, emoji or clipboard. No fixed Avro layouts such as Probhat, no Bijoy Classic.
- The app on GitHub is signed with a lasting key. A copy you built yourself has another key: uninstall it first.
