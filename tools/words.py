"""Makes the English words that the phone keyboard offers, phone/core/src/english.txt and pairs.txt.

    python tools/words.py 1grams_english.csv 2grams_english.csv

Both lists are from https://github.com/orgtre/google-books-ngram-frequency (folder ngrams), made from the Google Books Ngram
Corpus, version 3. Licence of both: Creative Commons Attribution 3.0, https://creativecommons.org/licenses/by/3.0/
"""
import csv
import pathlib
import sys

OUT = pathlib.Path(__file__).resolve().parent.parent / "phone" / "core" / "src"
# Pieces of words, and words that nobody wants to be offered.
NOT = set("""bbe don une ist re ca da er op mo bi yi hu dis ain non gen sec sur chi mar dem café Halseth LORD shit fuck fucking cock dick
bitch negro bastard pussy ass anal cum penis crap damn damned rape hell vaginal""".split())
# The lists cut "don't" into two words, so these are ours. They go among the most common words.
SHORT = """don't I'm it's that's can't didn't I'll you're I've he's won't there's let's isn't doesn't wasn't what's we're they're she's
I'd you'll we'll wouldn't couldn't you've aren't we've haven't here's shouldn't who's where's how's hasn't weren't hadn't they've
they'll he'll she'll you'd he'd she'd we'd they'd it'll""".split()
# Words that are rare in books and common in messages.
NEW = """okay hello hi thanks app apps email online website WhatsApp Facebook YouTube Google GitHub Instagram Messenger Android Bangla
Bengali Dhaka selfie password update download upload laptop login wifi Bluetooth screenshot emoji lol congrats bro sis""".split()
FOLLOWERS = 5


def rows(path):
    with open(path, encoding="utf-8", newline="") as file:
        return [row[0] for row in csv.reader(file)][1:]


def main(words, pairs):
    words = [w for w in rows(words) if w not in NOT]
    words = words[:150] + SHORT + words[150:1000] + NEW + words[1000:]
    words = list(dict.fromkeys(words))
    next_ = {}
    for first, second in (pair.split() for pair in rows(pairs)):
        if "'" not in first + second and not {first, second} & NOT and words.count(second):
            after = next_.setdefault(first.lower(), [])
            if second not in after and len(after) < FOLLOWERS:
                after.append(second)
    (OUT / "english.txt").write_text("\n".join(words) + "\n", "utf-8", newline="\n")
    (OUT / "pairs.txt").write_text("".join(f"{a} {' '.join(b)}\n" for a, b in next_.items()), "utf-8", newline="\n")
    print(len(words), "words,", len(next_), "words with a next one")


main(*sys.argv[1:])
