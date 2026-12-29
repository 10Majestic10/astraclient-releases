package net.astraclient.visuals.module;

import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.minecraft.client.KeyMapping;

/** Hold the zoom key to look further; the wheel adjusts it while held. */
public final class Zoom extends Module {
    private final Setting.Slider strength = add(new Setting.Slider("factor", "Vergrößerung", 2f, 10f, 0.5f, 4f, "%.1fx", 1f));
    private final Setting.Toggle smooth = add(new Setting.Toggle("smooth", "Weicher Übergang", true));
    private final Setting.Toggle wheel = add(new Setting.Toggle("scroll", "Mit Mausrad anpassen", true));
    private final Setting.Toggle slowMouse = add(new Setting.Toggle("mouse", "Maus beim Zoomen verlangsamen", true));

    public KeyMapping key;
    private float target = 1, current = 1, extra = 1;
    private long last = System.nanoTime();

    public Zoom() {
        super("zoom", "Zoom", "Taste halten, um heranzuzoomen (Standard: C). Mausrad ändert die Stärke.", Category.PLAYER, true);
    }

    private boolean held() {
        return enabled && key != null && key.isDown();
    }

    /** FOV divisor for this frame (called once per frame from GameRenderer). */
    public float factor() {
        boolean on = held();
        if (!on) {
            extra = 1;
        }
        target = on ? Math.max(1, strength.value * extra) : 1;
        long now = System.nanoTime();
        float dt = Math.min(0.1f, (now - last) / 1e9f);
        last = now;
        if (!smooth.value) {
            current = target;
        } else {
            current += (target - current) * (1 - (float) Math.exp(-dt * 14));
            if (Math.abs(current - target) < 0.001f) {
                current = target;
            }
        }
        return current;
    }

    /** @return true when the scroll was used for zoom. */
    public boolean scroll(double dy) {
        if (!held() || !wheel.value || dy == 0) {
            return false;
        }
        extra = Math.max(0.5f, Math.min(4f, extra * (dy > 0 ? 1.15f : 1 / 1.15f)));
        return true;
    }

    public double mouseScale() {
        return slowMouse.value && current > 1.01f ? 1 / current : 1;
    }
}
