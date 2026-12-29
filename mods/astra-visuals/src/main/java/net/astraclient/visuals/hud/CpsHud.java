package net.astraclient.visuals.hud;

import net.minecraft.client.Minecraft;

/** Clicks per second (left | right), counted from real mouse presses over the last second. */
public final class CpsHud extends TextHud {
    private final long[] left = new long[64], right = new long[64];
    private int li, ri;

    public CpsHud() {
        super("cps", "CPS", "CPS", "Klicks pro Sekunde, links und rechts.", false, 0.01f, 0.08f);
    }

    public void click(int button) {
        long now = System.nanoTime();
        if (button == 0) {
            left[li++ & 63] = now;
        } else if (button == 1) {
            right[ri++ & 63] = now;
        }
    }

    private static int count(long[] times) {
        long since = System.nanoTime() - 1_000_000_000L;
        int n = 0;
        for (long t : times) {
            if (t > since) {
                n++;
            }
        }
        return n;
    }

    @Override
    protected String text(Minecraft mc, boolean preview) {
        return pair("", count(left), count(right));
    }
}
