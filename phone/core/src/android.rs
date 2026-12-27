//! The bridge to Java, class avrojoy.phone.Core. There is one board for the whole app.
//! Answers are lines of text, because a word never has a line break in it.
//! A fault here becomes a Java exception; it never ends the app.

use crate::{Board, Label, Reply};
use avrojoy_text::suggest;
use avrojoy_text::typing::Config;
use jni::EnvUnowned;
use jni::errors::{Error, ThrowRuntimeExAndDefault};
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint};
use std::sync::{Mutex, PoisonError};

static BOARD: Mutex<Option<Board>> = Mutex::new(None);

/// Runs `work` with the board and what stands before the cursor, and hands its answer to Java.
fn answer<'a>(mut env: EnvUnowned<'a>, before: JString<'a>, work: impl FnOnce(&mut Board, Option<&str>) -> String) -> JString<'a> {
    env.with_env(|env| -> Result<_, Error> {
        let before = if before.is_null() { None } else { Some(before.try_to_string(env)?) };
        let mut board = BOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let text = work(board.get_or_insert_with(|| Board::new(true, true, "")), before.as_deref());
        JString::from_str(env, text)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// First line: fresh, over, used, delete, chosen. Then the word, then the suggestions.
fn lines(r: Reply) -> String {
    let mut text = format!("{} {} {} {} {}\n{}", r.fresh as u8, r.over as u8, r.used as u8, r.delete, r.chosen, r.word);
    for word in &r.list {
        text.push('\n');
        text += word;
    }
    text
}

#[unsafe(no_mangle)]
extern "system" fn Java_avrojoy_phone_Core_bijoy(_: EnvUnowned, _: JClass) -> jboolean {
    Config::default().bijoy
}

#[unsafe(no_mangle)]
extern "system" fn Java_avrojoy_phone_Core_start<'a>(
    env: EnvUnowned<'a>,
    _: JClass<'a>,
    avro: jboolean,
    bijoy: jboolean,
    choices: JString<'a>,
) -> JString<'a> {
    // The word list takes a moment. Until it is there, words come without suggestions.
    let _ = std::thread::Builder::new().spawn(suggest::preload);
    answer(env, choices, |board, choices| {
        *board = Board::new(avro, bijoy, choices.unwrap_or_default());
        board.modes().join("\n")
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_avrojoy_phone_Core_key<'a>(env: EnvUnowned<'a>, _: JClass<'a>, key: jint, before: JString<'a>) -> JString<'a> {
    answer(env, before, |board, before| lines(board.key(key as u32, before)))
}

#[unsafe(no_mangle)]
extern "system" fn Java_avrojoy_phone_Core_pick<'a>(env: EnvUnowned<'a>, _: JClass<'a>, i: jint, before: JString<'a>) -> JString<'a> {
    answer(env, before, |board, before| lines(board.pick(i as usize, before)))
}

#[unsafe(no_mangle)]
extern "system" fn Java_avrojoy_phone_Core_offer<'a>(env: EnvUnowned<'a>, _: JClass<'a>, before: JString<'a>) -> JString<'a> {
    answer(env, before, |board, before| lines(board.offer(before)))
}

#[unsafe(no_mangle)]
extern "system" fn Java_avrojoy_phone_Core_end<'a>(env: EnvUnowned<'a>, _: JClass<'a>) -> JString<'a> {
    answer(env, JString::null(), |board, _| {
        board.end();
        String::new()
    })
}

/// Goes to that keyboard. Each line of the answer is a key: row, number, letter, number with Shift, letter with Shift.
#[unsafe(no_mangle)]
extern "system" fn Java_avrojoy_phone_Core_mode<'a>(env: EnvUnowned<'a>, _: JClass<'a>, i: jint) -> JString<'a> {
    answer(env, JString::null(), |board, _| {
        board.set_mode(i as usize);
        let line = |row: usize, a: &Label, b: &Label| format!("{row}\t{}\t{}\t{}\t{}", a.key, a.text, b.key, b.text);
        let rows = board.rows();
        let keys = rows.iter().enumerate().flat_map(|(i, row)| row.iter().map(move |(a, b)| line(i, a, b)));
        keys.collect::<Vec<_>>().join("\n")
    })
}

/// The remembered words after a new choice, else nothing.
#[unsafe(no_mangle)]
extern "system" fn Java_avrojoy_phone_Core_choices<'a>(env: EnvUnowned<'a>, _: JClass<'a>) -> JString<'a> {
    answer(env, JString::null(), |board, _| board.new_choices().unwrap_or_default())
}
