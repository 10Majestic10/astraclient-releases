package net.astraclient.visuals.core;

import com.google.gson.JsonElement;
import com.google.gson.JsonPrimitive;

/**
 * One adjustable value of a module. Modules read {@code value} fields directly every frame, so
 * changes in the menu show up live without any event plumbing.
 */
public abstract sealed class Setting permits Setting.Toggle, Setting.Slider, Setting.Choice, Setting.Colour {
    public final String id;
    public final String label;

    protected Setting(String id, String label) {
        this.id = id;
        this.label = label;
    }

    public abstract JsonElement save();

    /** Reads a stored value; anything invalid keeps the default. */
    public abstract void load(JsonElement json);

    public abstract void reset();

    public static final class Toggle extends Setting {
        private final boolean initial;
        public boolean value;

        public Toggle(String id, String label, boolean initial) {
            super(id, label);
            this.initial = this.value = initial;
        }

        @Override public JsonElement save() { return new JsonPrimitive(value); }

        @Override public void load(JsonElement json) {
            if (json != null && json.isJsonPrimitive() && json.getAsJsonPrimitive().isBoolean()) {
                value = json.getAsBoolean();
            }
        }

        @Override public void reset() { value = initial; }
    }

    public static final class Slider extends Setting {
        public final float min, max, step;
        private final float initial;
        /** How the value is shown, e.g. "%.0f %%" or "%.1fx". */
        public final String format;
        /** Shown value = value × scale (percent sliders store 0..1). */
        public final float scale;
        public float value;

        public Slider(String id, String label, float min, float max, float step, float initial, String format, float scale) {
            super(id, label);
            this.min = min;
            this.max = max;
            this.step = step;
            this.initial = this.value = initial;
            this.format = format;
            this.scale = scale;
        }

        public void set(float v) {
            float snapped = Math.round((v - min) / step) * step + min;
            value = Math.max(min, Math.min(max, snapped));
        }

        public float fraction() {
            return (value - min) / (max - min);
        }

        public String text() {
            return String.format(java.util.Locale.GERMANY, format, value * scale);
        }

        @Override public JsonElement save() { return new JsonPrimitive(value); }

        @Override public void load(JsonElement json) {
            if (json != null && json.isJsonPrimitive() && json.getAsJsonPrimitive().isNumber()) {
                float v = json.getAsFloat();
                if (Float.isFinite(v)) {
                    set(v);
                }
            }
        }

        @Override public void reset() { value = initial; }
    }

    public static final class Choice extends Setting {
        public final String[] options;
        private final int initial;
        public int index;

        public Choice(String id, String label, int initial, String... options) {
            super(id, label);
            this.options = options;
            this.initial = this.index = initial;
        }

        public String current() {
            return options[index];
        }

        @Override public JsonElement save() { return new JsonPrimitive(index); }

        @Override public void load(JsonElement json) {
            if (json != null && json.isJsonPrimitive() && json.getAsJsonPrimitive().isNumber()) {
                int i = json.getAsInt();
                if (i >= 0 && i < options.length) {
                    index = i;
                }
            }
        }

        @Override public void reset() { index = initial; }
    }

    /** A colour from the Astra palette (no free picker: every swatch is tested for contrast). */
    public static final class Colour extends Setting {
        private final int initial;
        public int value;

        public Colour(String id, String label, int initial) {
            super(id, label);
            this.initial = this.value = initial;
        }

        @Override public JsonElement save() { return new JsonPrimitive(String.format("#%06X", value & 0xFFFFFF)); }

        @Override public void load(JsonElement json) {
            if (json != null && json.isJsonPrimitive() && json.getAsJsonPrimitive().isString()) {
                String s = json.getAsString();
                if (s.matches("#[0-9A-Fa-f]{6}")) {
                    value = 0xFF000000 | Integer.parseInt(s.substring(1), 16);
                }
            }
        }

        @Override public void reset() { value = initial; }
    }
}
