package avrojoy.check;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.AccessibilityServiceInfo;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Rect;
import android.os.Build;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.os.SystemClock;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.function.Supplier;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import org.json.JSONTokener;

/** Taps the real keys, found by the name that a screen reader says, and compares what arrives in the box. */
public final class Check extends Instrumentation {
    private static final String APP = "io.github.erpflow_dev.avrojoy";
    private static final String ENGLISH = "English", AVRO = "Avro Phonetic", BIJOY = "Bijoy Unicode";
    private static final int TEXT = InputType.TYPE_CLASS_TEXT;
    private String only;
    private UiAutomation ui;
    /** The name of the space key: it also tells the keyboard. */
    private String mode;
    /** The number of the finger that came down last. */
    private int last;

    // ---- the checks: every public method without parameters

    public void types_english() {
        box(ENGLISH, TEXT, 0);
        type("hello");
        expect("hello");
    }

    public void shift_once() {
        box(ENGLISH, TEXT, 0);
        tap("Shift", "A", "b");
        expect("Ab");
    }

    public void shift_stays() {
        box(ENGLISH, TEXT, 0);
        tap("Shift", "Shift", "A", "B", "Shift", "c");
        expect("ABc");
    }

    public void capital_at_the_start() {
        box(ENGLISH, TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES, 0);
        tap("H", "i", ".", "Space", "O");
        expect("Hi. O");
        box(AVRO, TEXT | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES, 0);
        tap("h");
        expect("হ");
    }

    public void hold_gives_the_small_letter() {
        box(ENGLISH, TEXT, 0);
        hold("a", 700);
        tap("b");
        expect("Ab");
    }

    public void two_thumbs() {
        box(ENGLISH, TEXT, 0);
        Rect a = key("a"), b = key("b");
        long start = SystemClock.uptimeMillis();
        touch(start, MotionEvent.ACTION_DOWN, a);
        touch(start, MotionEvent.ACTION_POINTER_DOWN | 1 << MotionEvent.ACTION_POINTER_INDEX_SHIFT, a, b);
        touch(start, MotionEvent.ACTION_POINTER_UP, a, b);
        touch(start, MotionEvent.ACTION_UP, b);
        expect("ab");
    }

    public void backspace_repeats() {
        box(ENGLISH, TEXT, 0);
        write("hello", 5, 5);
        hold("Backspace", 1500);
        expect("");
    }

    public void backspace_takes_a_whole_sign() {
        for (String mode : modes()) {
            box(mode, TEXT, 0);
            write("a😀", 3, 3);
            tap("Backspace");
            expect("a");
        }
    }

    public void backspace_takes_the_selection() {
        for (String mode : modes()) {
            box(mode, TEXT, 0);
            write("my hello", 3, 8);
            tap("Backspace");
            expect("my ");
        }
    }

    public void enter_does_what_the_box_wants() {
        box(ENGLISH, TEXT, EditorInfo.IME_ACTION_SEARCH);
        tap("Search");
        until("the box gets the action", () -> Box.action == EditorInfo.IME_ACTION_SEARCH);
        expect("");
        box(AVRO, TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE, 0);
        tap("a", "Enter", "a");
        expect("আ\nআ");
    }

    public void number_box() {
        for (int type : new int[] {InputType.TYPE_CLASS_NUMBER, InputType.TYPE_CLASS_PHONE}) {
            box(AVRO, TEXT, 0);
            box(null, type, 0);
            tap("1", "2");
            expect("12");
        }
    }

    public void password_box() {
        int number = InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD;
        for (int type : new int[] {TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD, TEXT | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
                TEXT | InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD, number}) {
            box(AVRO, TEXT, 0);
            box(null, type, 0);
            String text = type == number ? "12" : "ami";
            type(text);
            expect(text);
            if (find(keyboard(), "Words").getChildCount() > 0) throw new AssertionError("words for a password");
        }
        box(null, TEXT, 0);
        type("ami");
        expect("আমি"); // the keyboard from before is back
    }

    /** Android puts buttons of its own below the keys. */
    public void keys_do_not_overlap() {
        box(ENGLISH, TEXT, 0);
        List<AccessibilityNodeInfo> keys = all(keyboard()).stream().filter(AccessibilityNodeInfo::isClickable).collect(Collectors.toList());
        for (AccessibilityNodeInfo one : keys) {
            for (AccessibilityNodeInfo other : keys) {
                Rect a = new Rect(), b = new Rect();
                one.getBoundsInScreen(a);
                other.getBoundsInScreen(b);
                if (!one.equals(other) && Rect.intersects(a, b))
                    throw new AssertionError(one.getContentDescription() + " " + a + " and " + other.getContentDescription() + " " + b);
            }
        }
        if (keys.size() < 30) throw new AssertionError("only " + keys.size() + " keys");
    }

    public void globe_key() {
        box(ENGLISH, TEXT, 0);
        tap("Next keyboard");
        key("Space, " + AVRO);
        hold("Next keyboard", 700);
        try {
            until("Android's list of keyboards", () -> {
                for (AccessibilityWindowInfo window : ui.getWindows()) {
                    if (window.getRoot() == null || APP.contentEquals(window.getRoot().getPackageName())) continue;
                    if (all(window.getRoot()).stream().anyMatch(n -> n.getText() != null && "Avrojoy".contentEquals(n.getText())))
                        return true;
                }
                return false;
            });
        } finally {
            ui.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK);
        }
    }

    public void numbers_and_signs() {
        box(AVRO, TEXT, 0);
        tap("a", "Numbers", "১", "২", "৳", "Signs", "€", "Numbers", "Letters", "a", "।");
        hold("।", 700);
        hold(",", 700);
        expect("আ১২৳€আ।.?");
        box(ENGLISH, TEXT, 0);
        tap("Numbers", "1");
        hold("2", 700);
        tap("$", "_", "Letters", ".");
        expect("1২$_.");
    }

    public void avro_sentence() {
        box(AVRO, TEXT, 0);
        type("ami");
        tap("Space");
        type("banglay");
        tap("Space");
        expect("আমি বাংলা\u09DF ");
    }

    public void tap_a_word() {
        forget();
        box(AVRO, TEXT, 0);
        type("bangla");
        tap("বাঙলা");
        type("bangla");
        tap("Space");
        expect("বাঙলা বাঙলা ");
        // The space that comes with a tapped word gives way to the end of the sentence.
        type("bangla");
        tap("বাংলা", "।");
        expect("বাঙলা বাঙলা বাংলা।");
        // Not a space of the person's own, somewhere else.
        write("আমি ভাত", 7, 7);
        tap("Space");
        type("bangla");
        tap("বাংলা");
        expect("আমি ভাত বাংলা ");
        write("আমি ভাত বাংলা ", 4, 4);
        SystemClock.sleep(300);
        tap(",");
        expect("আমি ,ভাত বাংলা ");
    }

    public void english_words_above_the_keys() {
        forget();
        box(ENGLISH, TEXT, 0);
        type("sug");
        tap("suggest");
        expect("suggest ");
        tap(".");
        expect("suggest.");
        tap("Space");
        type("thank");
        tap("Space", "you");
        expect("suggest. thank you ");
        type("teh");
        tap("the");
        expect("suggest. thank you the ");
        // At the end of an older word, and in a web page.
        write("I sugg", 6, 6);
        tap("suggest");
        expect("I suggest ");
        // In the middle of a text the space or the sign is there already.
        write("I recieve it", 9, 9);
        tap("receive");
        expect("I receive it");
        write("I recieve. It", 9, 9);
        tap("receive");
        expect("I receive. It");
        box(ENGLISH, TEXT, 0, "web");
        tap("S", "u", "g", "Suggest"); // a web page asks for a capital at the start
        expect("Suggest ");
    }

    public void bangla_words_above_the_keys() {
        forget();
        box(AVRO, TEXT, 0);
        type("bangla");
        tap("বাংলাদেশ");
        expect("বাংলাদেশ ");
        type("dhonyo");
        tap("ধন্যবাদ", "।");
        expect("বাংলাদেশ ধন্যবাদ।");
        if (!modes().contains(BIJOY)) return;
        box(BIJOY, TEXT, 0);
        tap("্", "া", "ম", "আমার");
        expect("আমার ");
        tap("ে");
        row("ে");
        tap("স");
        expect("আমার সে");
    }

    /** The first letters are no longer underlined, the last one is. The word takes the place of both. */
    public void word_over_older_letters() {
        for (String kind : List.of("", "web")) {
            box(AVRO, TEXT, 0, kind);
            type("ama");
            tap("Space", "Backspace", "r", "আমারও");
            expect("আমারও ");
            if (!modes().contains(BIJOY)) continue;
            box(BIJOY, TEXT, 0, kind);
            tap("ক", "Space", "Backspace", "া", "Shift", "র্"); // this sign goes in front of the older letter
            expect("র্কা");
        }
    }

    public void no_words_where_nobody_wants_them() {
        for (int type : new int[] {TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS, TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
                TEXT | InputType.TYPE_TEXT_VARIATION_URI, TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD,
                TEXT | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD}) {
            box(null, type, 0);
            if (find(keyboard(), "Space, " + ENGLISH) == null) box(ENGLISH, type, 0);
            type("sug");
            expect("sug");
            row();
        }
        // A password box right after a box with words.
        box(ENGLISH, TEXT, 0);
        type("sug");
        until("words", () -> !words().isEmpty());
        box(null, TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD, 0);
        row();
        // Inside a word, and while a part is selected.
        box(ENGLISH, TEXT, 0);
        write("suggest", 3, 3);
        row();
        write("suggest", 4, 7);
        row();
        write("don't", 3, 3);
        row();
        // Typed over a selection: there are words again.
        box(AVRO, TEXT, 0);
        write("ab", 0, 2);
        type("bang");
        until("words", () -> words().contains("বাংলা"));
        if (modes().contains(BIJOY)) {
            box(BIJOY, TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS, 0);
            tap("্", "া", "ম");
            expect("আম");
            row();
        }
        box(ENGLISH, TEXT, 0);
        write("suggest it", 3, 3);
        type("x");
        expect("sugxgest it");
        row();
    }

    public void tapped_words_come_first() {
        forget();
        box(ENGLISH, TEXT, 0);
        type("thoug");
        tap("though", "Space");
        stop();
        box(ENGLISH, TEXT, 0);
        type("th");
        until("the tapped word is the first", () -> words().indexOf("though") == 0);
        // An app that wants nothing to be remembered.
        box(ENGLISH, TEXT, EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        type("sug");
        tap("suggest");
        expect("suggest ");
        box(ENGLISH, TEXT, 0);
        type("sug");
        until("the usual words", () -> words().size() > 1 && !words().get(0).equals("suggest"));
    }

    public void bijoy_sentence() {
        if (!modes().contains(BIJOY)) return;
        box(BIJOY, TEXT, 0);
        tap("্", "া", "ম", "া", "র", "Space", "ে", "স", "া", "ন", "া", "র", "Space", "ব", "া", "Shift", "ং", "Shift", "ল", "া");
        expect("আমার সোনার বাংলা");
    }

    public void cursor_moved() {
        box(AVRO, TEXT, 0);
        type("bang");
        expect("বাং");
        write("বাং", 0, 0);
        SystemClock.sleep(300);
        type("a");
        expect("আবাং");
    }

    /** Where the same word already stands: only the place where the cursor is now may change. */
    public void cursor_moved_behind_the_same_word() {
        box(AVRO, TEXT, 0);
        type("ami");
        tap("Space");
        type("ami");
        expect("আমি আমি");
        runOnMainSync(() -> Box.now.text.setSelection(3));
        SystemClock.sleep(300);
        type("r");
        expect("আমির আমি");
    }

    public void types_over_a_selection() {
        box(AVRO, TEXT, 0);
        write("hello", 0, 5);
        type("ami");
        expect("আমি");
    }

    public void box_with_capitals() {
        box(ENGLISH, TEXT, 0, "capitals");
        type("ab");
        expect("AB");
        box(AVRO, TEXT, 0, "capitals");
        type("ami");
        expect("আমি");
    }

    public void box_with_room_for_three() {
        box(AVRO, TEXT, 0, "three");
        type("amira");
        expect("আমি");
        tap("Backspace");
        expect("আম");
    }

    public void box_in_a_web_page() {
        box(AVRO, TEXT, 0, "web");
        type("ami");
        tap("Space");
        type("bangla");
        tap("Backspace", "Space");
        expect("আমি বাংল ");
    }

    /** The page may end a word early. But no letter comes twice, and nothing older goes. */
    public void box_that_a_script_writes_again() {
        box(AVRO, TEXT, 0, "web again");
        type("kom");
        tap("Space");
        type("kom");
        expect("কম কম");
    }

    public void turned_in_the_middle() {
        box(AVRO, TEXT, 0);
        type("bang");
        expect("বাং");
        Box before = Box.now;
        ui.setRotation(UiAutomation.ROTATION_FREEZE_90);
        try {
            until("the screen turns", () -> Box.now != before && keyboard() != null);
            SystemClock.sleep(1000);
            // A busy Android 9 sometimes starts the window again without a cursor in the box. A person would tap it.
            runOnMainSync(() -> Box.now.text.requestFocus());
            until("the keyboard writes in the box again", () -> Box.now.typing());
            type("la");
            expect("বাংলা");
        } finally {
            ui.setRotation(UiAutomation.ROTATION_FREEZE_0);
        }
    }

    /** The app keeps its page, so Android makes only the keyboard new. */
    public void turned_by_the_app_itself() {
        box(AVRO, TEXT, 0, "turns");
        type("bang");
        expect("বাং");
        ui.setRotation(UiAutomation.ROTATION_FREEZE_90);
        try {
            until("the screen turns", () -> Box.now.getResources().getConfiguration().orientation == Configuration.ORIENTATION_LANDSCAPE);
            SystemClock.sleep(1000);
            type("la");
            expect("বাংলা");
        } finally {
            ui.setRotation(UiAutomation.ROTATION_FREEZE_0);
        }
    }

    /** As after "Send" in a chat, with the last word not finished. */
    public void app_empties_the_box() {
        box(AVRO, TEXT, 0);
        type("bangla");
        key("বাঙলা");
        runOnMainSync(() -> Box.now.text.setText(""));
        until("the suggestions go", () -> find(keyboard(), "বাঙলা") == null);
        type("ami");
        expect("আমি");
    }

    public void switch_in_the_middle() {
        box(AVRO, TEXT, 0);
        type("bang");
        tap("Next keyboard");
        expect("বাং");
        until("the line under the word goes", () -> BaseInputConnection.getComposingSpanStart(Box.now.text.getText()) < 0);
    }

    public void choice_is_remembered() {
        forget();
        box(AVRO, TEXT, 0);
        type("bangla");
        tap("বাঙলা");
        stop();
        box(AVRO, TEXT, 0);
        type("bangla");
        expect("বাঙলা");
    }

    public void not_remembered() {
        forget();
        box(AVRO, TEXT, 0);
        box(null, TEXT, EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
        type("bangla");
        tap("বাঙলা");
        expect("বাঙলা ");
        box(AVRO, TEXT, 0);
        type("bangla");
        expect("বাংলা");
        stop();
        box(AVRO, TEXT, 0);
        type("bangla");
        expect("বাংলা");
    }

    public void signs_inside_a_word() {
        box(AVRO, TEXT, 0);
        tap("c", "a", "Numbers", "ঁ", "d", "Space", "k", "Numbers", "্", "l");
        expect("চাঁদ ক্\u200cল");
    }

    // ---- what they are made of

    /** From the finger leaving the key to the letter in the box. The goal is 30 ms on a real phone; here is a slow simulated one. */
    public void typing_is_fast() {
        // Each of these keys changes the text. Many words begin with প্র, স্ and ক্.
        fast(AVRO, "amar bangla likhi ekhane prita stri krira ");
        fast(ENGLISH, "suggest the next words please ");
    }

    private void fast(String mode, String text) {
        box(mode, TEXT, 0);
        long[] changed = {0};
        runOnMainSync(() -> Box.now.text.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence text, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence text, int start, int before, int count) {
                changed[0] = SystemClock.uptimeMillis();
            }

            @Override
            public void afterTextChanged(Editable text) {}
        }));
        List<Long> times = new ArrayList<>();
        Map<String, Rect> keys = new HashMap<>();
        for (int i = 0; i < 200; i++) {
            char c = text.charAt(i % text.length());
            Rect key = keys.computeIfAbsent(c == ' ' ? this.mode : "" + c, this::key);
            long start = SystemClock.uptimeMillis();
            touch(start, MotionEvent.ACTION_DOWN, key);
            long up = SystemClock.uptimeMillis();
            touch(start, MotionEvent.ACTION_UP, key);
            until("a letter", () -> changed[0] >= up);
            times.add(changed[0] - up);
        }
        times.sort(null);
        say("       200 keys, " + mode + ": half within " + times.get(100) + " ms, nine of ten within " + times.get(180) + " ms");
        if (times.get(100) > 100) throw new AssertionError("too slow");
    }

    // ---- the app's own screen

    public void first_steps_show_what_is_missing() {
        try {
            shell("ime reset");
            settings();
            written("1. Turn on Avrojoy");
            written("2. Choose Avrojoy");
            shell("ime enable " + APP + "/avrojoy.phone.Keyboard");
            settings();
            written("1. Avrojoy is on ✓");
            written("2. Choose Avrojoy");
        } finally {
            use();
        }
        settings();
        written("1. Avrojoy is on ✓");
        written("2. Avrojoy is chosen ✓");
    }

    public void height_changes_the_keys() {
        forget();
        for (int height : new int[] {48, 64}) {
            settings();
            Bundle to = new Bundle();
            to.putFloat(AccessibilityNodeInfo.ACTION_ARGUMENT_PROGRESS_VALUE, height);
            written("Key height").performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SET_PROGRESS.getId(), to);
            box(ENGLISH, TEXT, 0);
            float want = height * dp(), is = key("a").height();
            if (Math.abs(is - want) > 1) throw new AssertionError("wanted " + want + ", got " + is);
        }
        forget();
    }

    public void one_keyboard_stays_on() {
        if (!modes().contains(BIJOY)) return;
        for (String off : new String[] {"Bijoy", "Avro"}) {
            forget();
            settings();
            press(off);
            press(off.equals("Avro") ? "Bijoy" : "Avro"); // the last one stays on
            box(ENGLISH, TEXT, 0);
            tap("Next keyboard");
            key("Space, " + (off.equals("Avro") ? BIJOY : AVRO));
            tap("Next keyboard");
            key("Space, " + ENGLISH);
        }
        forget();
    }

    public void forget_words() {
        forget();
        box(AVRO, TEXT, 0);
        type("bangla");
        tap("বাঙলা");
        settings();
        press("Forget my chosen words");
        press("Forget");
        SystemClock.sleep(300);
        box(AVRO, TEXT, 0);
        type("bangla");
        expect("বাংলা");
    }

    /** The keyboard is open on the page of the settings itself, with a word that is not finished. */
    public void forget_words_in_the_middle_of_a_word() {
        forget();
        box(AVRO, TEXT, 0);
        type("bangla");
        tap("বাঙলা");
        settings();
        press("Try it here");
        until("the keyboard shows", () -> keyboard() != null);
        SystemClock.sleep(500);
        type("ta");
        key("তা");
        press("Forget my chosen words");
        press("Forget");
        SystemClock.sleep(500);
        tap("Space");
        type("ta");
        tap("তা"); // this saves the remembered words again
        box(AVRO, TEXT, 0);
        type("bangla");
        expect("বাংলা");
        forget();
    }

    public void light_and_dark() {
        forget();
        for (String look : new String[] {"Dark", "Light"}) {
            settings();
            press(look);
            box(ENGLISH, TEXT, 0);
            Rect a = key("a");
            int back = picture().getPixel(a.left + 1, a.top + 1);
            if (Color.luminance(back) < 0.5 != look.equals("Dark")) throw new AssertionError(look + ": " + Integer.toHexString(back));
        }
        forget();
    }

    public void licences_are_there() {
        settings();
        press("Licences");
        until("the text of the licences", () -> windows().anyMatch(n -> String.valueOf(n.getText()).contains("jni")));
    }

    public void screen_reader_types() {
        box(ENGLISH, TEXT, 0);
        find(keyboard(), "a").performAction(AccessibilityNodeInfo.ACTION_CLICK);
        find(keyboard(), "b").performAction(AccessibilityNodeInfo.ACTION_LONG_CLICK);
        expect("aB");
    }

    public void every_key_has_a_name() {
        everywhere(() -> {
            for (AccessibilityNodeInfo node : all(keyboard()))
                if (node.isClickable() && String.valueOf(node.getContentDescription()).matches("null|\\s*")) throw new AssertionError("" + node);
        });
    }

    /** With this mark a screen reader types when the finger leaves the key, as on every other keyboard. */
    public void screen_reader_types_when_lifting() {
        if (Build.VERSION.SDK_INT < 29) return;
        box(ENGLISH, TEXT, 0);
        if (!find(keyboard(), "a").isTextEntryKey()) throw new AssertionError("a is no key");
    }

    public void every_letter_fits() {
        everywhere(this::letters);
    }

    public void every_letter_fits_on_a_narrow_phone() {
        small(() -> everywhere(this::letters));
    }

    public void every_letter_fits_sideways() {
        small(() -> {
            ui.setRotation(UiAutomation.ROTATION_FREEZE_90);
            SystemClock.sleep(1000);
            everywhere(this::letters);
        });
    }

    public void sideways_leaves_room() {
        ui.setRotation(UiAutomation.ROTATION_FREEZE_90);
        try {
            SystemClock.sleep(1000);
            box(ENGLISH, TEXT, 0);
            Rect words = key("Words"), last = key("Next keyboard");
            int screen = picture().getHeight();
            if (last.bottom - words.top > screen / 2) throw new AssertionError(words + " " + last + " of " + screen);
        } finally {
            ui.setRotation(UiAutomation.ROTATION_FREEZE_0);
            SystemClock.sleep(1000);
        }
    }

    /** 320 dp wide, and Android's largest text. */
    private void small(Runnable work) {
        shell("settings put system font_scale 2.0");
        shell("wm density 360");
        try {
            SystemClock.sleep(1500);
            work.run();
        } finally {
            ui.setRotation(UiAutomation.ROTATION_FREEZE_0);
            shell("wm density reset");
            shell("settings put system font_scale 1.0");
            SystemClock.sleep(1500);
        }
    }

    /** On every page of every keyboard. */
    private void everywhere(Runnable work) {
        for (String mode : modes()) {
            box(mode, TEXT, 0);
            work.run();
            for (String page : new String[] {"Shift", "Numbers", "Signs"}) {
                tap(page);
                SystemClock.sleep(400);
                work.run();
            }
        }
    }

    /** Looks at the picture: round every key is a strip of plain background, and on it is more than its own colour. */
    private void letters() {
        Bitmap picture = picture();
        int strip = (int) (2 * dp());
        for (AccessibilityNodeInfo node : all(keyboard())) {
            Rect key = new Rect();
            node.getBoundsInScreen(key);
            // Android's own buttons are below the last row.
            if (!node.isClickable() || key.top > key("Next keyboard").top) continue;
            int[] all = new int[key.width() * key.height()];
            picture.getPixels(all, 0, key.width(), key.left, key.top, key.width(), key.height());
            Set<Integer> inside = new HashSet<>();
            for (int i = 0; i < all.length; i++) {
                int x = i % key.width(), y = i / key.width();
                boolean edge = x < strip || y < strip || x >= key.width() - strip || y >= key.height() - strip;
                if (edge && all[i] != all[0]) throw new AssertionError(node.getContentDescription() + " leaves its key, at " + x + ", " + y + " of " + key);
                if (!edge) inside.add(all[i]);
            }
            if (inside.size() < 3) throw new AssertionError("nothing on the key " + node.getContentDescription());
        }
    }

    private Bitmap picture() {
        SystemClock.sleep(200); // until it is drawn
        return ui.takeScreenshot().copy(Bitmap.Config.ARGB_8888, false);
    }

    private float dp() {
        return Box.now.getResources().getDisplayMetrics().density;
    }

    private void settings() {
        shell("am start -W --activity-clear-task -n " + APP + "/avrojoy.phone.Settings");
        written("Key height");
    }

    /** Everything on the screen but the keyboard. */
    private Stream<AccessibilityNodeInfo> windows() {
        return ui.getWindows().stream().filter(w -> w.getType() == AccessibilityWindowInfo.TYPE_APPLICATION)
                .map(AccessibilityWindowInfo::getRoot).filter(Objects::nonNull).flatMap(root -> all(root).stream());
    }

    private AccessibilityNodeInfo written(String text) {
        AccessibilityNodeInfo[] found = {null};
        until("\"" + text + "\" on the screen", () -> (found[0] = windows()
                .filter(n -> text.equalsIgnoreCase(String.valueOf(n.getText())) || text.contentEquals(String.valueOf(n.getContentDescription())))
                .findFirst().orElse(null)) != null);
        return found[0];
    }

    private void press(String text) {
        written(text).performAction(AccessibilityNodeInfo.ACTION_CLICK);
        SystemClock.sleep(200);
    }

    private void box(String mode, int type, int options) {
        box(mode, type, options, "");
    }

    /** A new, empty box, and that keyboard. Mode null: whatever the keyboard makes of the box. */
    private void box(String mode, int type, int options, String kind) {
        Intent intent = new Intent(getTargetContext(), kind.equals("turns") ? Box.Turns.class : Box.class).putExtra("type", type).putExtra("options", options).putExtra("kind", kind);
        Box.now = null;
        Box.action = -1;
        getTargetContext().startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK));
        if (!kind.isEmpty() && kind.startsWith("web")) {
            until("the web page", () -> Box.now != null && Box.now.loaded);
            SystemClock.sleep(500);
            int[] at = new int[2];
            Box.now.web.getLocationOnScreen(at);
            Rect input = new Rect(at[0], at[1], at[0] + Box.now.web.getWidth(), at[1] + (int) (60 * Box.now.getResources().getDisplayMetrics().density));
            long start = SystemClock.uptimeMillis();
            touch(start, MotionEvent.ACTION_DOWN, input);
            touch(start, MotionEvent.ACTION_UP, input);
        }
        Supplier<Boolean> shows = () -> Box.now != null && Box.now.typing() && keyboard() != null;
        for (int i = 0; i < 50 && !shows.get(); i++) SystemClock.sleep(50);
        if (Box.now == null) {
            // Android 17 now and then takes the order to open this window and does not follow it. It follows the next one.
            say("       no window came, opened it again");
            getTargetContext().startActivity(intent);
            until("the window", () -> Box.now != null);
            for (int i = 0; i < 50 && !shows.get(); i++) SystemClock.sleep(50);
        }
        if (!shows.get() && Box.now != null && Box.now.web == null) {
            // Android 17 now and then loses its own request for the keyboard after our "ime reset". A person taps the box.
            say("       no keyboard came by itself, tapped the box");
            int[] at = new int[2];
            Box.now.text.getLocationOnScreen(at);
            Rect text = new Rect(at[0], at[1], at[0] + Box.now.text.getWidth(), at[1] + Box.now.text.getHeight());
            long start = SystemClock.uptimeMillis();
            touch(start, MotionEvent.ACTION_DOWN, text);
            touch(start, MotionEvent.ACTION_UP, text);
        }
        until("the keyboard shows", shows);
        SystemClock.sleep(300); // it slides in
        for (int i = 0; mode != null && i < 3 && find(keyboard(), "Space, " + mode) == null; i++) {
            tap("Next keyboard");
            SystemClock.sleep(400); // Android tells about new keys only now and then
        }
        if (mode != null) key(this.mode = "Space, " + mode);
    }

    /** The keyboards of this app: the public copy has no Bijoy. */
    private List<String> modes() {
        box(ENGLISH, TEXT, 0);
        tap("Next keyboard", "Next keyboard");
        SystemClock.sleep(400);
        return find(keyboard(), "Space, " + BIJOY) == null ? List.of(ENGLISH, AVRO) : List.of(ENGLISH, AVRO, BIJOY);
    }

    private void write(String text, int from, int to) {
        runOnMainSync(() -> {
            if (!text.contentEquals(Box.now.text.getText())) Box.now.text.setText(text);
            Box.now.text.setSelection(from, to);
        });
        SystemClock.sleep(100);
    }

    private void shell(String line) {
        try (InputStream out = new ParcelFileDescriptor.AutoCloseInputStream(ui.executeShellCommand(line))) {
            while (out.read() >= 0) {} // until it is done
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /** Ends the keyboard's process, as Android does when it needs memory. */
    private void stop() {
        SystemClock.sleep(300);
        shell("am force-stop " + APP);
        use();
    }

    /** The keyboard as it is right after the installation. */
    private void forget() {
        shell("pm clear " + APP);
        SystemClock.sleep(1500); // Android goes back to its own keyboard, on a busy phone a second later
        use();
    }

    private void use() {
        shell("ime reset"); // else Android waits before it starts a stopped keyboard again
        shell("ime enable " + APP + "/avrojoy.phone.Keyboard");
        shell("ime set " + APP + "/avrojoy.phone.Keyboard");
    }

    private AccessibilityNodeInfo keyboard() {
        for (AccessibilityWindowInfo window : ui.getWindows()) {
            AccessibilityNodeInfo root = window.getType() == AccessibilityWindowInfo.TYPE_INPUT_METHOD ? window.getRoot() : null;
            if (root != null && APP.contentEquals(root.getPackageName())) return root;
        }
        return null;
    }

    private static AccessibilityNodeInfo find(AccessibilityNodeInfo node, String name) {
        if (node == null || name.contentEquals(Objects.requireNonNullElse(node.getContentDescription(), ""))) return node;
        for (int i = node.getChildCount() - 1; i >= 0; i--) { // backwards: the key "a" before the word "a" above the keys
            AccessibilityNodeInfo found = find(node.getChild(i), name);
            if (found != null) return found;
        }
        return null;
    }

    /** What stands above the keys. */
    private List<String> words() {
        AccessibilityNodeInfo row = find(keyboard(), "Words");
        return row == null ? List.of() : all(row).stream().skip(1).map(n -> String.valueOf(n.getContentDescription())).collect(Collectors.toList());
    }

    /** Only these words stand above the keys, and stay there. */
    private void row(String... want) {
        SystemClock.sleep(300);
        until("above the keys only " + Arrays.toString(want) + ", there is " + words(), () -> words().equals(List.of(want)));
    }

    private Rect key(String name) {
        Rect at = new Rect();
        until("a key named " + name, () -> {
            AccessibilityNodeInfo node = find(keyboard(), name.equals("Space") ? mode : name);
            if (node != null) node.getBoundsInScreen(at);
            return !at.isEmpty();
        });
        return at;
    }

    private void tap(String... names) {
        for (String name : names) hold(name, 30);
    }

    private static List<AccessibilityNodeInfo> all(AccessibilityNodeInfo node) {
        List<AccessibilityNodeInfo> all = new ArrayList<>(List.of(node));
        for (int i = 0; i < node.getChildCount(); i++) {
            AccessibilityNodeInfo child = node.getChild(i); // asked once: a window that opens still changes
            if (child != null) all.addAll(all(child));
        }
        return all;
    }

    /** Letters that are on the keys as they are. */
    private void type(String letters) {
        for (char letter : letters.toCharArray()) tap(String.valueOf(letter));
    }

    private void hold(String name, long ms) {
        Rect at = key(name);
        long start = SystemClock.uptimeMillis();
        touch(start, MotionEvent.ACTION_DOWN, at);
        SystemClock.sleep(ms);
        touch(start, MotionEvent.ACTION_UP, at);
    }

    private void touch(long start, int action, Rect... at) {
        MotionEvent.PointerProperties[] fingers = new MotionEvent.PointerProperties[at.length];
        MotionEvent.PointerCoords[] places = new MotionEvent.PointerCoords[at.length];
        for (int i = 0; i < at.length; i++) {
            fingers[i] = new MotionEvent.PointerProperties();
            fingers[i].id = at.length == 1 && action == MotionEvent.ACTION_UP ? last : i;
            fingers[i].toolType = MotionEvent.TOOL_TYPE_FINGER;
            places[i] = new MotionEvent.PointerCoords();
            places[i].x = at[i].exactCenterX();
            places[i].y = at[i].exactCenterY();
            places[i].pressure = places[i].size = 1;
        }
        last = at.length - 1;
        MotionEvent e = MotionEvent.obtain(start, SystemClock.uptimeMillis(), action, at.length, fingers, places, 0, 0, 1, 1, 0, 0,
                InputDevice.SOURCE_TOUCHSCREEN, 0);
        ui.injectInputEvent(e, true);
    }

    private String text() {
        if (Box.now.web == null) {
            String[] text = {null};
            runOnMainSync(() -> text[0] = Box.now.text.getText().toString());
            return text[0];
        }
        CompletableFuture<String> value = new CompletableFuture<>();
        runOnMainSync(() -> Box.now.web.evaluateJavascript("document.getElementById('i').value", value::complete));
        try {
            return (String) new JSONTokener(value.get(5, TimeUnit.SECONDS)).nextValue();
        } catch (Exception e) {
            throw new AssertionError(e);
        }
    }

    private void expect(String want) {
        try {
            until("", () -> want.equals(text()));
        } catch (AssertionError e) {
            throw new AssertionError("wanted \"" + want + "\", got \"" + text() + "\"");
        }
        SystemClock.sleep(80); // nothing more may come
        if (!want.equals(text())) throw new AssertionError("wanted \"" + want + "\", then came \"" + text() + "\"");
    }

    private void until(String what, Supplier<Boolean> done) {
        long end = SystemClock.uptimeMillis() + 5000;
        while (!done.get()) {
            if (SystemClock.uptimeMillis() > end) throw new AssertionError("waited in vain: " + what);
            SystemClock.sleep(20);
        }
    }

    // ---- runs them

    @Override
    public void onCreate(Bundle arguments) {
        super.onCreate(arguments);
        only = arguments.getString("only");
        start();
    }

    @Override
    public void onStart() {
        super.onStart();
        ui = getUiAutomation();
        AccessibilityServiceInfo info = ui.getServiceInfo();
        info.flags |= AccessibilityServiceInfo.FLAG_RETRIEVE_INTERACTIVE_WINDOWS;
        ui.setServiceInfo(info);
        ui.setRotation(UiAutomation.ROTATION_FREEZE_0);
        int failed = 0, all = 0;
        Method[] checks = Check.class.getDeclaredMethods();
        Arrays.sort(checks, Comparator.comparing(Method::getName));
        for (Method check : checks) {
            boolean one = check.getParameterCount() == 0 && check.getReturnType() == void.class && check.getName().matches("[a-z_]+_[a-z_]+");
            if (!one || (only != null && !Arrays.asList(only.split(",")).contains(check.getName()))) continue;
            all++;
            String result = "ok     ";
            try {
                check.invoke(this);
            } catch (InvocationTargetException e) {
                failed++;
                result = "FAILED ";
                say("       " + e.getCause());
            } catch (IllegalAccessException e) {
                throw new AssertionError(e);
            }
            say(result + check.getName());
        }
        Bundle end = new Bundle();
        end.putString(REPORT_KEY_STREAMRESULT, all + " checks, " + failed + " failed\n");
        finish(failed == 0 && all > 0 ? 0 : 1, end);
    }

    private void say(String line) {
        Bundle b = new Bundle();
        b.putString(REPORT_KEY_STREAMRESULT, line + "\n");
        sendStatus(0, b);
    }
}
