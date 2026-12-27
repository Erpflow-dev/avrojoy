package avrojoy.phone;

import android.content.SharedPreferences;
import android.content.res.Configuration;
import android.inputmethodservice.InputMethodService;
import android.os.Build;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.Window;
import android.view.WindowInsetsController;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import java.util.Arrays;
import java.util.List;
import java.util.function.UnaryOperator;

/**
 * The keyboard as Android sees it: passes keys to the typing rules, and their answers to the app the person types in.
 * What is typed goes nowhere else, and into no log.
 */
public final class Keyboard extends InputMethodService implements Keys.Listener {
    /** Of a key, in dp, until the person changes it. */
    static final int HEIGHT = 52;
    private static final int BACKSPACE = 0x08;

    private SharedPreferences saved;
    private Keys keys;
    private Keys.Look look;
    /** What the typing rules were started with. */
    private String started;
    private String[] modes;
    /** The keyboard in use, and the one whose letters the rules have ready. */
    private int mode, ready = -1;
    private String letters;
    /** The underlined word as the box has it, or "". */
    private String word = "";
    /** The kind of the box, and whether it is still the one with our word in it. */
    private int type, options;
    private boolean same;
    /** The app may have taken the line under our word away. */
    private boolean dropped;
    /** A password or a number: every key types what is on it, and the typing rules never see it. */
    private boolean plain;
    /** The app asks to remember nothing that is typed here. */
    private boolean secret;
    /** The box wants no words: it is for an address, or the app says so. */
    private boolean quiet;
    /** A part of the text is selected. */
    private boolean selected;
    /** The word that was just tapped. A space came with it. Null: something else was typed since. */
    private String tapped;

    @Override
    public void onCreate() {
        super.onCreate();
        saved = getSharedPreferences("settings", MODE_PRIVATE);
        load();
    }

    /** Starts the typing rules, again after a change in the settings. */
    private void load() {
        if (settings().equals(started)) return;
        started = settings();
        modes = Core.start(saved.getBoolean("avro", true), saved.getBoolean("bijoy", true), saved.getString("choices", "")).split("\n");
        int last = Arrays.asList(modes).indexOf(saved.getString("mode", ""));
        mode = last < 0 ? 1 : last;
        ready = -1;
    }

    /** What the typing rules are started with. */
    private String settings() {
        return saved.getBoolean("avro", true) + " " + saved.getBoolean("bijoy", true) + " " + saved.getString("choices", "");
    }

    private Keys.Look look() {
        Configuration now = getResources().getConfiguration();
        boolean night = (now.uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        String theme = saved.getString("theme", "");
        // On a phone held sideways, half of the screen stays for the text.
        int height = saved.getInt("height", HEIGHT);
        if (now.orientation == Configuration.ORIENTATION_LANDSCAPE) height = Math.min(height, now.screenHeightDp / 10);
        return new Keys.Look(height, theme.equals("dark") || theme.isEmpty() && night, saved.getBoolean("shakes", true));
    }

    @Override
    @SuppressWarnings("deprecation") // Android 15 and later no longer need the colour
    public View onCreateInputView() {
        look = look();
        same = false; // the new keys are still empty
        if (Build.VERSION.SDK_INT >= 30) { // before, Android's own buttons are white on black
            Window window = getWindow().getWindow();
            window.setNavigationBarColor(look.back());
            int light = WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            window.getInsetsController().setSystemBarsAppearance(look.dark() ? 0 : light, light);
        }
        return keys = new Keys(this, this, look);
    }

    @Override
    public boolean onEvaluateFullscreenMode() {
        return false; // the person always sees the app they type in
    }

    @Override
    public void onStartInput(EditorInfo box, boolean again) {
        super.onStartInput(box, again);
        InputConnection now = getCurrentInputConnection();
        CharSequence before = !again || word.isEmpty() || now == null ? null : now.getTextBeforeCursor(word.length(), 0);
        // Web pages whose script writes the text again do this after each letter. The word goes on,
        // but not when the app has emptied the box, or after a change in the settings.
        same = again && !word.isEmpty() && box.inputType == type && box.imeOptions == options && settings().equals(started)
                && (before == null || word.contentEquals(before));
        type = box.inputType;
        options = box.imeOptions;
        selected = box.initialSelStart != box.initialSelEnd;
        int kind = type & InputType.TYPE_MASK_CLASS, variation = type & InputType.TYPE_MASK_VARIATION;
        boolean text = kind == InputType.TYPE_CLASS_TEXT;
        plain = number() || text && (variation == InputType.TYPE_TEXT_VARIATION_PASSWORD
                || variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD || variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD);
        quiet = !text || (type & InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS) != 0 || variation == InputType.TYPE_TEXT_VARIATION_URI
                || variation == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS || variation == InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS;
        secret = (options & EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING) != 0;
        dropped = same;
        if (same) return;
        if (again && now != null) now.finishComposingText();
        Core.end();
        word = "";
        tapped = null;
    }

    @Override
    public void onStartInputView(EditorInfo box, boolean again) {
        super.onStartInputView(box, again);
        if (!look().equals(look)) setInputView(onCreateInputView());
        if (same) return;
        load();
        show(number() ? Pages.NUMBERS : Pages.LETTERS);
    }

    private boolean number() {
        int kind = type & InputType.TYPE_MASK_CLASS;
        return kind == InputType.TYPE_CLASS_NUMBER || kind == InputType.TYPE_CLASS_PHONE || kind == InputType.TYPE_CLASS_DATETIME;
    }

    private void show(int page) {
        int now = plain ? 0 : mode;
        if (ready != now) letters = Core.mode(ready = now);
        keys.show(letters, modes[now], enterName(), page);
        look(getCurrentInputConnection());
    }

    /** What Enter does in this box, in the language of the phone. Null: a new line. */
    private String enterName() {
        EditorInfo box = getCurrentInputEditorInfo();
        if (box.actionLabel != null) return box.actionLabel.toString();
        int action = box.imeOptions & EditorInfo.IME_MASK_ACTION;
        boolean none = action == EditorInfo.IME_ACTION_NONE || action == EditorInfo.IME_ACTION_UNSPECIFIED;
        if (none || (box.imeOptions & EditorInfo.IME_FLAG_NO_ENTER_ACTION) != 0) return null;
        return getTextForImeAction(box.imeOptions).toString();
    }

    /** The text before the cursor is another one now. That decides on a capital and on the words to offer. */
    private void look(InputConnection box) {
        capital(box);
        if (box == null || plain) return;
        CharSequence before = quiet || selected ? null : box.getTextBeforeCursor(40, 0);
        boolean inside = before != null && or(box.getTextAfterCursor(2, 0)).toString().matches("(?s)['’]?[\\p{L}\\p{M}].*");
        try {
            Core.Reply reply = Core.Reply.of(Core.offer(before == null || inside ? null : before.toString()));
            keys.words(reply.list(), reply.chosen());
        } catch (RuntimeException e) {
            keys.words(List.of(), -1); // typing goes on without words
        }
    }

    /** English starts a sentence with a capital where the box asks for it. */
    private void capital(InputConnection box) {
        int type = getCurrentInputEditorInfo().inputType;
        int wanted = type & (InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS | InputType.TYPE_TEXT_FLAG_CAP_WORDS | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES);
        boolean text = (type & InputType.TYPE_MASK_CLASS) == InputType.TYPE_CLASS_TEXT;
        keys.capital(box != null && ready == 0 && !plain && text && wanted != 0 && box.getCursorCapsMode(type) != 0);
    }

    // ---- from the keys

    @Override
    public void key(int[] codes, String label) {
        InputConnection box = getCurrentInputConnection();
        if (box == null) return;
        tapped = null;
        if (ready == 0) {
            box.commitText(label, 1);
            look(box);
            return;
        }
        box.beginBatchEdit();
        for (int code : codes) {
            if (answer(box, before -> Core.key(code, before)) == null) {
                box.commitText(label, 1); // the letter on the key is better than nothing
                break;
            }
        }
        box.endBatchEdit();
    }

    @Override
    public void text(String text) {
        InputConnection box = getCurrentInputConnection();
        if (box == null) return;
        box.beginBatchEdit();
        finish(box);
        // "word ।" after a tapped word: its space was meant for a next word, not for the end of the sentence.
        if (tapped != null && "।.,?!;:".contains(text) && (tapped + " ").contentEquals(or(box.getTextBeforeCursor(tapped.length() + 1, 0))))
            box.deleteSurroundingText(1, 0);
        tapped = null;
        box.commitText(text, 1);
        box.endBatchEdit();
        look(box);
    }

    private static CharSequence or(CharSequence text) {
        return text == null ? "" : text;
    }

    @Override
    public void back() {
        InputConnection box = getCurrentInputConnection();
        if (box == null) return;
        tapped = null;
        Core.Reply reply = ready == 0 ? null : answer(box, before -> Core.key(BACKSPACE, before));
        // The app itself takes away a selection, or a picture sign as a whole.
        if (reply == null || !reply.used()) sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL);
        look(box);
    }

    @Override
    public void enter() {
        InputConnection box = getCurrentInputConnection();
        if (box == null) return;
        finish(box);
        tapped = null;
        EditorInfo info = getCurrentInputEditorInfo();
        if (info.actionLabel != null) box.performEditorAction(info.actionId);
        else if (info.inputType == InputType.TYPE_NULL) sendDownUpKeyEvents(KeyEvent.KEYCODE_ENTER);
        else if (!sendDefaultEditorAction(true)) box.commitText("\n", 1);
        look(box);
    }

    @Override
    public void globe(boolean held) {
        if (held || plain) {
            getSystemService(InputMethodManager.class).showInputMethodPicker();
            return;
        }
        InputConnection box = getCurrentInputConnection();
        if (box != null) finish(box);
        mode = (mode + 1) % modes.length;
        saved.edit().putString("mode", modes[mode]).apply();
        show(Pages.LETTERS);
    }

    @Override
    public void word(int i) {
        InputConnection box = getCurrentInputConnection();
        if (box == null) return;
        box.beginBatchEdit();
        Core.Reply reply = answer(box, before -> Core.pick(i, before));
        CharSequence after = or(box.getTextAfterCursor(1, 0));
        // In the middle of a text the space or the sentence sign is there already.
        if (reply != null && reply.over() && (after.length() == 0 || !" ।.,?!;:)".contains(after))) {
            box.commitText(" ", 1);
            tapped = reply.word();
        }
        box.endBatchEdit();
        look(box);
        String choices = Core.choices();
        if (choices.isEmpty()) return;
        if (secret) {
            started = null; // the next box starts the rules again, without this choice
        } else {
            saved.edit().putString("choices", choices).apply();
            started = settings();
        }
    }

    // ---- to the box

    /** Asks the typing rules and does what they say. Null after a fault in them. */
    private Core.Reply answer(InputConnection box, UnaryOperator<String> rules) {
        CharSequence before = box.getTextBeforeCursor(40, 0);
        if (dropped && before == null) finish(box); // nobody can tell where our word stands
        Core.Reply reply;
        try {
            reply = Core.Reply.of(rules.apply(before == null ? null : before.toString()));
        } catch (RuntimeException e) {
            finish(box);
            return null;
        }
        box.beginBatchEdit();
        if (reply.fresh()) {
            box.finishComposingText();
            word = "";
        }
        int delete = reply.delete();
        boolean changed = !reply.word().equals(word);
        if (!word.isEmpty() && (delete > 0 || changed && dropped)) {
            // The old word goes too, without its line. Else Android would put the new word behind a dropped one, and web
            // pages would count the word among the letters before the cursor, where a text box does not.
            // The rules have just seen that it stands right before the cursor.
            box.finishComposingText();
            delete += word.length();
            changed = true;
        }
        if (delete > 0) box.deleteSurroundingText(delete, 0);
        if (changed) {
            box.setComposingText(reply.word(), 1);
            word = reply.word();
            dropped = false;
        }
        if (reply.over()) {
            box.finishComposingText();
            word = "";
        }
        box.endBatchEdit();
        keys.words(reply.over() ? List.of() : reply.list(), reply.chosen());
        return reply;
    }

    /** The word is over. It stays in the box as it is. */
    private void finish(InputConnection box) {
        if (!word.isEmpty()) box.finishComposingText();
        word = "";
        Core.end();
        keys.words(List.of(), -1);
    }

    /** The app tells where the cursor is, sometimes late. `from` and `to` are the underlined part, or -1. */
    @Override
    public void onUpdateSelection(int oldStart, int oldEnd, int start, int end, int from, int to) {
        super.onUpdateSelection(oldStart, oldEnd, start, end, from, to);
        boolean before = selected;
        selected = start != end;
        if (word.isEmpty()) {
            if (keys != null) look(getCurrentInputConnection());
        } else if (from < 0) {
            dropped = true;
        } else if (start != end || end != to) {
            InputConnection box = getCurrentInputConnection();
            if (box != null) finish(box); // the person tapped somewhere else
        } else {
            dropped = false;
            if (before) look(getCurrentInputConnection()); // typed over a selection
        }
    }
}
