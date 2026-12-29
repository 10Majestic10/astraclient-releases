package net.astraclient.visuals.gui;

import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;

/**
 * Shared Astra widgets drawn with plain fills (no textures to load): rounded rectangles with a
 * 4px radius like the launcher's cards, 9×9 pixel icons, switches, buttons and chips.
 */
public final class Ui {
    /** Per-row corner insets of a 4px radius (rows from the edge inward). */
    private static final int[] CORNER = {2, 1};

    /** 9×9 icons, '#' = pixel. Drawn in the current text colour; never emoji. */
    public static final String[] ICON_WORLD = {
        "....#....", "...###...", "#..###..#", ".#######.", "..#####..", ".#######.", "#..###..#", "...###...", "....#...."};
    public static final String[] ICON_PLAYER = {
        "...###...", "..#####..", "..#####..", "...###...", ".........", ".#######.", "#########", "#########", "#########"};
    public static final String[] ICON_ITEMS = {
        "........#", ".......##", "......##.", ".....##..", "....##...", "#..##....", ".###.....", "..#......", ".#.#....."};
    public static final String[] ICON_HUD = {
        "#########", "#.......#", "#.##....#", "#.......#", "#.......#", "#....##.#", "#....##.#", "#.......#", "#########"};
    public static final String[] ICON_GENERAL = {
        "...#.#...", ".#.###.#.", "..#...#..", "##.....##", ".#.....#.", "##.....##", "..#...#..", ".#.###.#.", "...#.#..."};
    public static final String[] ICON_SEARCH = {
        ".###.....", "#...#....", "#...#....", "#...#....", ".###.....", ".....#...", "......#..", ".......#.", "........."};

    private Ui() {}

    /** Rounded rectangle (radius 4, less for tiny boxes). */
    public static void box(GuiGraphics g, int x0, int y0, int x1, int y1, int c) {
        int r = Math.min(CORNER.length, Math.min((x1 - x0) / 4, (y1 - y0) / 4));
        g.fill(x0, y0 + r, x1, y1 - r, c);
        for (int i = 0; i < r; i++) {
            int in = CORNER[CORNER.length - r + i];
            g.fill(x0 + in, y0 + i, x1 - in, y0 + i + 1, c);
            g.fill(x0 + in, y1 - 1 - i, x1 - in, y1 - i, c);
        }
    }

    /** Rounded box with a 1px border. */
    public static void card(GuiGraphics g, int x0, int y0, int x1, int y1, int fill, int stroke) {
        box(g, x0, y0, x1, y1, stroke);
        box(g, x0 + 1, y0 + 1, x1 - 1, y1 - 1, fill);
    }

    public static void icon(GuiGraphics g, String[] icon, int x, int y, int colour) {
        for (int row = 0; row < icon.length; row++) {
            String line = icon[row];
            for (int col = 0; col < line.length(); col++) {
                if (line.charAt(col) == '#') {
                    g.fill(x + col, y + row, x + col + 1, y + row + 1, colour);
                }
            }
        }
    }

    /** On/off switch, 22×12; {@code t} is the knob position 0..1 (animated by the caller). */
    public static void toggle(GuiGraphics g, int x, int y, float t, boolean hover) {
        int track = Palette.mix(Palette.OFF, Palette.PRIMARY, t);
        if (hover) {
            track = Palette.mix(track, 0xFFFFFFFF, 0.1f);
        }
        box(g, x, y, x + 22, y + 12, track);
        int kx = x + 2 + Math.round(t * 10);
        box(g, kx, y + 2, kx + 8, y + 10, Palette.mix(Palette.TEXT_2, Palette.TEXT, t));
    }

    public static void button(GuiGraphics g, Font font, String label, int x, int y, int w, int h, boolean primary, boolean hover) {
        int fill = primary ? (hover ? Palette.PRIMARY : Palette.PRIMARY_DARK) : (hover ? Palette.SURFACE_HOVER : Palette.SURFACE);
        card(g, x, y, x + w, y + h, fill, hover ? Palette.alpha(Palette.FOCUS, 0.7f) : primary ? Palette.alpha(Palette.FOCUS, 0.35f) : Palette.STROKE_STRONG);
        g.drawString(font, label, x + (w - font.width(label)) / 2, y + (h - 8) / 2, Palette.TEXT, false);
    }

    /** Filter chip; returns its width. */
    public static int chip(GuiGraphics g, Font font, String label, int x, int y, boolean selected, boolean hover) {
        int w = font.width(label) + 16;
        int fill = selected ? Palette.PRIMARY_DARK : hover ? Palette.SURFACE_HOVER : Palette.SURFACE;
        card(g, x, y, x + w, y + 16, fill, selected ? Palette.alpha(Palette.FOCUS, 0.5f) : hover ? Palette.STROKE_STRONG : Palette.STROKE);
        g.drawString(font, label, x + 8, y + 4, selected ? Palette.TEXT : Palette.TEXT_2, false);
        return w;
    }

    public static boolean inside(double mx, double my, int x, int y, int w, int h) {
        return mx >= x && my >= y && mx < x + w && my < y + h;
    }

    public static float ease(float t) {
        t = Math.max(0, Math.min(1, t));
        return 1 - (1 - t) * (1 - t) * (1 - t);
    }
}
