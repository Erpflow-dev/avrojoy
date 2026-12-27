//! Runs as its own program, so no other test has loaded the word list yet.
use avrojoy_text::bijoy::Action;
use avrojoy_text::suggest;
use avrojoy_text::typing::{Config, Mode, Mods, Typing};

#[test]
fn first_letters_do_not_wait_for_the_word_list() {
    let mut t = Typing::new(Config::default(), Mode::Avro(0), 0, Default::default());
    t.set_mode(Mode::Avro(0));
    let mut out = Vec::new();
    assert!(t.press(0x4B, Mods::default(), &mut out));
    assert_eq!(out, [Action::Text("ক".into())]);
    assert!(t.list().0.len() <= 1);
    assert!(!suggest::loaded());
}
