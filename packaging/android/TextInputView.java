package @APPLICATION_ID@;

import android.content.Context;
import android.text.Editable;
import android.text.Selection;
import android.text.SpannableStringBuilder;
import android.view.KeyCharacterMap;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/**
 * Receives the software keyboard's text for the game's own text fields.
 *
 * Key events cannot carry converted text such as Japanese, so this invisible view offers the
 * keyboard a real editor. It mirrors what was typed since it opened and reports each change as
 * backspaces, committed text and the text still being composed.
 */
final class TextInputView extends View {
    /** Called on the activity's UI thread. */
    interface Listener {
        void onTextEdit(int backspaces, String inserted, String preedit);
        void onTextEnter();
    }

    private final Listener listener;
    private final SpannableStringBuilder text = new SpannableStringBuilder();
    /** The committed text the game already has. */
    private String sent = "";
    private String preedit = "";

    TextInputView(Context context, Listener listener) {
        super(context);
        this.listener = listener;
        setFocusable(false);
    }

    /** Opens the keyboard for a newly focused field, or again after the player dismissed it. */
    void open() {
        clear();
        setFocusable(true);
        setFocusableInTouchMode(true);
        requestFocus();
        InputMethodManager keyboard = keyboard();
        if (keyboard == null) return;
        keyboard.restartInput(this);
        keyboard.showSoftInput(this, 0);
        // The first call is refused until the keyboard serves the newly focused view.
        post(() -> {
            if (isFocused()) keyboard.showSoftInput(this, 0);
        });
    }

    void close() {
        InputMethodManager keyboard = keyboard();
        if (keyboard != null) keyboard.hideSoftInputFromWindow(getWindowToken(), 0);
        clearFocus();
        setFocusable(false);
        clear();
    }

    @Override public boolean onCheckIsTextEditor() { return true; }

    @Override public InputConnection onCreateInputConnection(EditorInfo info) {
        info.inputType = EditorInfo.TYPE_CLASS_TEXT;
        info.imeOptions = EditorInfo.IME_ACTION_SEND | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                | EditorInfo.IME_FLAG_NO_FULLSCREEN;
        info.initialSelStart = Math.max(0, Selection.getSelectionStart(text));
        info.initialSelEnd = Math.max(0, Selection.getSelectionEnd(text));
        return new Connection();
    }

    private InputMethodManager keyboard() {
        return (InputMethodManager) getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
    }

    private void clear() {
        BaseInputConnection.removeComposingSpans(text);
        text.clear();
        Selection.setSelection(text, 0);
        sent = "";
        preedit = "";
    }

    /** Reports what changed since the last report, and the selection the keyboard must see. */
    private void publish() {
        int start = BaseInputConnection.getComposingSpanStart(text);
        int end = BaseInputConnection.getComposingSpanEnd(text);
        boolean composing = start >= 0 && end > start;
        String whole = text.toString();
        String composed = composing ? whole.substring(start, end) : "";
        String committed = composing ? whole.substring(0, start) + whole.substring(end) : whole;
        int shared = 0;
        int limit = Math.min(sent.length(), committed.length());
        while (shared < limit && sent.charAt(shared) == committed.charAt(shared)) shared++;
        // Never split a surrogate pair between what stays and what changes.
        if (shared > 0 && Character.isHighSurrogate(committed.charAt(shared - 1))) shared--;
        int backspaces = sent.codePointCount(shared, sent.length());
        String inserted = committed.substring(shared);
        if (backspaces > 0 || !inserted.isEmpty() || !composed.equals(preedit)) {
            listener.onTextEdit(backspaces, inserted, composed);
        }
        sent = committed;
        preedit = composed;
        InputMethodManager keyboard = keyboard();
        if (keyboard != null) {
            keyboard.updateSelection(this, Selection.getSelectionStart(text),
                    Selection.getSelectionEnd(text), composing ? start : -1, composing ? end : -1);
        }
    }

    private final class Connection extends BaseInputConnection {
        private int batches;

        Connection() { super(TextInputView.this, true); }

        @Override public Editable getEditable() { return text; }

        private boolean edited(boolean result) {
            if (batches == 0) publish();
            return result;
        }

        @Override public boolean beginBatchEdit() {
            batches++;
            return true;
        }

        @Override public boolean endBatchEdit() {
            if (batches > 0 && --batches == 0) publish();
            return batches > 0;
        }

        @Override public boolean setComposingText(CharSequence value, int cursor) {
            return edited(super.setComposingText(value, cursor));
        }

        @Override public boolean setComposingRegion(int start, int end) {
            return edited(super.setComposingRegion(start, end));
        }

        @Override public boolean finishComposingText() {
            return edited(super.finishComposingText());
        }

        @Override public boolean commitText(CharSequence value, int cursor) {
            // A keyboard may send its Return key as text.
            if ("\n".contentEquals(value)) return enter();
            return edited(super.commitText(value, cursor));
        }

        @Override public boolean deleteSurroundingText(int before, int after) {
            int available = Math.max(0, Selection.getSelectionStart(text));
            boolean result = edited(super.deleteSurroundingText(before, after));
            // Text from before the keyboard opened is only in the game's field.
            if (before > available) listener.onTextEdit(before - available, "", preedit);
            return result;
        }

        @Override public boolean performEditorAction(int action) { return enter(); }

        @Override public boolean sendKeyEvent(KeyEvent event) {
            boolean down = event.getAction() == KeyEvent.ACTION_DOWN;
            switch (event.getKeyCode()) {
                case KeyEvent.KEYCODE_DEL:
                    if (down) backspace();
                    return true;
                case KeyEvent.KEYCODE_ENTER:
                case KeyEvent.KEYCODE_NUMPAD_ENTER:
                    if (down) enter();
                    return true;
                default:
                    int character = event.getUnicodeChar();
                    if (character < ' ' || (character & KeyCharacterMap.COMBINING_ACCENT) != 0) {
                        return super.sendKeyEvent(event);
                    }
                    if (down) commitText(new String(Character.toChars(character)), 1);
                    return true;
            }
        }

        private void backspace() {
            int end = Selection.getSelectionEnd(text);
            int start = Selection.getSelectionStart(text);
            if (start != end && start >= 0) {
                text.delete(Math.min(start, end), Math.max(start, end));
                edited(true);
            } else if (end > 0) {
                text.delete(Character.offsetByCodePoints(text, end, -1), end);
                edited(true);
            } else {
                listener.onTextEdit(1, "", "");
            }
        }

        private boolean enter() {
            finishComposingText();
            publish();
            listener.onTextEnter();
            clear();
            publish();
            return true;
        }
    }
}