package avrojoy.phone;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.Switch;
import android.widget.TextView;
import android.widget.Toast;
import java.io.IOException;
import java.io.InputStream;
import java.util.Scanner;

/** The app's own screen: the first steps, a box to try the keyboard, and what can be changed. */
public final class Settings extends Activity {
    private SharedPreferences saved;
    private InputMethodManager keyboards;
    private LinearLayout page;
    private Button on, chosen;
    private EditText box;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        saved = getSharedPreferences("settings", MODE_PRIVATE);
        keyboards = getSystemService(InputMethodManager.class);
        page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        int edge = px(20);
        page.setPadding(edge, px(4), edge, edge);
        ScrollView all = new ScrollView(this);
        all.setFitsSystemWindows(true);
        all.addView(page);
        setContentView(all);

        title("First steps");
        on = button("", v -> startActivity(new Intent(android.provider.Settings.ACTION_INPUT_METHOD_SETTINGS)));
        chosen = button("", v -> keyboards.showInputMethodPicker());
        box = new EditText(this);
        box.setHint("Try it here");
        box.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        page.addView(box);

        if (Core.bijoy()) { // the public copy has only Avro
            title("Keyboards");
            CheckBox avro = new CheckBox(this), bijoy = new CheckBox(this);
            keyboard(avro, bijoy, "Avro", "avro");
            keyboard(bijoy, avro, "Bijoy", "bijoy");
            avro.setEnabled(bijoy.isChecked()); // one stays on
            bijoy.setEnabled(avro.isChecked());
        }

        title("Keys");
        text("Height");
        SeekBar height = new SeekBar(this);
        height.setContentDescription("Key height");
        height.setMin(48);
        height.setMax(64);
        height.setProgress(saved.getInt("height", Keyboard.HEIGHT));
        height.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar bar, int now, boolean person) {
                save(saved.edit().putInt("height", now));
            }

            @Override
            public void onStartTrackingTouch(SeekBar bar) {}

            @Override
            public void onStopTrackingTouch(SeekBar bar) {}
        });
        page.addView(height, new LinearLayout.LayoutParams(-1, px(48)));
        Switch shakes = new Switch(this);
        shakes.setText("Vibrate");
        shakes.setMinHeight(px(48));
        shakes.setChecked(saved.getBoolean("shakes", true));
        shakes.setOnCheckedChangeListener((v, now) -> save(saved.edit().putBoolean("shakes", now)));
        page.addView(shakes);

        title("Colours");
        RadioGroup themes = new RadioGroup(this);
        for (String[] theme : new String[][] {{"", "Like the phone"}, {"light", "Light"}, {"dark", "Dark"}}) {
            RadioButton one = new RadioButton(this);
            one.setText(theme[1]);
            one.setMinHeight(px(48));
            themes.addView(one);
            if (theme[0].equals(saved.getString("theme", ""))) themes.check(one.getId());
            one.setOnClickListener(v -> save(saved.edit().putString("theme", theme[0])));
        }
        page.addView(themes);

        title("Words");
        text("Avrojoy remembers which suggestion you tapped, on this phone only.");
        button("Forget my chosen words", v -> new AlertDialog.Builder(this).setMessage("Forget all words you chose? They cannot be brought back.")
                .setNegativeButton("Keep", null).setPositiveButton("Forget", (d, which) -> {
                    save(saved.edit().remove("choices"));
                    Toast.makeText(this, "Forgotten", Toast.LENGTH_SHORT).show();
                }).show());

        title("About");
        text("Avrojoy " + version() + ". Free for non-commercial use. It has no access to the internet.");
        button("Licences", v -> new AlertDialog.Builder(this).setMessage(licences()).setPositiveButton("Close", null).show());
    }

    /** Also when the person comes back from Android's own pages. */
    @Override
    public void onWindowFocusChanged(boolean here) {
        super.onWindowFocusChanged(here);
        if (here) steps();
    }

    private void steps() {
        boolean isOn = keyboards.getEnabledInputMethodList().stream().anyMatch(k -> k.getPackageName().equals(getPackageName()));
        String now = android.provider.Settings.Secure.getString(getContentResolver(), android.provider.Settings.Secure.DEFAULT_INPUT_METHOD);
        boolean isChosen = isOn && now != null && now.startsWith(getPackageName() + "/");
        on.setText(isOn ? "1. Avrojoy is on ✓" : "1. Turn on Avrojoy");
        chosen.setText(isChosen ? "2. Avrojoy is chosen ✓" : "2. Choose Avrojoy");
        chosen.setEnabled(isOn);
    }

    /** Saves, and shows it at once when the keyboard is open in the box above. */
    private void save(SharedPreferences.Editor change) {
        change.apply();
        keyboards.restartInput(box);
    }

    private void keyboard(CheckBox one, CheckBox other, String name, String setting) {
        one.setText(name);
        one.setMinHeight(px(48));
        one.setChecked(saved.getBoolean(setting, true));
        one.setOnCheckedChangeListener((v, now) -> {
            save(saved.edit().putBoolean(setting, now));
            other.setEnabled(now);
        });
        page.addView(one);
    }

    private void title(String text) {
        TextView title = text(text);
        title.setTextAppearance(android.R.style.TextAppearance_DeviceDefault_Medium);
        title.setTextColor(getColor(R.color.title));
        title.setPadding(0, px(20), 0, px(4));
        title.setAccessibilityHeading(true);
    }

    private TextView text(String text) {
        TextView view = new TextView(this);
        view.setText(text);
        view.setTextColor(getColor(R.color.text)); // Android's own grey is too pale on some versions
        page.addView(view);
        return view;
    }

    private Button button(String text, View.OnClickListener listener) {
        Button button = new Button(this);
        button.setText(text);
        button.setAllCaps(false);
        button.setOnClickListener(listener);
        page.addView(button);
        return button;
    }

    private String version() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (PackageManager.NameNotFoundException e) {
            throw new AssertionError(e); // it is this app
        }
    }

    private String licences() {
        try (InputStream file = getAssets().open("Licences.txt"); Scanner text = new Scanner(file, "UTF-8").useDelimiter("\\A")) {
            return text.next();
        } catch (IOException e) {
            return "The file is missing.";
        }
    }

    private int px(int size) {
        return Math.round(size * getResources().getDisplayMetrics().density);
    }
}
