package avrojoy.check;

import android.accessibilityservice.AccessibilityService;
import android.accessibilityservice.AccessibilityServiceInfo;
import android.app.Instrumentation;
import android.app.UiAutomation;
import android.content.Intent;
import android.graphics.Rect;
import android.os.Bundle;
import android.os.ParcelFileDescriptor;
import android.os.SystemClock;
import android.text.InputType;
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
import java.util.List;
import java.util.Objects;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.function.Supplier;
import java.util.stream.Collectors;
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
            type("la");
            expect("বাংলা");
        } finally {
            ui.setRotation(UiAutomation.ROTATION_FREEZE_0);
        }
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

    private void box(String mode, int type, int options) {
        box(mode, type, options, "");
    }

    /** A new, empty box, and that keyboard. Mode null: whatever the keyboard makes of the box. */
    private void box(String mode, int type, int options, String kind) {
        Intent intent = new Intent(getTargetContext(), Box.class).putExtra("type", type).putExtra("options", options).putExtra("kind", kind);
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
        until("the keyboard shows", () -> Box.now != null && Box.now.typing() && keyboard() != null);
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
        for (int i = 0; i < node.getChildCount(); i++) {
            AccessibilityNodeInfo found = find(node.getChild(i), name);
            if (found != null) return found;
        }
        return null;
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
        for (int i = 0; i < node.getChildCount(); i++) if (node.getChild(i) != null) all.addAll(all(node.getChild(i)));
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
