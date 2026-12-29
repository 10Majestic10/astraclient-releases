package net.astraclient.visuals.module;

import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;

/**
 * Brightens dark places like a very high gamma (read by {@code LightTextureMixin} when the
 * lightmap is updated – once per frame, one float). No options file is changed.
 */
public final class Fullbright extends Module {
    public final Setting.Slider strength = add(new Setting.Slider("strength", "Stärke", 0.1f, 1f, 0.05f, 1f, "%.0f %%", 100f));

    /** Lightmap brightness factor: vanilla's slider tops out at 1, full strength is 15. */
    public float factor() {
        return 1f + 14f * strength.value;
    }

    public Fullbright() {
        super("fullbright", "Vollhelligkeit", "Höhlen und Nächte so hell wie mit Nachtsicht – ohne Trank.", Category.WORLD, false);
    }
}
