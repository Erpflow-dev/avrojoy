package avrojoy.check;

import android.app.Activity;
import android.os.Bundle;
import android.text.InputFilter;
import android.view.Gravity;
import android.view.View;
import android.view.inputmethod.InputMethodManager;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;

/** A screen with one text box, made as the check wants it. */
public class Box extends Activity {
    /** An app that turns its own page, as browsers and games do. */
    public static final class Turns extends Box {}


    static volatile Box now;
    /** The Enter action that the box got last. */
    static volatile int action;
    EditText text;
    /** Instead of the text box: a web page with one, whose script writes the text again after each letter. */
    WebView web;
    volatile boolean loaded;

    /** The keyboard writes into this box now, not into the one before. */
    boolean typing() {
        View box = web == null ? text : web;
        return hasWindowFocus() && getSystemService(InputMethodManager.class).isActive(box);
    }

    @Override
    @SuppressWarnings("SetJavaScriptEnabled")
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        String kind = getIntent().getStringExtra("kind");
        FrameLayout all = new FrameLayout(this);
        all.setFitsSystemWindows(true);
        View box;
        if (kind.startsWith("web")) {
            box = web = new WebView(this);
            web.getSettings().setJavaScriptEnabled(true);
            web.setWebViewClient(new WebViewClient() {
                @Override
                public void onPageFinished(WebView view, String url) {
                    loaded = true;
                }
            });
            String script = kind.equals("web again") ? "let v = this.value; this.value = ''; this.value = v" : "";
            web.loadData("<input id=i style='width:90%;height:3em' oninput=\"" + script + "\">", "text/html", "utf-8");
        } else {
            box = text = new EditText(this);
            text.setId(1); // so that Android keeps the text when the phone is turned
            text.setInputType(getIntent().getIntExtra("type", 1));
            text.setImeOptions(getIntent().getIntExtra("options", 0));
            if (kind.equals("capitals")) text.setFilters(new InputFilter[] {new InputFilter.AllCaps()});
            if (kind.equals("three")) text.setFilters(new InputFilter[] {new InputFilter.LengthFilter(3)});
            text.setOnEditorActionListener((view, id, event) -> {
                action = id;
                return id != 0;
            });
        }
        all.addView(box, new FrameLayout.LayoutParams(-1, web == null ? -2 : -1, Gravity.TOP));
        setContentView(all);
        box.requestFocus();
        now = this;
    }
}
