package net.astraclient.visuals.core;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;

/**
 * A movable HUD element. Its position is stored as a fraction of the free screen space, so it
 * stays in the same corner when the window or GUI scale changes.
 */
public abstract class HudModule extends Module {
    /** 0..1 of (screen width − element width), same for y. */
    public float x, y;
    private final float defaultX, defaultY;
    public final Setting.Slider scale;

    protected HudModule(String id, String name, String description, boolean on, float x, float y) {
        super(id, name, description, Category.HUD, on);
        this.x = this.defaultX = x;
        this.y = this.defaultY = y;
        this.scale = add(new Setting.Slider("scale", "Größe", 0.5f, 2f, 0.05f, 1f, "%.0f %%", 100f));
    }

    /** Unscaled size in GUI pixels (called every frame: no allocations). */
    public abstract int width(Minecraft mc);

    public abstract int height(Minecraft mc);

    /** Draws at (0, 0) in element space; the caller has applied position and scale. */
    public abstract void draw(GuiGraphics g, Minecraft mc, boolean preview);

    public int screenX(int screenWidth, Minecraft mc) {
        return Math.round(x * Math.max(0, screenWidth - width(mc) * scale.value));
    }

    public int screenY(int screenHeight, Minecraft mc) {
        return Math.round(y * Math.max(0, screenHeight - height(mc) * scale.value));
    }

    public void moveTo(int px, int py, int screenWidth, int screenHeight, Minecraft mc) {
        float freeX = Math.max(1, screenWidth - width(mc) * scale.value);
        float freeY = Math.max(1, screenHeight - height(mc) * scale.value);
        x = Math.max(0, Math.min(1, px / freeX));
        y = Math.max(0, Math.min(1, py / freeY));
    }

    @Override
    public void resetToDefaults() {
        super.resetToDefaults();
        x = defaultX;
        y = defaultY;
    }
}
