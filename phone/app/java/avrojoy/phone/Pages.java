package avrojoy.phone;

import java.util.ArrayList;
import java.util.List;

/** Which key is where. */
final class Pages {
    static final int LETTERS = 0, NUMBERS = 1, SIGNS = 2;

    enum Does { LETTER, TEXT, SHIFT, BACK, PAGE, GLOBE, SPACE, ENTER }

    /**
     * One key. LETTER goes to the typing rules with the numbers in `codes`, TEXT is typed as it is, PAGE goes to page codes[0].
     * `small` is what Shift or holding the key gives, or null. `width` 1 is a tenth of the row; `empty` is the part of it that
     * only takes taps, left (below 0) or right.
     */
    record Key(Does does, String big, String small, int[] codes, int[] smallCodes, String name, float width, float empty) {
        Key at(float width, float empty) {
            return new Key(does, big, small, codes, smallCodes, name, width, empty);
        }
    }

    private Pages() {}

    /** `letters` as Core.mode gives them; `mode` is the name of that keyboard; `enter` is what Enter does in this box, or null. */
    static List<List<Key>> of(int page, String letters, String mode, String enter) {
        boolean english = mode.equals("English"), avro = mode.startsWith("Avro");
        List<List<Key>> rows = new ArrayList<>();
        for (int i = 0; i < 4; i++) rows.add(new ArrayList<>());
        Key back = key(Does.BACK, "", "Backspace");
        if (page == LETTERS) {
            for (String line : letters.split("\n")) {
                String[] k = line.split("\t");
                Key key = new Key(Does.LETTER, k[2], k[4], code(k[1]), code(k[3]), k[2], 1, 0);
                rows.get(Integer.parseInt(k[0])).add(key);
            }
            List<Key> middle = rows.get(1), last = rows.get(2);
            if (middle.size() == 9) { // the keys at the edge also take the taps beside them
                middle.set(0, middle.get(0).at(1.5f, -0.5f));
                middle.set(8, middle.get(8).at(1.5f, 0.5f));
            }
            float edge = (10 - last.size()) / 2f;
            last.add(0, key(Does.SHIFT, "", "Shift").at(edge, 0));
            last.add(back.at(edge, 0));
        } else if (page == NUMBERS) {
            String bangla = "১২৩৪৫৬৭৮৯০", latin = "1234567890";
            for (int i = 0; i < 10; i++) {
                String b = bangla.substring(i, i + 1), l = latin.substring(i, i + 1);
                rows.get(0).add(new Key(Does.TEXT, english ? l : b, english ? b : l, null, null, english ? l : b, 1, 0));
            }
            List<Key> row = rows.get(1);
            signs(row, english ? "@ # $" : "@ # ৳");
            if (avro) { // these three belong inside a word: ^ : and ,, in Avro's rules
                row.add(new Key(Does.LETTER, "ঁ", null, new int[] {0x136}, null, "ঁ", 1, 0));
                row.add(new Key(Does.LETTER, "ঃ", null, new int[] {0x1BA}, null, "ঃ", 1, 0));
                row.add(new Key(Does.LETTER, "্", null, new int[] {0xBC, 0xBC}, null, "্", 1, 0));
            } else {
                signs(row, "_ & +");
            }
            signs(row, "- ( ) /");
            rows.get(2).add(page(SIGNS));
            signs(rows.get(2), "* \" ' : ; ! ?");
            rows.get(2).add(back.at(1.5f, 0));
        } else {
            signs(rows.get(0), "~ ` | • √ ÷ × { } °");
            signs(rows.get(1), "£ € ¢ ^ = [ ] < > \\");
            rows.get(2).add(page(NUMBERS));
            signs(rows.get(2), "_ & + % “ ” …");
            rows.get(2).add(back.at(1.5f, 0));
        }
        List<Key> below = rows.get(3);
        below.add(page(page == LETTERS ? NUMBERS : LETTERS));
        below.add(key(Does.GLOBE, "", "Next keyboard"));
        below.add(text(",", "?"));
        below.add(key(Does.SPACE, mode, "Space, " + mode).at(4, 0));
        below.add(english ? text(".", "।") : text("।", "."));
        below.add(key(Does.ENTER, enter == null ? "" : enter, enter == null ? "Enter" : enter).at(1.5f, 0));
        return rows;
    }

    private static Key page(int to) {
        String[] name = {"Letters", "Numbers", "Signs"}, big = {"ABC", "?123", "=\\<"};
        return new Key(Does.PAGE, big[to], null, new int[] {to}, null, name[to], 1.5f, 0);
    }

    private static Key key(Does does, String big, String name) {
        return new Key(does, big, null, null, null, name, 1, 0);
    }

    private static Key text(String big, String small) {
        return new Key(Does.TEXT, big, small, null, null, big, 1, 0);
    }

    private static void signs(List<Key> row, String signs) {
        for (String sign : signs.split(" ")) row.add(text(sign, null));
    }

    private static int[] code(String number) {
        return new int[] {Integer.parseInt(number)};
    }
}
