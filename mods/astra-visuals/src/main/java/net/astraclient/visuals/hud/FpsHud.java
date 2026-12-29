package net.astraclient.visuals.hud;

import net.minecraft.client.Minecraft;

public final class FpsHud extends TextHud {
    public FpsHud() {
        super("fps", "FPS", "FPS", "Bilder pro Sekunde.", true, 0.01f, 0.01f);
    }

    @Override
    protected String text(Minecraft mc, boolean preview) {
        return number("", mc.getFps());
    }
}
