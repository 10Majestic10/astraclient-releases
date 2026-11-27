package net.astraclient.fpsboost;

import net.minecraft.client.Minecraft;

/** The few calls whose names differ between Minecraft 1.21.x and 26.x. */
final class Compat {
    private Compat() {}

    static boolean menuOpen(Minecraft mc) {
        return mc.gui.screen() != null;
    }
}
