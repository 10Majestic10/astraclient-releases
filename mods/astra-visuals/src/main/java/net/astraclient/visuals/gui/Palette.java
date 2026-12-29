package net.astraclient.visuals.gui;

/**
 * Astra design tokens (docs/design/DESIGN.md of the launcher), as ARGB. Every swatch is light
 * enough to read on the dark surfaces (≥ 4.5:1).
 */
public final class Palette {
    public static final int SCRIM = 0x99050309;
    public static final int BASE = 0xF20B0814;
    public static final int SIDEBAR = 0xFF0F0B1C;
    public static final int SURFACE = 0xFF1D1733;
    public static final int SURFACE_HOVER = 0xFF251E40;
    public static final int STROKE = 0x14FFFFFF;
    public static final int STROKE_STRONG = 0x26FFFFFF;
    public static final int TEXT = 0xFFF3F0FF;
    public static final int TEXT_2 = 0xFFB3A9D4;
    public static final int MUTED = 0xFF8F85B3;
    public static final int ACCENT = 0xFFA78BFA;
    public static final int PRIMARY = 0xFF7C3AED;
    public static final int PRIMARY_DARK = 0xFF6D28D9;
    public static final int FOCUS = 0xFFC4B5FD;
    public static final int OFF = 0xFF3A3352;

    public static final int[] SWATCHES = {
        0xFFA78BFA, // Violett
        0xFFC4B5FD, // Lavendel
        0xFFF0ABFC, // Rosé
        0xFF60A5FA, // Himmel
        0xFF22D3EE, // Türkis
        0xFF34D399, // Smaragd
        0xFFFCD34D, // Gold
        0xFFD9F99D, // Limette
        0xFFF3F0FF, // Weiß
    };
    public static final String[] SWATCH_NAMES = {"Violett", "Lavendel", "Rosé", "Himmel", "Türkis", "Smaragd", "Gold", "Limette", "Weiß"};

    private Palette() {}

    /** Same colour with its alpha multiplied by {@code a} (0..1). */
    public static int alpha(int argb, float a) {
        int base = argb >>> 24;
        return Math.round(base * Math.max(0, Math.min(1, a))) << 24 | (argb & 0xFFFFFF);
    }

    public static int mix(int a, int b, float t) {
        t = Math.max(0, Math.min(1, t));
        int aa = a >>> 24, ar = a >> 16 & 255, ag = a >> 8 & 255, ab = a & 255;
        int ba = b >>> 24, br = b >> 16 & 255, bg = b >> 8 & 255, bb = b & 255;
        return Math.round(aa + (ba - aa) * t) << 24 | Math.round(ar + (br - ar) * t) << 16
            | Math.round(ag + (bg - ag) * t) << 8 | Math.round(ab + (bb - ab) * t);
    }
}
