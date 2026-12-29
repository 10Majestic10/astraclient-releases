package net.astraclient.visuals.hud;

import net.astraclient.visuals.core.HudModule;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.gui.Palette;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;

/**
 * A small label + value pill. Values are cached and the string is rebuilt only when a number
 * changes, so a steady HUD allocates nothing per frame.
 */
public abstract class TextHud extends HudModule {
    private static final int PAD_X = 6, PAD_Y = 4;
    private final String label;
    private final Setting.Toggle background = add(new Setting.Toggle("background", "Hintergrund", true));
    private final Setting.Colour accent = add(new Setting.Colour("accent", "Akzentfarbe", Palette.ACCENT));
    private long k1 = Long.MIN_VALUE, k2, k3;
    private Object k4;
    private String cached = "";

    protected TextHud(String id, String name, String label, String description, boolean on, float x, float y) {
        super(id, name, description, on, x, y);
        this.label = label;
    }

    /** The value text for this frame; use the cache helpers below. */
    protected abstract String text(Minecraft mc, boolean preview);

    protected String number(String unused, int v) {
        if (k1 != v) {
            k1 = v;
            cached = Integer.toString(v);
        }
        return cached;
    }

    protected String pair(String unused, int a, int b) {
        if (k1 != a || k2 != b) {
            k1 = a;
            k2 = b;
            cached = a + " | " + b;
        }
        return cached;
    }

    protected String coords(int x, int y, int z, String facing) {
        if (k1 != x || k2 != y || k3 != z || k4 != facing) {
            k1 = x;
            k2 = y;
            k3 = z;
            k4 = facing;
            cached = x + "  " + y + "  " + z + "  " + facing;
        }
        return cached;
    }

    @Override
    public int width(Minecraft mc) {
        String v = text(mc, false);
        int lw = label.isEmpty() ? 0 : mc.font.width(label) + 5;
        return lw + mc.font.width(v) + PAD_X * 2;
    }

    @Override
    public int height(Minecraft mc) {
        return mc.font.lineHeight - 1 + PAD_Y * 2;
    }

    @Override
    public void draw(GuiGraphics g, Minecraft mc, boolean preview) {
        String v = text(mc, preview);
        int w = width(mc), h = height(mc);
        if (background.value) {
            g.fill(0, 0, w, h, 0xC00F0B1C);
            g.renderOutline(0, 0, w, h, Palette.STROKE_STRONG);
        }
        int x = PAD_X;
        if (!label.isEmpty()) {
            g.drawString(mc.font, label, x, PAD_Y, accent.value | 0xFF000000, false);
            x += mc.font.width(label) + 5;
        }
        g.drawString(mc.font, v, x, PAD_Y, Palette.TEXT, !background.value);
    }
}
