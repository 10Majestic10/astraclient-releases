package net.astraclient.visuals.gui;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.core.HudModule;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import org.jspecify.annotations.Nullable;

/**
 * Drag HUD elements where you want them. Edges snap to the screen border, the centre lines and
 * other elements; the wheel resizes the element under the mouse.
 */
public final class HudEditorScreen extends Screen {
    private static final int SNAP = 5, MARGIN = 4;
    private final Screen parent;
    private @Nullable HudModule dragging;
    private double grabX, grabY;
    private int guideX = -1, guideY = -1;

    public HudEditorScreen(Screen parent) {
        super(Component.literal("HUD anordnen"));
        this.parent = parent;
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public void renderBackground(GuiGraphics g, int mx, int my, float delta) {
        if (minecraft.level == null) {
            super.renderBackground(g, mx, my, delta);
        } else {
            g.fill(0, 0, width, height, 0x30000000);
        }
    }

    private int doneX() { return width / 2 - 40; }
    private int doneY() { return height - 30; }

    @Override
    public void render(GuiGraphics g, int mx, int my, float delta) {
        super.render(g, mx, my, delta);
        g.fill(width / 2, 0, width / 2 + 1, height, guideX == width / 2 ? Palette.ACCENT : 0x18FFFFFF);
        g.fill(0, height / 2, width, height / 2 + 1, guideY == height / 2 ? Palette.ACCENT : 0x18FFFFFF);
        if (guideX >= 0 && guideX != width / 2) {
            g.fill(guideX, 0, guideX + 1, height, Palette.ACCENT);
        }
        if (guideY >= 0 && guideY != height / 2) {
            g.fill(0, guideY, width, guideY + 1, Palette.ACCENT);
        }

        AstraVisuals.drawHud(g, minecraft, true);
        boolean any = false;
        for (HudModule m : AstraVisuals.HUD) {
            if (!m.enabled) {
                continue;
            }
            any = true;
            int x = m.screenX(width, minecraft), y = m.screenY(height, minecraft);
            int w = Math.round(m.width(minecraft) * m.scale.value), h = Math.round(m.height(minecraft) * m.scale.value);
            boolean hot = m == dragging || dragging == null && Ui.inside(mx, my, x, y, w, h);
            g.renderOutline(x - 2, y - 2, w + 4, h + 4, hot ? Palette.ACCENT : 0x66FFFFFF);
            if (hot) {
                String info = m.name + " · " + m.scale.text();
                int ty = y > 14 ? y - 13 : y + h + 4;
                g.drawString(font, info, x, ty, Palette.TEXT, true);
            }
        }

        String hint = any ? "Ziehen zum Verschieben · Mausrad: Größe · Esc: zurück"
            : "Keine HUD-Elemente aktiv – schalte sie unter „HUD“ ein.";
        int hw = font.width(hint) + 16;
        Ui.card(g, (width - hw) / 2, 8, (width + hw) / 2, 26, Palette.BASE, Palette.STROKE_STRONG);
        g.drawString(font, hint, (width - hw) / 2 + 8, 13, Palette.TEXT_2, false);
        Ui.button(g, font, "Fertig", doneX(), doneY(), 80, 20, true, Ui.inside(mx, my, doneX(), doneY(), 80, 20));
    }

    private @Nullable HudModule at(double mx, double my) {
        for (int i = AstraVisuals.HUD.size() - 1; i >= 0; i--) {
            HudModule m = AstraVisuals.HUD.get(i);
            if (!m.enabled) {
                continue;
            }
            int x = m.screenX(width, minecraft), y = m.screenY(height, minecraft);
            if (Ui.inside(mx, my, x - 2, y - 2, Math.round(m.width(minecraft) * m.scale.value) + 4, Math.round(m.height(minecraft) * m.scale.value) + 4)) {
                return m;
            }
        }
        return null;
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
        if (e.button() == 0 && Ui.inside(e.x(), e.y(), doneX(), doneY(), 80, 20)) {
            onClose();
            return true;
        }
        HudModule m = e.button() == 0 ? at(e.x(), e.y()) : null;
        if (m != null) {
            dragging = m;
            grabX = e.x() - m.screenX(width, minecraft);
            grabY = e.y() - m.screenY(height, minecraft);
            return true;
        }
        return super.mouseClicked(e, doubleClick);
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent e, double dx, double dy) {
        if (dragging == null) {
            return super.mouseDragged(e, dx, dy);
        }
        int w = Math.round(dragging.width(minecraft) * dragging.scale.value);
        int h = Math.round(dragging.height(minecraft) * dragging.scale.value);
        int x = (int) Math.round(e.x() - grabX), y = (int) Math.round(e.y() - grabY);
        guideX = guideY = -1;
        // Snap: screen edges (with margin), centre, then other elements' edges.
        int[] sx = snap(x, w, width);
        int[] sy = snap(y, h, height);
        x = sx[0];
        guideX = sx[1];
        y = sy[0];
        guideY = sy[1];
        if (guideX < 0 || guideY < 0) {
            for (HudModule o : AstraVisuals.HUD) {
                if (o == dragging || !o.enabled) {
                    continue;
                }
                int ox = o.screenX(width, minecraft), oy = o.screenY(height, minecraft);
                int ow = Math.round(o.width(minecraft) * o.scale.value), oh = Math.round(o.height(minecraft) * o.scale.value);
                if (guideX < 0) {
                    if (Math.abs(x - ox) <= SNAP) { x = ox; guideX = ox; }
                    else if (Math.abs(x + w - (ox + ow)) <= SNAP) { x = ox + ow - w; guideX = ox + ow; }
                }
                if (guideY < 0) {
                    if (Math.abs(y - (oy + oh + MARGIN)) <= SNAP) { y = oy + oh + MARGIN; guideY = oy + oh + MARGIN; }
                    else if (Math.abs(y + h + MARGIN - oy) <= SNAP) { y = oy - h - MARGIN; guideY = oy - MARGIN; }
                }
            }
        }
        x = Math.max(0, Math.min(width - w, x));
        y = Math.max(0, Math.min(height - h, y));
        dragging.moveTo(x, y, width, height, minecraft);
        return true;
    }

    /** @return {position, guide line or -1}. */
    private static int[] snap(int p, int size, int total) {
        if (Math.abs(p - MARGIN) <= SNAP) {
            return new int[] {MARGIN, -1};
        }
        if (Math.abs(p + size - (total - MARGIN)) <= SNAP) {
            return new int[] {total - MARGIN - size, -1};
        }
        int centre = total / 2;
        if (Math.abs(p + size / 2 - centre) <= SNAP) {
            return new int[] {centre - size / 2, centre};
        }
        return new int[] {p, -1};
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent e) {
        dragging = null;
        guideX = guideY = -1;
        return super.mouseReleased(e);
    }

    @Override
    public boolean mouseScrolled(double mx, double my, double sx, double sy) {
        HudModule m = at(mx, my);
        if (m != null && sy != 0) {
            m.scale.set(m.scale.value + (sy > 0 ? m.scale.step : -m.scale.step) * 2);
            return true;
        }
        return false;
    }

    @Override
    public boolean keyPressed(KeyEvent e) {
        return super.keyPressed(e);
    }

    @Override
    public void onClose() {
        minecraft.setScreen(parent);
    }

    @Override
    public void removed() {
        AstraVisuals.save();
    }
}
