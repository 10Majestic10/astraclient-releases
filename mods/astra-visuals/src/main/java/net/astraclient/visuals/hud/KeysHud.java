package net.astraclient.visuals.hud;

import net.astraclient.visuals.core.HudModule;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.gui.Palette;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.gui.GuiGraphics;

/** W A S D, mouse buttons and space; pressed keys light up. Reads key state, no events. */
public final class KeysHud extends HudModule {
    private static final int K = 18, GAP = 2;
    private final Setting.Toggle mouse = add(new Setting.Toggle("mouse", "Maustasten", true));
    private final Setting.Toggle space = add(new Setting.Toggle("space", "Leertaste", true));
    private final Setting.Colour accent = add(new Setting.Colour("accent", "Akzentfarbe", Palette.ACCENT));

    public KeysHud() {
        super("keys", "Tasten", "Zeigt gedrückte Bewegungs- und Maustasten.", false, 0.01f, 0.6f);
    }

    @Override
    public int width(Minecraft mc) {
        return K * 3 + GAP * 2;
    }

    @Override
    public int height(Minecraft mc) {
        int rows = 2 + (mouse.value ? 1 : 0);
        return rows * K + (rows - 1) * GAP + (space.value ? GAP + 9 : 0);
    }

    @Override
    public void draw(GuiGraphics g, Minecraft mc, boolean preview) {
        Options o = mc.options;
        int c = accent.value | 0xFF000000;
        key(g, mc, o.keyUp, "W", K + GAP, 0, K, K, c);
        key(g, mc, o.keyLeft, "A", 0, K + GAP, K, K, c);
        key(g, mc, o.keyDown, "S", K + GAP, K + GAP, K, K, c);
        key(g, mc, o.keyRight, "D", 2 * (K + GAP), K + GAP, K, K, c);
        int y = 2 * (K + GAP);
        if (mouse.value) {
            int half = (width(mc) - GAP) / 2;
            key(g, mc, o.keyAttack, "LMB", 0, y, half, K, c);
            key(g, mc, o.keyUse, "RMB", half + GAP, y, width(mc) - half - GAP, K, c);
            y += K + GAP;
        }
        if (space.value) {
            boolean down = o.keyJump.isDown();
            g.fill(0, y, width(mc), y + 9, down ? Palette.alpha(c, 0.85f) : 0xC00F0B1C);
            g.fill(width(mc) / 2 - 8, y + 4, width(mc) / 2 + 8, y + 5, down ? 0xFF0B0814 : Palette.TEXT_2);
        }
    }

    private static void key(GuiGraphics g, Minecraft mc, KeyMapping k, String label, int x, int y, int w, int h, int accent) {
        boolean down = k.isDown();
        g.fill(x, y, x + w, y + h, down ? Palette.alpha(accent, 0.85f) : 0xC00F0B1C);
        g.renderOutline(x, y, w, h, down ? accent : Palette.STROKE_STRONG);
        int tw = mc.font.width(label);
        g.drawString(mc.font, label, x + (w - tw) / 2, y + (h - 8) / 2 + 1, down ? 0xFF0B0814 : Palette.TEXT, false);
    }
}
