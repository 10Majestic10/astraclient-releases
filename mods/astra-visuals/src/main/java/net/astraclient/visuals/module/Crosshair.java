package net.astraclient.visuals.module;

import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.gui.Palette;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;

/** Your own crosshair: shape, colour, size, gap, thickness, outline and attack cooldown. */
public final class Crosshair extends Module {
    public final Setting.Choice style = add(new Setting.Choice("style", "Form", 0, "Kreuz", "Punkt", "Kreis", "Kreuz + Punkt"));
    public final Setting.Colour colour = add(new Setting.Colour("colour", "Farbe", Palette.SWATCHES[8]));
    public final Setting.Slider size = add(new Setting.Slider("size", "Länge", 2f, 12f, 1f, 5f, "%.0f px", 1f));
    public final Setting.Slider gap = add(new Setting.Slider("gap", "Abstand", 0f, 8f, 1f, 2f, "%.0f px", 1f));
    public final Setting.Slider thickness = add(new Setting.Slider("thickness", "Dicke", 1f, 3f, 1f, 1f, "%.0f px", 1f));
    public final Setting.Toggle outline = add(new Setting.Toggle("outline", "Dunkler Rand", true));
    public final Setting.Toggle cooldown = add(new Setting.Toggle("cooldown", "Angriffs-Abklingzeit", true));

    public Crosshair() {
        super("crosshair", "Fadenkreuz", "Eigenes Fadenkreuz: Form, Farbe, Größe und Abklingzeit-Anzeige.", Category.HUD, false);
    }

    /** Draws centred at (cx, cy). Used by the HUD and the live preview in the menu. */
    public void draw(GuiGraphics g, int cx, int cy, float attack) {
        int c = colour.value | 0xFF000000;
        int t = (int) thickness.value, len = (int) size.value, gp = (int) gap.value;
        int half = t / 2;
        int o = outline.value ? 0xB0000000 : 0;
        switch (style.index) {
            case 1 -> dot(g, cx, cy, t + 1, c, o);
            case 2 -> ring(g, cx, cy, Math.max(2, gp + 2), t, c, o);
            default -> {
                // Arms: left, right, top, bottom.
                rect(g, cx - gp - len, cy - half, cx - gp, cy - half + t, c, o);
                rect(g, cx + gp + 1, cy - half, cx + gp + 1 + len, cy - half + t, c, o);
                rect(g, cx - half, cy - gp - len, cx - half + t, cy - gp, c, o);
                rect(g, cx - half, cy + gp + 1, cx - half + t, cy + gp + 1 + len, c, o);
                if (style.index == 3) {
                    dot(g, cx, cy, t, c, o);
                }
            }
        }
        if (cooldown.value && attack < 1f) {
            int w = 16, y = cy + gp + len + 5;
            g.fill(cx - w / 2 - 1, y - 1, cx + w / 2 + 1, y + 2, 0x90000000);
            g.fill(cx - w / 2, y, cx - w / 2 + Math.round(w * attack), y + 1, c);
        }
    }

    public void drawHud(GuiGraphics g, Minecraft mc) {
        float attack = mc.player == null ? 1f : mc.player.getAttackStrengthScale(0f);
        draw(g, g.guiWidth() / 2, g.guiHeight() / 2, attack);
    }

    private static void rect(GuiGraphics g, int x0, int y0, int x1, int y1, int c, int o) {
        if (o != 0) {
            g.fill(x0 - 1, y0 - 1, x1 + 1, y1 + 1, o);
        }
        g.fill(x0, y0, x1, y1, c);
    }

    private static void dot(GuiGraphics g, int cx, int cy, int s, int c, int o) {
        int h = s / 2;
        rect(g, cx - h, cy - h, cx - h + s, cy - h + s, c, o);
    }

    /** Pixel ring (midpoint circle), a handful of fills. */
    private static void ring(GuiGraphics g, int cx, int cy, int r, int t, int c, int o) {
        for (int pass = o != 0 ? 0 : 1; pass < 2; pass++) {
            int col = pass == 0 ? o : c, grow = pass == 0 ? 1 : 0;
            for (int a = 0; a < 32; a++) {
                double ang = a * Math.PI / 16;
                int px = cx + (int) Math.round(Math.cos(ang) * r), py = cy + (int) Math.round(Math.sin(ang) * r);
                g.fill(px - grow, py - grow, px + t + grow, py + t + grow, col);
            }
        }
    }
}
