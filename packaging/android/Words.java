package @APPLICATION_ID@;

import android.system.ErrnoException;
import android.system.Os;
import java.util.Locale;

/** Wording for the screens Android draws itself, which cannot wait for the native library. */
final class Words {
    private Words() {}

    /** Names the device's language where the native client looks for it. */
    static void announce() {
        Locale locale = Locale.getDefault();
        String country = locale.getCountry();
        if (japanese()) country = "JP";
        if (country.isEmpty()) return;
        try {
            Os.setenv("LANG", locale.getLanguage() + "_" + country, false);
        } catch (ErrnoException error) {
            android.util.Log.w("@PRODUCT_NAME@", "Cannot name the device language", error);
        }
    }

    /** Whether the device shows its own interface in Japanese. */
    static boolean japanese() {
        return "ja".equals(Locale.getDefault().getLanguage());
    }

    /** The wording for the device's language. */
    static String of(String english, String japanese) {
        return japanese() ? japanese : english;
    }
}
