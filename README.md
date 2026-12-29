<p align="center"><img src="assets/logo.svg" width="128" alt="Avrojoy logo: a key with the Bangla letter অ"></p>
<h1 align="center">Avrojoy</h1>
<p align="center">Avro and Bijoy style Bangla typing in one small app.<br>অভ্র ও বিজয়, এক অ্যাপে।</p>
<p align="center">
<a href="https://github.com/Erpflow-dev/avrojoy/releases/download/v0.3.6/AvrojoySetup.exe"><img src="assets/download.svg" height="64" alt="Download for Windows 10 and 11"></a>
<a href="https://github.com/Erpflow-dev/avrojoy/releases/download/v0.3.6/AvrojoySetup-Windows7.exe"><img src="assets/download-windows7.svg" height="64" alt="Download for Windows 7, 8 or a 32-bit Windows"></a>
<a href="https://github.com/Erpflow-dev/avrojoy/releases/download/v0.3.6/Avrojoy.apk"><img src="assets/download-android.svg" height="64" alt="Download for Android 9 or later"></a>
</p>

**Status: test version, 0.3.6.** It was tested on one Windows 11 PC so far. If something goes wrong, please
[tell us](https://github.com/Erpflow-dev/avrojoy/issues).

## Download

With the buttons above, or here. All versions are on the [releases page](https://github.com/Erpflow-dev/avrojoy/releases).

| Your device | File |
|---|---|
| Windows 10 or 11 | [AvrojoySetup.exe](https://github.com/Erpflow-dev/avrojoy/releases/download/v0.3.6/AvrojoySetup.exe) |
| Windows 7, 8, or a 32-bit Windows | [AvrojoySetup-Windows7.exe](https://github.com/Erpflow-dev/avrojoy/releases/download/v0.3.6/AvrojoySetup-Windows7.exe). Nobody has tried it on a real Windows 7 yet |
| An Android phone, Android 9 or later | [Avrojoy.apk](https://github.com/Erpflow-dev/avrojoy/releases/download/v0.3.6/Avrojoy.apk). [How to install it](#on-the-phone) |

Or install from the command line, on Windows 10 or 11: press the Windows key, type `cmd`, press Enter, paste this line and
press Enter. It downloads Setup and starts it.

```bat
curl -fL -o "%TEMP%\AvrojoySetup.exe" https://github.com/Erpflow-dev/avrojoy/releases/download/v0.3.6/AvrojoySetup.exe && "%TEMP%\AvrojoySetup.exe"
```

In Setup, tick the fonts you want, and press Install. Then F12 switches between English and Bangla. The file is not signed,
so Windows may warn about an unknown publisher. These files have the Avro keyboards, not Bijoy: its layout files belong to
their owner.

## What it is meant to do

- Type Bangla in every program with Avro Phonetic, fixed Avro layouts or Bijoy layouts. Install one kind or both.
- Suggest words while you type.
- Type 123 with the number pad while Avro is on, if you want: Settings, Typing.
- Install only the Bangla fonts you need.
- Notice, when you open a Word file from another computer, that its Bangla font is missing. Avrojoy offers to install the
  font, or to change the text so that you can read it.
- Convert documents between Bijoy text and Unicode, keeping size, bold, colour and tables. Old AdarshaLipi text becomes
  Unicode too.
- Stay small and fast. Nothing you type leaves your computer. Avrojoy uses the internet only when you press
  "Check for updates" in Settings.

## Systems

Windows 10 and 11 come first. There is a file for Windows 7 too, not yet tried there. There is an [Android keyboard](#on-the-phone) too. Linux and macOS are planned.

## Build it yourself

You need Windows and [Rust](https://rustup.rs) with the Visual Studio build tools.

```
cargo run --release
```

Press F12 to switch between English and Bangla. This public copy has the Avro keyboards only: the Bijoy layout files
belong to their owner and are not in it.

- `cargo test` checks the typing rules.
- `cargo test -p avrojoy --test live -- --ignored --test-threads=1` types on your real keyboard into a test window.
  Close other Bangla keyboards first, and do not touch the keyboard or mouse until it ends.
- Windows 7: `cargo build --release -p avrojoy -Zbuild-std=std,panic_abort --target x86_64-win7-windows-msvc` (or `i686-...`) with
  `RUSTC_BOOTSTRAP=1` set. Then `python tools/win7.py <program>` looks for functions that Windows 7 does not have.

### The Word buttons

They add a tab named Avrojoy to Word: Bijoy to Unicode and back, a check of the document, fonts, numbers, and a button
that puts the fonts inside the file. Close Word, then:

```
cargo build -p avrojoy_word --profile word
powershell -ExecutionPolicy Bypass -File tools\word-addon.ps1
```

For a 32-bit Word add `--target i686-pc-windows-msvc` to the first line, and
`-From target\i686-pc-windows-msvc\word\avrojoy_word.dll` to the second.

The same script with `-Remove` takes the tab away. What was tested is in [docs/checks/word.md](docs/checks/word.md).

### Setup

One file that installs, updates and removes Avrojoy for you alone, without administrator rights, and adds only the
Bangla fonts you tick. It needs Python 3 to build:

```
rustup component add rust-src
python tools/build.py
```

That makes `target/setup/AvrojoySetup.exe`, and `AvrojoySetup-Windows7.exe` for older or 32-bit Windows.

- The file is not signed, so Windows may warn about an unknown publisher.
- `AvrojoySetup.exe --quiet` installs without a window. To update or uninstall Avrojoy, open its Settings. Installed apps in Windows
  can uninstall it too.
- On Windows 7, 8 and Windows 10 before version 1809, Windows asks for an administrator when fonts are added.
- In it are 19 free Bangla fonts, unchanged: AdorshoLipi, AponaLohit, Bangla, BenSen, BenSenHandwriting, Ekushey Lohit,
  Jamrul, Kalpurush, Mitra Mono, Mukti, MuktiNarrow, Nikosh (five of them), Sagar, Siyam Rupali and SolaimanLipi. Whose they are
  and their licences: [fonts/free/Licences.txt](fonts/free/Licences.txt).
- What was tested is in [docs/checks/setup.md](docs/checks/setup.md).

### On the phone

An Android keyboard with the same typing rules, for Android 9 and later. It asks for no permission, also not for the
internet, and remembers nothing from password boxes. It was tested on two simulated phones and used for a
short time on one real phone. Above the keys it offers words: in English the rest of
the word, a correction and the next word; in Avro and Bijoy the rest of the word. The text changes only when you tap one, and the
words you tapped come first the next time you begin them.

1. Open this page on the phone and get [Avrojoy.apk](https://github.com/Erpflow-dev/avrojoy/releases/download/v0.3.6/Avrojoy.apk).
2. Open the file. Android asks whether your browser may install apps: allow it, go back, and press Install. Android may also
   warn because the app does not come from its store.
3. Open Avrojoy and follow its two steps: turn the keyboard on, then choose it.

The key with the globe switches between English and Avro. Like the files for Windows, this one has no Bijoy keyboard.

To build it yourself you need Python 3, a Java of 17 or newer, Google's Android tools (build tools, platform and NDK), and:

```
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
python tools/phone.py
```

`python tools/phone.py --check` presses the real keys on every simulated phone that is running. What was tested is in
[docs/checks/phone.md](docs/checks/phone.md).

## Licence: non-commercial use only

Avrojoy is free, and it is not a commercial project. You may use, share and change it for any non-commercial purpose,
such as personal use, study, teaching, charity or government work. **Nobody may sell it or use it for commercial
purposes.** The full terms are in [LICENSE](LICENSE) (PolyForm Noncommercial 1.0.0).

Parts that come from other projects keep their own licences. Files based on Avro Keyboard are marked as
Mozilla Public License 2.0, because their authors chose that. The fonts in `fonts/free` belong to their makers and have
licences of their own.

## Credits

The Avro Phonetic rules come from [Avro Keyboard](https://www.omicronlab.com/) by OmicronLab. The letter in the logo is
from the [Kalpurush](https://github.com/potasiyam/Kalpurush) font (Open Font License). The English words that the phone keyboard
offers come from the [Google Books Ngram Corpus](https://books.google.com/ngrams), by way of
[these lists](https://github.com/orgtre/google-books-ngram-frequency)
([CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), shortened and with words added).

Avrojoy is an independent project. It is not made or approved by OmicronLab or by the owners of Bijoy.
