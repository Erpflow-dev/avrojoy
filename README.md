<p align="center"><img src="assets/logo.svg" width="128" alt="Avrojoy logo: a key with the Bangla letter অ"></p>
<h1 align="center">Avrojoy</h1>
<p align="center">Avro and Bijoy style Bangla typing in one small app.<br>অভ্র ও বিজয়, এক অ্যাপে।</p>

**Status: the typing app and the Word buttons are being tested. There is nothing to download yet.** Fonts and Setup come next.

## What it is meant to do

- Type Bangla in every program with Avro Phonetic, fixed Avro layouts or Bijoy layouts. Install one kind or both.
- Suggest words while you type.
- Install only the Bangla fonts you need.
- Convert documents between Bijoy text and Unicode, keeping size, bold, colour and tables.
- Stay small, fast and offline. Nothing you type leaves your computer.

## Systems

Windows 10 and 11 come first. It also builds for Windows 7, but nobody has tried it there yet. Linux and macOS are planned.

## Try it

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

## Licence: non-commercial use only

Avrojoy is free, and it is not a commercial project. You may use, share and change it for any non-commercial purpose,
such as personal use, study, teaching, charity or government work. **Nobody may sell it or use it for commercial
purposes.** The full terms are in [LICENSE](LICENSE) (PolyForm Noncommercial 1.0.0).

Parts that come from other projects keep their own licences. Files based on Avro Keyboard are marked as
Mozilla Public License 2.0, because their authors chose that.

## Credits

The Avro Phonetic rules come from [Avro Keyboard](https://www.omicronlab.com/) by OmicronLab. The letter in the logo is
from the [Kalpurush](https://github.com/potasiyam/Kalpurush) font (Open Font License).

Avrojoy is an independent project. It is not made or approved by OmicronLab or by the owners of Bijoy.
