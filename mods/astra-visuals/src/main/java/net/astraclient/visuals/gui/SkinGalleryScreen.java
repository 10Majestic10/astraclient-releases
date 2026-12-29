package net.astraclient.visuals.gui;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.module.ModelSkins;
import net.minecraft.ChatFormatting;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.inventory.InventoryScreen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import org.lwjgl.glfw.GLFW;

/**
 * Gallery of the built-in 3D model skins: cards on the right, a large live preview of your own
 * player wearing the selected figure on the left (follows the mouse). "Anlegen" keeps it,
 * "Ohne 3D-Skin" turns the module off, Esc/"Zurück" restores what was set before.
 */
public final class SkinGalleryScreen extends Screen {
    /** Card accent per skin: the colour of its glowing detail. */
    private static final int[] ACCENTS = {0xFFF2B636, 0xFF22D3EE, 0xFFB78CFF, 0xFF9EE7FF};

    private final Screen parent;
    private final boolean wasEnabled;
    private final int wasIndex;
    private int preview;
    private boolean committed;
    private int x0, y0, w, h;

    public SkinGalleryScreen(Screen parent) {
        super(Component.literal("3D-Skins"));
        this.parent = parent;
        ModelSkins skins = AstraVisuals.MODEL_SKINS;
        wasEnabled = skins.enabled;
        wasIndex = skins.skin.index;
        preview = wasIndex;
    }

    @Override
    protected void init() {
        w = Math.min(680, width - 24);
        h = Math.min(400, height - 24);
        x0 = (width - w) / 2;
        y0 = (height - h) / 2;
        show(preview);
    }

    /** Wear the previewed skin live (restored in {@link #removed} unless committed). */
    private void show(int index) {
        preview = index;
        AstraVisuals.MODEL_SKINS.skin.index = index;
        AstraVisuals.MODEL_SKINS.enabled = true;
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public void renderBackground(GuiGraphics g, int mouseX, int mouseY, float delta) {
        g.fill(0, 0, width, height, Palette.alpha(Palette.SCRIM, 0.7f));
    }

    @Override
    public void render(GuiGraphics g, int mx, int my, float delta) {
        super.render(g, mx, my, delta);
        Ui.card(g, x0 - 1, y0 - 1, x0 + w + 1, y0 + h + 1, Palette.BASE, Palette.STROKE_STRONG);

        // Header
        g.pose().pushMatrix();
        g.pose().translate(x0 + 16, y0 + 14);
        g.pose().scale(1.5f, 1.5f);
        g.drawString(font, "3D-Skins", 0, 0, Palette.TEXT, false);
        g.pose().popMatrix();
        g.drawString(font, "Eingebaute Figuren – nur für dich sichtbar", x0 + 16, y0 + 32, Palette.MUTED, false);
        int bw = 60, bx = x0 + w - 16 - bw;
        Ui.button(g, font, "Zurück", bx, y0 + 14, bw, 18, false, Ui.inside(mx, my, bx, y0 + 14, bw, 18));
        g.fill(x0 + 16, y0 + 47, x0 + w - 16, y0 + 48, Palette.STROKE);

        // Large preview
        int pw = Math.round(w * 0.42f), px = x0 + 16, py = y0 + 58, ph = h - 58 - 16;
        Ui.card(g, px, py, px + pw, py + ph, 0xFF120E22, Palette.STROKE);
        int accent = ACCENTS[preview];
        g.fill(px + 1, py + ph - 60, px + pw - 1, py + ph - 1, Palette.alpha(accent, 0.06f));
        if (minecraft.player != null) {
            int size = Math.max(30, Math.min(ph / 3, pw / 2));
            InventoryScreen.renderEntityInInventoryFollowsMouse(g, px + 8, py + 8, px + pw - 8, py + ph - 52, size, 0.0625f, mx, my, minecraft.player);
        }
        g.drawString(font, Component.literal(ModelSkins.NAMES[preview]).withStyle(ChatFormatting.BOLD), px + 12, py + ph - 42, Palette.TEXT, false);
        g.drawString(font, fit(ModelSkins.DESCRIPTIONS[preview], pw - 24), px + 12, py + ph - 28, Palette.MUTED, false);
        if (ph > 220) {
            g.drawString(font, "Maus bewegen zum Drehen", px + 12, py + 10, Palette.MUTED, false);
        }

        // Cards
        int cx = px + pw + 12, cw = x0 + w - 16 - cx;
        int cy = py, ch = cardHeight();
        boolean compact = ch < 38;
        for (int i = 0; i < ModelSkins.IDS.length; i++) {
            boolean sel = i == preview, worn = wasEnabled && i == wasIndex;
            boolean hover = Ui.inside(mx, my, cx, cy, cw, ch);
            Ui.card(g, cx, cy, cx + cw, cy + ch, hover || sel ? Palette.SURFACE_HOVER : Palette.SURFACE,
                sel ? Palette.alpha(Palette.FOCUS, 0.8f) : hover ? Palette.STROKE_STRONG : Palette.STROKE);
            int icon = ch - 20, iy = cy + 10;
            Ui.box(g, cx + 10, iy, cx + 10 + icon, iy + icon, Palette.alpha(ACCENTS[i], 0.18f));
            Ui.box(g, cx + 10 + icon / 2 - 5, iy + icon / 2 - 5, cx + 10 + icon / 2 + 5, iy + icon / 2 + 5, ACCENTS[i]);
            int tx = cx + 20 + icon;
            if (compact) {
                g.drawString(font, ModelSkins.NAMES[i], tx, cy + (ch - 8) / 2, Palette.TEXT, false);
            } else {
                g.drawString(font, ModelSkins.NAMES[i], tx, cy + 11, Palette.TEXT, false);
                g.drawString(font, fit(ModelSkins.DESCRIPTIONS[i], cx + cw - 10 - tx), tx, cy + 25, Palette.MUTED, false);
            }
            if (worn) {
                String tag = "Getragen";
                int tw = font.width(tag) + 10;
                Ui.box(g, cx + cw - 8 - tw, cy + 8, cx + cw - 8, cy + 20, Palette.alpha(Palette.PRIMARY, 0.5f));
                g.drawString(font, tag, cx + cw - 3 - tw, cy + 10, Palette.TEXT, false);
            }
            cy += ch + 6;
        }

        // Actions
        int ay = y0 + h - 16 - 20;
        int aw = (cw - 6) / 2;
        Ui.button(g, font, "Anlegen", cx, ay, aw, 20, true, Ui.inside(mx, my, cx, ay, aw, 20));
        Ui.button(g, font, "Ohne 3D-Skin", cx + aw + 6, ay, aw, 20, false, Ui.inside(mx, my, cx + aw + 6, ay, aw, 20));
    }

    /** Card height that fits all cards above the action buttons (46 px when there is room). */
    private int cardHeight() {
        int n = ModelSkins.IDS.length, avail = (y0 + h - 16 - 20 - 8) - (y0 + 58);
        return Math.max(24, Math.min(46, (avail - 6 * (n - 1)) / n));
    }

    private String fit(String text, int width) {
        return font.width(text) <= width ? text : font.plainSubstrByWidth(text, width - font.width("…")).stripTrailing() + "…";
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
        if (e.button() != 0) {
            return super.mouseClicked(e, doubleClick);
        }
        double mx = e.x(), my = e.y();
        int pw = Math.round(w * 0.42f), px = x0 + 16, py = y0 + 58;
        int cx = px + pw + 12, cw = x0 + w - 16 - cx;
        int ch = cardHeight();
        for (int i = 0, cy = py; i < ModelSkins.IDS.length; i++, cy += ch + 6) {
            if (Ui.inside(mx, my, cx, cy, cw, ch)) {
                show(i);
                return true;
            }
        }
        int ay = y0 + h - 16 - 20, aw = (cw - 6) / 2;
        if (Ui.inside(mx, my, cx, ay, aw, 20)) {
            committed = true;
            AstraVisuals.MODEL_SKINS.setEnabled(true);
            onClose();
            return true;
        }
        if (Ui.inside(mx, my, cx + aw + 6, ay, aw, 20)) {
            committed = true;
            AstraVisuals.MODEL_SKINS.setEnabled(false);
            onClose();
            return true;
        }
        if (Ui.inside(mx, my, x0 + w - 76, y0 + 14, 60, 18)) {
            onClose();
            return true;
        }
        return super.mouseClicked(e, doubleClick);
    }

    @Override
    public boolean keyPressed(KeyEvent e) {
        // Arrow keys browse, Enter wears – the gallery works without a mouse too.
        if (e.key() == GLFW.GLFW_KEY_DOWN || e.key() == GLFW.GLFW_KEY_UP) {
            int n = ModelSkins.IDS.length;
            show((preview + (e.key() == GLFW.GLFW_KEY_DOWN ? 1 : n - 1)) % n);
            return true;
        }
        if (e.key() == GLFW.GLFW_KEY_ENTER || e.key() == GLFW.GLFW_KEY_KP_ENTER) {
            committed = true;
            AstraVisuals.MODEL_SKINS.setEnabled(true);
            onClose();
            return true;
        }
        return super.keyPressed(e);
    }

    @Override
    public void onClose() {
        minecraft.setScreen(parent);
    }

    @Override
    public void removed() {
        if (!committed) {
            AstraVisuals.MODEL_SKINS.skin.index = wasIndex;
            AstraVisuals.MODEL_SKINS.enabled = wasEnabled;
        }
        AstraVisuals.save();
    }
}
