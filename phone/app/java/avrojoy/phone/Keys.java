package avrojoy.phone;

import android.annotation.SuppressLint;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.drawable.Drawable;
import android.os.Build;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.widget.Button;
import android.widget.HorizontalScrollView;
import android.widget.LinearLayout;
import avrojoy.phone.Pages.Key;
import java.util.List;

/** What is on the glass: the row of words and the keys. Every key is a view with a name that a screen reader can say. */
final class Keys extends LinearLayout {
    interface Listener {
        /** A key for the typing rules. `label` is what stands on it. */
        void key(int[] codes, String label);

        /** A key that types what stands on it. */
        void text(String text);

        void back();

        void enter();

        void globe(boolean held);

        void word(int i);
    }

    /** How the keyboard looks. `height` is that of a key, in dp. */
    record Look(int height, boolean dark, boolean shakes) {
        int back() {
            return dark ? 0xFF0F172A : 0xFFE2E8F0;
        }
    }

    private static final int HOLD = 350, HOLD_BACK = 400, AGAIN = 50;
    private static final int TEAL = 0xFF0F766E, WHITE = 0xFFFFFFFF;

    private final Listener listener;
    private final Look look;
    private final float dp = getResources().getDisplayMetrics().density;
    private final LinearLayout words;
    /** What is in the row of words now. */
    private List<String> shown = List.of();
    private int picked = -1;
    private final LinearLayout[] rows = new LinearLayout[4];
    private String letters, mode, enter;
    private int page;
    /** 0 off, 1 for the next letter, 2 until it is tapped again. */
    private int shift;
    /** Shift is on because a sentence starts, not because of a tap. */
    private boolean itself;
    /** The key under the finger that came down last. */
    private KeyView pressed;

    Keys(Context context, Listener listener, Look look) {
        super(context);
        this.listener = listener;
        this.look = look;
        setOrientation(VERTICAL);
        setBackgroundColor(look.back());
        words = new LinearLayout(context);
        words.setContentDescription("Words");
        HorizontalScrollView all = new HorizontalScrollView(context);
        all.setHorizontalScrollBarEnabled(false);
        all.setFillViewport(true);
        all.addView(words);
        addView(all, new LayoutParams(-1, px(Math.min(look.height, 48))));
        for (int i = 0; i < rows.length; i++) addView(rows[i] = new LinearLayout(context), new LayoutParams(-1, px(look.height)));
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_YES); // else screen readers on Android 9 keep the keys of the last page
        setOnApplyWindowInsetsListener((v, insets) -> {
            leaveRoom(insets);
            return insets;
        });
    }

    /** Room for Android's own buttons, below and, on a phone held sideways, at the side. */
    @SuppressWarnings("deprecation") // the only way before Android 11
    private void leaveRoom(WindowInsets in) {
        if (Build.VERSION.SDK_INT < 30) {
            setPadding(in.getSystemWindowInsetLeft(), 0, in.getSystemWindowInsetRight(), in.getSystemWindowInsetBottom());
        } else {
            android.graphics.Insets room = in.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            setPadding(room.left, 0, room.right, room.bottom);
        }
    }

    private int px(float size) {
        return Math.round(size * dp);
    }

    /** Another keyboard or another box. */
    void show(String letters, String mode, String enter, int page) {
        this.letters = letters;
        this.mode = mode;
        this.enter = enter;
        this.page = page;
        shift = 0;
        words(List.of(), -1);
        build();
    }

    private void build() {
        pressed = null;
        List<List<Key>> keys = Pages.of(page, letters, mode, enter);
        for (int i = 0; i < rows.length; i++) {
            rows[i].removeAllViews();
            for (Key key : keys.get(i)) rows[i].addView(new KeyView(getContext(), key), new LayoutParams(0, -1, key.width()));
        }
        tell();
    }

    /** Gives every key the name of what it does now. */
    private void tell() {
        for (LinearLayout row : rows) {
            for (int i = 0; i < row.getChildCount(); i++) ((KeyView) row.getChildAt(i)).tell();
        }
        // Of many new names at once, Android 9 tells screen readers nothing.
        if (getParent() != null) getParent().notifySubtreeAccessibilityStateChanged(this, this, AccessibilityEvent.CONTENT_CHANGE_TYPE_SUBTREE);
    }

    private void shift(int to) {
        itself = false;
        if (shift != to) {
            shift = to;
            tell();
        }
    }

    /** A sentence starts here, or not. Does not touch a Shift that the person tapped. */
    void capital(boolean starts) {
        if (starts && shift == 0) {
            shift(1);
            itself = true;
        } else if (!starts && itself) {
            shift(0);
        }
    }

    /** The row above the keys. `chosen` -1: a sign that waits for its letter. */
    void words(List<String> list, int chosen) {
        if (list.equals(shown) && chosen == picked) return;
        shown = List.copyOf(list);
        picked = chosen;
        words.removeAllViews();
        for (int i = 0; i < list.size(); i++) words.addView(new WordView(getContext(), list.get(i), i, i == chosen), new LayoutParams(-2, -1));
        ((View) words.getParent()).scrollTo(0, 0);
    }

    private void type(Key key, boolean held) {
        if (look.shakes) performHapticFeedback(held ? HapticFeedbackConstants.LONG_PRESS : HapticFeedbackConstants.KEYBOARD_TAP);
        switch (key.does()) {
            case LETTER -> {
                boolean small = key.small() != null && held != shift > 0;
                listener.key(small ? key.smallCodes() : key.codes(), small ? key.small() : key.big());
                if (page != Pages.LETTERS) {
                    page = Pages.LETTERS; // the sign was in the middle of a word
                    build();
                } else if (shift == 1 && !itself) {
                    shift(0);
                }
            }
            case TEXT -> listener.text(held && key.small() != null ? key.small() : key.big());
            case SHIFT -> shift(itself ? 0 : (shift + 1) % 3);
            case BACK -> listener.back();
            case PAGE -> {
                page = key.codes()[0];
                build();
            }
            case GLOBE -> listener.globe(held);
            case SPACE -> listener.text(" ");
            case ENTER -> listener.enter();
        }
    }

    /** What keys and words have in common: touch, and drawing text that always fits. */
    private abstract class Pad extends View {
        final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

        Pad(Context context) {
            super(context);
            setClickable(true);
        }

        @Override
        public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
            super.onInitializeAccessibilityNodeInfo(info);
            info.setClassName(Button.class.getName());
        }

        /** `size` in px. The middle of the text is at x, y; it gets smaller until it is no wider than `room`. */
        void write(Canvas canvas, String text, float x, float y, float size, float room, int colour) {
            paint.setTextAlign(Paint.Align.CENTER);
            paint.setTextSize(size);
            float width = paint.measureText(text);
            if (width > room) paint.setTextSize(size * room / width);
            paint.setColor(colour);
            canvas.drawText(text, x, y - (paint.ascent() + paint.descent()) / 2, paint);
        }
    }

    private final class WordView extends Pad {
        private final String word;
        private final int i;
        private final boolean chosen;

        WordView(Context context, String word, int i, boolean chosen) {
            super(context);
            this.word = word;
            this.i = i;
            this.chosen = chosen;
            setContentDescription(word);
            setSelected(chosen);
            setOnClickListener(v -> listener.word(i));
        }

        @Override
        protected void onMeasure(int width, int height) {
            paint.setTextSize(px(20));
            setMeasuredDimension(Math.max(px(64), Math.round(paint.measureText(word)) + px(32)), MeasureSpec.getSize(height));
        }

        @Override
        protected void onDraw(Canvas canvas) {
            if (chosen) {
                paint.setColor(TEAL);
                canvas.drawRoundRect(px(4), px(5), getWidth() - px(4), getHeight() - px(3), px(8), px(8), paint);
            }
            write(canvas, word, getWidth() / 2f, getHeight() / 2f, px(20), getWidth() - px(16), chosen || look.dark ? WHITE : 0xFF0F172A);
        }
    }

    private final class KeyView extends Pad {
        private final Key key;
        private final Runnable hold = this::hold;
        private final boolean holds;
        /** Backspace has repeated under this finger, so lifting it takes nothing more. */
        private boolean repeated;

        KeyView(Context context, Key key) {
            super(context);
            this.key = key;
            holds = key.small() != null || key.does() == Pages.Does.BACK || key.does() == Pages.Does.GLOBE;
            setLongClickable(holds); // for screen readers
        }

        /** Screen readers then type when the finger leaves the key. */
        @Override
        public void onInitializeAccessibilityNodeInfo(AccessibilityNodeInfo info) {
            super.onInitializeAccessibilityNodeInfo(info);
            if (Build.VERSION.SDK_INT >= 29) info.setTextEntryKey(true);
        }

        private boolean small() {
            return key.does() == Pages.Does.LETTER && key.small() != null && shift > 0;
        }

        void tell() {
            setContentDescription(small() ? key.small() : key.name());
            invalidate();
        }

        /** The key types when the finger goes up, or as soon as the next finger comes down. */
        @Override
        @SuppressLint("ClickableViewAccessibility") // performClick is there, for screen readers
        public boolean onTouchEvent(MotionEvent e) {
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN -> {
                    if (pressed != null) pressed.done();
                    pressed = this;
                    repeated = false;
                    if (holds) postDelayed(hold, key.does() == Pages.Does.BACK ? HOLD_BACK : HOLD);
                    invalidate();
                }
                case MotionEvent.ACTION_UP -> {
                    if (pressed == this) done();
                    else let();
                }
                case MotionEvent.ACTION_MOVE -> {
                    // Far away from the key means: not this one after all.
                    float away = getHeight() * 0.75f;
                    if (e.getX() < -away || e.getY() < -away || e.getX() > getWidth() + away || e.getY() > getHeight() + away) let();
                }
                case MotionEvent.ACTION_CANCEL -> let();
            }
            return true;
        }

        private void let() {
            removeCallbacks(hold);
            if (pressed == this) pressed = null;
            invalidate();
        }

        private void done() {
            let();
            if (!repeated) type(key, false);
        }

        private void hold() {
            if (key.does() == Pages.Does.BACK) {
                type(key, false);
                postDelayed(hold, AGAIN);
                repeated = true;
            } else {
                let();
                type(key, true);
            }
        }

        @Override
        public boolean performClick() {
            type(key, false);
            return true;
        }

        @Override
        public boolean performLongClick() {
            if (holds) type(key, true);
            return holds;
        }

        @Override
        protected void onDetachedFromWindow() {
            super.onDetachedFromWindow();
            removeCallbacks(hold);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            float unit = getWidth() / key.width(), left = px(3), right = getWidth() - px(3), h = getHeight();
            if (key.empty() < 0) left -= key.empty() * unit;
            else right -= key.empty() * unit;
            float middle = (left + right) / 2, room = right - left - px(4);
            boolean plain = switch (key.does()) {
                case LETTER, TEXT, SPACE -> true;
                default -> false;
            };
            boolean enter = key.does() == Pages.Does.ENTER;
            int back = look.dark ? plain ? 0xFF334155 : 0xFF1E293B : plain ? WHITE : 0xFFCBD5E1;
            if (enter) back = TEAL;
            if (pressed == this) back = enter ? 0xFF115E59 : look.dark ? 0xFF475569 : 0xFF94A3B8;
            paint.setColor(back);
            canvas.drawRoundRect(left, px(4), right, h - px(4), px(7), px(7), paint);

            int ink = enter || look.dark ? 0xFFF8FAFC : 0xFF0F172A;
            int icon = switch (key.does()) {
                case SHIFT -> shift == 0 ? R.drawable.shift : shift == 1 ? R.drawable.shift_on : R.drawable.shift_lock;
                case BACK -> R.drawable.back;
                case GLOBE -> R.drawable.globe;
                case ENTER -> key.big().isEmpty() ? R.drawable.enter : 0;
                default -> 0;
            };
            if (icon != 0) {
                Drawable d = getContext().getDrawable(icon).mutate();
                int half = px(11), x = Math.round(middle), y = Math.round(h / 2);
                d.setTint(ink);
                d.setBounds(x - half, y - half, x + half, y + half);
                d.draw(canvas);
                return;
            }
            switch (key.does()) {
                case LETTER, TEXT -> {
                    write(canvas, small() ? key.small() : key.big(), middle, h * (key.small() == null ? 0.5f : 0.54f), h * 0.42f, room, ink);
                    // In English and Avro the small letter is only the capital, so it needs no picture.
                    boolean told = key.small() != null && !key.small().equalsIgnoreCase(key.big());
                    float corner = Math.min(px(12), h * 0.3f); // sideways the keys are low
                    if (told) write(canvas, small() ? key.big() : key.small(), right - px(9), Math.max(h * 0.22f, corner * 0.95f), corner, px(16), look.dark ? 0xFFCBD5E1 : 0xFF334155);
                }
                case SPACE -> write(canvas, key.big(), middle, h / 2, px(13), room, look.dark ? 0xFFCBD5E1 : 0xFF475569);
                default -> write(canvas, key.big(), middle, h / 2, px(15), room, ink);
            }
        }
    }
}
