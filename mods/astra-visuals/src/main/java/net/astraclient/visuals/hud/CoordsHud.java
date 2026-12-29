package net.astraclient.visuals.hud;

import net.minecraft.client.Minecraft;

public final class CoordsHud extends TextHud {
    private static final String[] FACING = {"S", "SW", "W", "NW", "N", "NO", "O", "SO"};

    public CoordsHud() {
        super("coords", "Koordinaten", "XYZ", "Position und Blickrichtung.", false, 0.01f, 0.15f);
    }

    @Override
    protected String text(Minecraft mc, boolean preview) {
        if (mc.player == null) {
            return "0  64  0  N";
        }
        int dir = Math.floorMod(Math.round(mc.player.getYRot() / 45f), 8);
        return coords(mc.player.getBlockX(), mc.player.getBlockY(), mc.player.getBlockZ(), FACING[dir]);
    }
}
