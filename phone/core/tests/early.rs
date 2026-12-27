//! Runs as its own program, so no other test has loaded the word list yet.
use avrojoy_phone::Board;
use avrojoy_text::suggest;

#[test]
fn words_before_the_list_is_there() {
    let mut b = Board::new(true, true, "");
    b.set_mode(1);
    let mut word = String::new();
    for c in "AMI".chars() {
        word = b.key(c as u32, Some(&word)).word;
    }
    assert_eq!(word, "আমি");
    assert!(!suggest::loaded());
}
