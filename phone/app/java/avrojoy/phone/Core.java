package avrojoy.phone;

import java.util.Arrays;
import java.util.List;

/** The typing rules, written in Rust: phone/core/src/android.rs. */
final class Core {
    static {
        System.loadLibrary("avrojoy_phone");
    }

    private Core() {}

    /** What one key does to the text box, see Reply in phone/core/src/lib.rs. `chosen` is -1 when no suggestion is the word. */
    record Reply(boolean fresh, boolean over, boolean used, int delete, String word, List<String> list, int chosen) {
        static Reply of(String answer) {
            String[] lines = answer.split("\n", -1);
            String[] first = lines[0].split(" ");
            List<String> list = Arrays.asList(lines).subList(2, lines.length);
            int chosen = Integer.parseInt(first[4]);
            boolean shown = chosen < list.size() && list.get(chosen).equals(lines[1]);
            return new Reply(first[0].equals("1"), first[1].equals("1"), first[2].equals("1"), Integer.parseInt(first[3]), lines[1], list,
                    shown ? chosen : -1);
        }
    }

    /** Does this copy have the Bijoy keyboard? The public one does not. */
    static native boolean bijoy();

    /** The names of the keyboards that are on, one on each line. English is the first. */
    static native String start(boolean avro, boolean bijoy, String choices);

    /** Goes to that keyboard. A line for each key: row, number, letter, number with Shift, letter with Shift. */
    static native String mode(int i);

    /** `before`: what stands left of the cursor, or null when the app does not say. The answer is for Reply.of. */
    static native String key(int key, String before);

    static native String pick(int i, String before);

    /** The words for what stands before the cursor, for Reply.of. Null: offer none from now on. */
    static native String offer(String before);

    static native String end();

    /** The remembered words after a new choice, else "". */
    static native String choices();
}
