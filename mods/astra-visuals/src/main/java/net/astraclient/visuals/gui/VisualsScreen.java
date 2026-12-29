package net.astraclient.visuals.gui;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.IdentityHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Config;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.minecraft.ChatFormatting;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.CharacterEvent;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import org.jspecify.annotations.Nullable;
import org.lwjgl.glfw.GLFW;

/**
 * The Astra Visuals menu. Categories on the left, the modules of the selected one on the right;
 * every control writes straight into the module, so the world behind updates while you adjust.
 * Saved when the menu closes.
 */
public final class VisualsScreen extends Screen {
    private static final int SIDEBAR = 136, ROW = 36, SETTING = 20, GAP = 6;
    private static final int GENERAL = -1;
    private static final Category[] CATEGORIES = Category.values();
    /** Remembered between openings. */
    private static int lastPage = 0;

    private enum Kind { PAGE, MODULE, EXPAND, TOGGLE, SLIDER, CHOICE, SWATCH, ACTION, FILTER }

    private static final class Hit {
        int x, y, w, h, arg;
        Kind kind;
        Object target;
    }

    private static final int ACT_ANIMATIONS = 0, ACT_RESET = 1, ACT_HUD = 2, ACT_GALLERY = 3;
    private static final String[] FILTERS = {"Alle", "Aktiv", "Aus"};
    private static final String VERSION = net.fabricmc.loader.api.FabricLoader.getInstance().getModContainer(AstraVisuals.ID)
        .map(c -> c.getMetadata().getVersion().getFriendlyString().split("\\+")[0]).orElse("?"); // "1.1.0", not "+mc1.21.11"
    /** Remembered between openings, like the page. */
    private static int filter = 0;

    private final @Nullable Screen parent;
    private final List<Hit> hits = new ArrayList<>();
    private int hitCount;
    private final Set<Module> expanded = new HashSet<>();
    private final Map<Object, float[]> knobs = new IdentityHashMap<>();
    private final List<Module> shown = new ArrayList<>();
    private int page = lastPage;
    private String search = "";
    private float scroll, contentHeight, viewHeight;
    private int listTop, listBottom;
    private long opened, resetArmed, lastFrame;
    private Setting.@Nullable Slider dragging;
    private int dragX, dragW;

    public VisualsScreen(@Nullable Screen parent) {
        super(Component.literal("Astra Visuals"));
        this.parent = parent;
    }

    @Override
    protected void init() {
        opened = System.currentTimeMillis();
        lastFrame = System.nanoTime();
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    public void renderBackground(GuiGraphics g, int mouseX, int mouseY, float delta) {
        if (minecraft.level == null) {
            super.renderBackground(g, mouseX, mouseY, delta);
        } else {
            // Light dim only: the world stays visible as a live preview.
            g.fill(0, 0, width, height, Palette.alpha(Palette.SCRIM, 0.55f * openProgress()));
        }
    }

    private float openProgress() {
        return Config.animations ? Ui.ease((System.currentTimeMillis() - opened) / 200f) : 1f;
    }

    // ---------------------------------------------------------------- layout & drawing

    @Override
    public void render(GuiGraphics g, int mx, int my, float delta) {
        super.render(g, mx, my, delta);
        hitCount = 0;
        long now = System.nanoTime();
        float dt = Math.min(0.1f, (now - lastFrame) / 1e9f);
        lastFrame = now;

        int w = Math.min(680, width - 24), h = Math.min(400, height - 24);
        int x0 = (width - w) / 2;
        int y0 = (height - h) / 2 + Math.round((1 - openProgress()) * 10);
        Ui.card(g, x0 - 1, y0 - 1, x0 + w + 1, y0 + h + 1, Palette.BASE, Palette.STROKE_STRONG);

        drawSidebar(g, mx, my, x0, y0, h);

        int cx = x0 + SIDEBAR + 16, cw = w - SIDEBAR - 32;
        drawHeader(g, mx, my, cx, y0, cw);

        boolean filtering = page != GENERAL || !search.isEmpty();
        if (filtering) {
            drawFilters(g, mx, my, cx, y0 + 54);
        }
        listTop = y0 + (filtering ? 76 : 54);
        listBottom = y0 + h - 10;
        viewHeight = listBottom - listTop;
        scroll = Math.max(0, Math.min(scroll, Math.max(0, contentHeight - viewHeight)));
        g.enableScissor(cx - 2, listTop, cx + cw + 2, listBottom);
        int y = listTop - Math.round(scroll);
        int start = y;
        if (page == GENERAL && search.isEmpty()) {
            y = drawGeneral(g, mx, my, cx, y, cw, dt, listTop, listBottom);
        } else {
            collectShown();
            if (shown.isEmpty()) {
                drawEmpty(g, cx, y, cw);
                y += 52;
            }
            for (Module m : shown) {
                y = drawModule(g, mx, my, m, cx, y, cw, dt, listTop, listBottom) + GAP;
            }
        }
        contentHeight = y - start;
        g.disableScissor();

        if (contentHeight > viewHeight) {
            int track = listBottom - listTop;
            int bar = Math.max(18, Math.round(track * viewHeight / contentHeight));
            int by = listTop + Math.round((track - bar) * (scroll / (contentHeight - viewHeight)));
            Ui.box(g, cx + cw + 5, by, cx + cw + 8, by + bar, Palette.STROKE_STRONG);
        }
    }

    private void drawSidebar(GuiGraphics g, int mx, int my, int x0, int y0, int h) {
        Ui.box(g, x0, y0, x0 + SIDEBAR, y0 + h, Palette.SIDEBAR);
        g.fill(x0 + SIDEBAR, y0, x0 + SIDEBAR + 1, y0 + h, Palette.STROKE);
        // Wordmark: a small violet diamond and the name.
        int bx = x0 + 14, by = y0 + 16;
        for (int i = 0; i < 4; i++) {
            g.fill(bx + 3 - i, by + i, bx + 4 + i, by + i + 1, Palette.ACCENT);
            g.fill(bx + 3 - i, by + 7 - i, bx + 4 + i, by + 8 - i, Palette.ACCENT);
        }
        g.drawString(font, Component.literal("Astra Visuals").withStyle(ChatFormatting.BOLD), bx + 12, by, Palette.TEXT, false);
        g.drawString(font, "Version " + VERSION, bx + 12, by + 12, Palette.MUTED, false);

        int y = y0 + 52;
        g.drawString(font, "KATEGORIEN", x0 + 14, y, Palette.MUTED, false);
        y += 12;
        for (int i = 0; i < CATEGORIES.length; i++) {
            Category c = CATEGORIES[i];
            int on = 0, all = 0;
            for (Module m : AstraVisuals.MODULES) {
                if (m.category == c) {
                    all++;
                    on += m.enabled ? 1 : 0;
                }
            }
            pageItem(g, mx, my, x0, y, c.label, on + "/" + all, i, ICONS[i]);
            y += 22;
        }
        y += 8;
        g.fill(x0 + 14, y, x0 + SIDEBAR - 14, y + 1, Palette.STROKE);
        y += 8;
        pageItem(g, mx, my, x0, y, "Allgemein", "", GENERAL, Ui.ICON_GENERAL);

        String key = AstraVisuals.menuKey.getTranslatedKeyMessage().getString();
        g.drawString(font, "Öffnen: " + key, x0 + 14, y0 + h - 18, Palette.MUTED, false);
    }

    private void pageItem(GuiGraphics g, int mx, int my, int x0, int y, String label, String count, int id, String[] icon) {
        int ix = x0 + 8, iw = SIDEBAR - 16;
        boolean active = page == id && search.isEmpty();
        boolean hover = Ui.inside(mx, my, ix, y, iw, 20);
        if (active) {
            Ui.box(g, ix, y, ix + iw, y + 20, Palette.SURFACE);
            g.fill(ix, y + 5, ix + 2, y + 15, Palette.ACCENT);
        } else if (hover) {
            Ui.box(g, ix, y, ix + iw, y + 20, Palette.alpha(Palette.SURFACE, 0.6f));
        }
        Ui.icon(g, icon, ix + 9, y + 5, active ? Palette.ACCENT : hover ? Palette.TEXT_2 : Palette.MUTED);
        g.drawString(font, label, ix + 24, y + 6, active || hover ? Palette.TEXT : Palette.TEXT_2, false);
        if (!count.isEmpty()) {
            g.drawString(font, count, ix + iw - 8 - font.width(count), y + 6, Palette.MUTED, false);
        }
        hit(ix, y, iw, 20, Kind.PAGE, null, id);
    }

    private void drawHeader(GuiGraphics g, int mx, int my, int cx, int y0, int cw) {
        String title, subtitle;
        if (!search.isEmpty()) {
            title = "Suche";
            subtitle = "Ergebnisse aus allen Kategorien";
        } else if (page == GENERAL) {
            title = "Allgemein";
            subtitle = "Menü, HUD-Anordnung und Zurücksetzen";
        } else {
            title = CATEGORIES[page].label;
            subtitle = CATEGORIES[page].subtitle;
        }
        g.pose().pushMatrix();
        g.pose().translate(cx, y0 + 14);
        g.pose().scale(1.5f, 1.5f);
        g.drawString(font, title, 0, 0, Palette.TEXT, false);
        g.pose().popMatrix();
        g.drawString(font, subtitle, cx, y0 + 32, Palette.MUTED, false);

        // Search field (type anywhere to search).
        int sw = 128, sx = cx + cw - sw, sy = y0 + 12;
        Ui.card(g, sx, sy, sx + sw, sy + 18, Palette.SURFACE, search.isEmpty() ? Palette.STROKE_STRONG : Palette.alpha(Palette.FOCUS, 0.6f));
        Ui.icon(g, Ui.ICON_SEARCH, sx + 7, sy + 5, search.isEmpty() ? Palette.MUTED : Palette.FOCUS);
        if (search.isEmpty()) {
            g.drawString(font, "Tippen zum Suchen", sx + 20, sy + 5, Palette.MUTED, false);
        } else {
            String shownText = font.plainSubstrByWidth(search, sw - 32, true);
            g.drawString(font, shownText, sx + 20, sy + 5, Palette.TEXT, false);
            if (System.currentTimeMillis() / 500 % 2 == 0) {
                int caret = sx + 20 + font.width(shownText) + 1;
                g.fill(caret, sy + 4, caret + 1, sy + 14, Palette.FOCUS);
            }
        }

        if (page != GENERAL && search.isEmpty()) {
            int on = 0, all = 0;
            for (Module m : AstraVisuals.MODULES) {
                if (m.category == CATEGORIES[page]) {
                    all++;
                    on += m.enabled ? 1 : 0;
                }
            }
            String count = on + " von " + all + " aktiv";
            g.drawString(font, count, cx + cw - font.width(count), y0 + 36, Palette.MUTED, false);
            if (CATEGORIES[page] == Category.HUD) {
                int bw = 92, bx = cx + cw - bw, by = y0 + 53;
                Ui.button(g, font, "HUD anordnen", bx, by, bw, 18, false, Ui.inside(mx, my, bx, by, bw, 18));
                hit(bx, by, bw, 18, Kind.ACTION, null, ACT_HUD);
            }
        }
        g.fill(cx, y0 + 47, cx + cw, y0 + 48, Palette.STROKE);
    }

    private static final String[][] ICONS = {Ui.ICON_WORLD, Ui.ICON_PLAYER, Ui.ICON_ITEMS, Ui.ICON_HUD};
    private static final String[] CHEVRON_RIGHT = {"#...", "##..", "###.", "##..", "#..."};
    private static final String[] CHEVRON_DOWN = {"#####", ".###.", "..#.."};

    /** Chips: all / active / off modules of the page or search. */
    private void drawFilters(GuiGraphics g, int mx, int my, int x, int y) {
        for (int i = 0; i < FILTERS.length; i++) {
            int w = font.width(FILTERS[i]) + 16;
            Ui.chip(g, font, FILTERS[i], x, y, filter == i, Ui.inside(mx, my, x, y, w, 16));
            hit(x, y, w, 16, Kind.FILTER, null, i);
            x += w + 6;
        }
    }

    /** Empty result: say why and what to try instead of a blank list. */
    private void drawEmpty(GuiGraphics g, int x, int y, int w) {
        Ui.card(g, x, y, x + w, y + 46, Palette.SURFACE, Palette.STROKE);
        String why = !search.isEmpty() ? "Nichts gefunden für „" + search + "“" + (filter != 0 ? " (Filter: " + FILTERS[filter] + ")" : "") + "."
            : filter == 1 ? "Hier ist noch nichts aktiv." : "Hier ist alles eingeschaltet.";
        g.drawString(font, fit(why, w - 24), x + 12, y + 10, Palette.TEXT, false);
        String hint = !search.isEmpty() ? "Versuche z. B. „Licht“, „Messer“, „Skin“ oder „HUD“ – Esc leert die Suche."
            : "Filter „Alle“ zeigt jedes Modul dieser Kategorie.";
        g.drawString(font, fit(hint, w - 24), x + 12, y + 26, Palette.MUTED, false);
    }

    private void collectShown() {
        shown.clear();
        String q = search.toLowerCase(Locale.ROOT);
        for (Module m : AstraVisuals.MODULES) {
            boolean match = q.isEmpty()
                ? m.category == CATEGORIES[page]
                : m.name.toLowerCase(Locale.ROOT).contains(q) || m.description.toLowerCase(Locale.ROOT).contains(q);
            if (match && (filter == 0 || m.enabled == (filter == 1))) {
                shown.add(m);
            }
        }
    }

    private int drawModule(GuiGraphics g, int mx, int my, Module m, int x, int y, int w, float dt, int top, int bottom) {
        boolean open = expanded.contains(m) && !m.settings.isEmpty();
        int h = ROW + (open ? m.settings.size() * SETTING + 10 : 0);
        if (y + h < top || y > bottom) {
            return y + h;
        }
        boolean visible = my >= top && my < bottom;
        boolean hover = visible && Ui.inside(mx, my, x, y, w, ROW);
        Ui.card(g, x, y, x + w, y + h, hover ? Palette.SURFACE_HOVER : Palette.SURFACE, open ? Palette.STROKE_STRONG : Palette.STROKE);
        if (m.enabled) {
            g.fill(x, y + 10, x + 2, y + ROW - 10, Palette.ACCENT);
        }
        g.drawString(font, m.name, x + 12, y + 8, Palette.TEXT, false);
        String desc = search.isEmpty() ? m.description : m.category.label + " · " + m.description;
        int room = (m == AstraVisuals.CROSSHAIR || m == AstraVisuals.MODEL_SKINS ? w - 128 : w - 70);
        g.drawString(font, fit(desc, room), x + 12, y + 20, Palette.MUTED, false);

        int tx = x + w - 34;
        float k = knob(m, m.enabled, dt);
        boolean toggleHover = visible && Ui.inside(mx, my, tx - 4, y + 8, 30, 20);
        Ui.toggle(g, tx, y + 12, k, toggleHover);
        hit(tx - 4, y + 8, 30, 20, Kind.MODULE, m, 0);

        if (m == AstraVisuals.CROSSHAIR) {
            int px = tx - 70;
            Ui.box(g, px, y + 6, px + 24, y + 30, 0xFF3B4A5C);
            AstraVisuals.CROSSHAIR.draw(g, px + 12, y + 18, 1f);
        }
        if (!m.settings.isEmpty()) {
            Ui.icon(g, open ? CHEVRON_DOWN : CHEVRON_RIGHT, tx - 15, y + 14, hover ? Palette.TEXT : Palette.MUTED);
            hit(x, y, tx - x - 6, ROW, Kind.EXPAND, m, 0);
        }
        // Registered after the card's expand area so the button wins the click.
        if (m == AstraVisuals.MODEL_SKINS) {
            int bw = 52, bx = tx - 24 - bw;
            Ui.button(g, font, "Galerie", bx, y + 9, bw, 18, false, visible && Ui.inside(mx, my, bx, y + 9, bw, 18));
            hit(bx, y + 9, bw, 18, Kind.ACTION, null, ACT_GALLERY);
        }
        if (open) {
            int sy = y + ROW;
            g.fill(x + 12, sy - 2, x + w - 12, sy - 1, Palette.STROKE);
            for (Setting s : m.settings) {
                drawSetting(g, mx, my, s, x, sy + 4, w, dt, visible);
                sy += SETTING;
            }
        }
        return y + h;
    }

    private void drawSetting(GuiGraphics g, int mx, int my, Setting s, int x, int y, int w, float dt, boolean visible) {
        g.drawString(font, s.label, x + 12, y + 4, Palette.TEXT_2, false);
        int cx = x + w / 2, cw = w / 2 - 14;
        switch (s) {
            case Setting.Toggle t -> {
                int tx = x + w - 34;
                Ui.toggle(g, tx, y + 2, knob(t, t.value, dt), visible && Ui.inside(mx, my, tx - 4, y, 30, 16));
                hit(tx - 4, y - 2, 30, 18, Kind.TOGGLE, t, 0);
            }
            case Setting.Slider sl -> {
                String text = sl.text();
                int tw = 46, track = cw - tw;
                int ty = y + 6;
                Ui.box(g, cx, ty, cx + track, ty + 4, Palette.OFF);
                int fx = cx + Math.round(track * sl.fraction());
                Ui.box(g, cx, ty, Math.max(cx + 2, fx), ty + 4, Palette.PRIMARY);
                boolean hover = visible && Ui.inside(mx, my, cx - 4, y, track + 8, 16) || dragging == sl;
                int kh = hover ? 5 : 4;
                Ui.box(g, fx - kh, ty + 2 - kh, fx + kh, ty + 2 + kh, hover ? Palette.TEXT : Palette.FOCUS);
                g.drawString(font, text, x + w - 12 - font.width(text), y + 4, Palette.TEXT, false);
                hit(cx - 4, y - 2, track + 8, 18, Kind.SLIDER, sl, track);
            }
            case Setting.Choice c -> {
                int n = c.options.length, chip = (cw + 2) / n;
                for (int i = 0; i < n; i++) {
                    int bx = cx + i * chip, bw = chip - 2;
                    boolean sel = c.index == i;
                    boolean hover = visible && Ui.inside(mx, my, bx, y, bw, 16);
                    Ui.box(g, bx, y, bx + bw, y + 16, sel ? Palette.PRIMARY_DARK : hover ? Palette.SURFACE_HOVER : 0xFF16112A);
                    String label = font.plainSubstrByWidth(c.options[i], bw - 4);
                    g.drawString(font, label, bx + (bw - font.width(label)) / 2, y + 4, sel ? Palette.TEXT : Palette.TEXT_2, false);
                    hit(bx, y, bw, 16, Kind.CHOICE, c, i);
                }
            }
            case Setting.Colour col -> {
                int sx = x + w - 12 - Palette.SWATCHES.length * 16 + 4;
                for (int i = 0; i < Palette.SWATCHES.length; i++) {
                    int c = Palette.SWATCHES[i], bx = sx + i * 16;
                    boolean sel = (col.value & 0xFFFFFF) == (c & 0xFFFFFF);
                    if (sel) {
                        Ui.box(g, bx - 2, y, bx + 14, y + 16, Palette.TEXT);
                        Ui.box(g, bx - 1, y + 1, bx + 13, y + 15, Palette.BASE);
                    }
                    Ui.box(g, bx, y + 2, bx + 12, y + 14, c);
                    if (visible && Ui.inside(mx, my, bx, y + 2, 12, 12)) {
                        g.setTooltipForNextFrame(font, Component.literal(Palette.SWATCH_NAMES[i]), mx, my);
                    }
                    hit(bx - 1, y + 1, 14, 14, Kind.SWATCH, col, c);
                }
            }
        }
    }

    private int drawGeneral(GuiGraphics g, int mx, int my, int x, int y, int w, float dt, int top, int bottom) {
        boolean visible = my >= top && my < bottom;
        // Animations
        Ui.card(g, x, y, x + w, y + ROW, Palette.SURFACE, Palette.STROKE);
        g.drawString(font, "Menü-Animationen", x + 12, y + 8, Palette.TEXT, false);
        g.drawString(font, fit("Weiches Öffnen und Umschalten. Aus: alles sofort.", w - 70), x + 12, y + 20, Palette.MUTED, false);
        int tx = x + w - 34;
        Ui.toggle(g, tx, y + 12, knob(Config.class, Config.animations, dt), visible && Ui.inside(mx, my, tx - 4, y + 8, 30, 20));
        hit(tx - 4, y + 8, 30, 20, Kind.ACTION, null, ACT_ANIMATIONS);
        y += ROW + GAP;

        // HUD layout
        Ui.card(g, x, y, x + w, y + ROW, Palette.SURFACE, Palette.STROKE);
        g.drawString(font, "HUD anordnen", x + 12, y + 8, Palette.TEXT, false);
        int bw = 70, bx = x + w - 12 - bw;
        g.drawString(font, fit("Elemente frei verschieben, Größe mit dem Mausrad.", bx - x - 24), x + 12, y + 20, Palette.MUTED, false);
        Ui.button(g, font, "Öffnen", bx, y + 9, bw, 18, false, visible && Ui.inside(mx, my, bx, y + 9, bw, 18));
        hit(bx, y + 9, bw, 18, Kind.ACTION, null, ACT_HUD);
        y += ROW + GAP;

        // Reset (asks once)
        boolean armed = System.currentTimeMillis() - resetArmed < 4000;
        Ui.card(g, x, y, x + w, y + ROW, Palette.SURFACE, Palette.STROKE);
        g.drawString(font, "Alles zurücksetzen", x + 12, y + 8, Palette.TEXT, false);
        bw = 90;
        bx = x + w - 12 - bw;
        g.drawString(font, fit(armed ? "Zum Bestätigen noch einmal klicken." : "Alle Module, Farben und HUD-Positionen.", bx - x - 24),
            x + 12, y + 20, armed ? Palette.FOCUS : Palette.MUTED, false);
        Ui.button(g, font, armed ? "Bestätigen" : "Zurücksetzen", bx, y + 9, bw, 18, armed, visible && Ui.inside(mx, my, bx, y + 9, bw, 18));
        hit(bx, y + 9, bw, 18, Kind.ACTION, null, ACT_RESET);
        y += ROW + GAP;

        // Keys (read-only info; rebinding happens in vanilla controls)
        int ih = 72;
        Ui.card(g, x, y, x + w, y + ih, Palette.SURFACE, Palette.STROKE);
        g.drawString(font, "Tasten", x + 12, y + 8, Palette.TEXT, false);
        keyLine(g, x, y + 21, w, "Menü", AstraVisuals.menuKey);
        keyLine(g, x, y + 32, w, "Zoom (halten)", AstraVisuals.ZOOM.key);
        keyLine(g, x, y + 43, w, "Messer ansehen", AstraVisuals.KNIFE.inspectKey);
        g.drawString(font, fit("Ändern unter Optionen → Steuerung → Astra Visuals.", w - 24), x + 12, y + 57, Palette.MUTED, false);
        return y + ih;
    }

    private void keyLine(GuiGraphics g, int x, int y, int w, String label, net.minecraft.client.KeyMapping key) {
        g.drawString(font, label, x + 12, y, Palette.TEXT_2, false);
        String k = key.getTranslatedKeyMessage().getString();
        g.drawString(font, k, x + w - 12 - font.width(k), y, Palette.TEXT, false);
    }

    /** Text cut to {@code width} with an ellipsis. */
    private String fit(String text, int width) {
        if (font.width(text) <= width) {
            return text;
        }
        return font.plainSubstrByWidth(text, width - font.width("…")).stripTrailing() + "…";
    }

    /** Eased 0..1 switch position per object (instant when animations are off). */
    private float knob(Object key, boolean on, float dt) {
        float[] k = knobs.computeIfAbsent(key, o -> new float[] {on ? 1 : 0});
        float target = on ? 1 : 0;
        k[0] = Config.animations ? k[0] + (target - k[0]) * Math.min(1, dt * 18) : target;
        if (Math.abs(k[0] - target) < 0.01f) {
            k[0] = target;
        }
        return k[0];
    }

    private void hit(int x, int y, int w, int h, Kind kind, @Nullable Object target, int arg) {
        Hit hit;
        if (hitCount < hits.size()) {
            hit = hits.get(hitCount);
        } else {
            hit = new Hit();
            hits.add(hit);
        }
        hitCount++;
        hit.x = x;
        hit.y = y;
        hit.w = w;
        hit.h = h;
        hit.kind = kind;
        hit.target = target;
        hit.arg = arg;
    }

    /**
     * Centre of a control in GUI pixels as drawn last frame, or null (for the in-game test, which
     * then clicks there with the real cursor). {@code kind} is the enum name, e.g. "MODULE".
     */
    public double @Nullable [] centreOf(String kind, @Nullable Object target, int arg) {
        for (int i = 0; i < hitCount; i++) {
            Hit h = hits.get(i);
            if (h.kind.name().equals(kind) && h.target == target && (target != null && h.kind != Kind.CHOICE && h.kind != Kind.SWATCH || h.arg == arg)) {
                return new double[] {h.x + h.w / 2.0, h.y + h.h / 2.0};
            }
        }
        return null;
    }

    // ---------------------------------------------------------------- input

    @Override
    public boolean mouseClicked(MouseButtonEvent e, boolean doubleClick) {
        if (e.button() != 0) {
            return super.mouseClicked(e, doubleClick);
        }
        // Later hits are drawn on top: search from the end.
        for (int i = hitCount - 1; i >= 0; i--) {
            Hit h = hits.get(i);
            if (!Ui.inside(e.x(), e.y(), h.x, h.y, h.w, h.h)) {
                continue;
            }
            if (h.kind != Kind.PAGE && h.kind != Kind.ACTION && h.kind != Kind.FILTER && !inList(e.y())) {
                continue;
            }
            click(h, e.x());
            return true;
        }
        return super.mouseClicked(e, doubleClick);
    }

    private boolean inList(double y) {
        return y >= listTop && y < listBottom;
    }

    private void click(Hit h, double mx) {
        switch (h.kind) {
            case PAGE -> {
                page = lastPage = h.arg;
                search = "";
                scroll = 0;
            }
            case MODULE -> ((Module) h.target).setEnabled(!((Module) h.target).enabled);
            case EXPAND -> {
                Module m = (Module) h.target;
                if (!expanded.remove(m)) {
                    expanded.add(m);
                }
            }
            case TOGGLE -> ((Setting.Toggle) h.target).value ^= true;
            case SLIDER -> {
                dragging = (Setting.Slider) h.target;
                dragX = h.x + 4;
                dragW = h.arg;
                drag(mx);
            }
            case CHOICE -> ((Setting.Choice) h.target).index = h.arg;
            case FILTER -> {
                filter = h.arg;
                scroll = 0;
            }
            case SWATCH -> ((Setting.Colour) h.target).value = h.arg;
            case ACTION -> action(h.arg);
        }
    }

    private void action(int id) {
        switch (id) {
            case ACT_ANIMATIONS -> Config.animations = !Config.animations;
            case ACT_HUD -> minecraft.setScreen(new HudEditorScreen(this));
            case ACT_GALLERY -> minecraft.setScreen(new SkinGalleryScreen(this));
            case ACT_RESET -> {
                if (System.currentTimeMillis() - resetArmed < 4000) {
                    AstraVisuals.MODULES.forEach(Module::resetToDefaults);
                    Config.animations = true;
                    resetArmed = 0;
                    AstraVisuals.save();
                } else {
                    resetArmed = System.currentTimeMillis();
                }
            }
            default -> {}
        }
    }

    private void drag(double mx) {
        if (dragging != null) {
            float f = (float) ((mx - dragX) / Math.max(1, dragW));
            dragging.set(dragging.min + Math.max(0, Math.min(1, f)) * (dragging.max - dragging.min));
        }
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent e, double dx, double dy) {
        if (dragging != null) {
            drag(e.x());
            return true;
        }
        return super.mouseDragged(e, dx, dy);
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent e) {
        dragging = null;
        return super.mouseReleased(e);
    }

    @Override
    public boolean mouseScrolled(double mx, double my, double sx, double sy) {
        scroll -= (float) sy * 24;
        return true;
    }

    @Override
    public boolean keyPressed(KeyEvent e) {
        if (e.isEscape() && !search.isEmpty()) {
            search = "";
            scroll = 0;
            return true;
        }
        if (e.key() == GLFW.GLFW_KEY_BACKSPACE && !search.isEmpty()) {
            search = search.substring(0, search.length() - 1);
            scroll = 0;
            return true;
        }
        if (search.isEmpty() && AstraVisuals.menuKey.matches(e)) {
            onClose();
            return true;
        }
        return super.keyPressed(e);
    }

    @Override
    public boolean charTyped(CharacterEvent e) {
        if (e.isAllowedChatCharacter() && search.length() < 24 && !(search.isEmpty() && e.codepoint() == ' ')) {
            search += e.codepointAsString();
            scroll = 0;
            return true;
        }
        return false;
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
