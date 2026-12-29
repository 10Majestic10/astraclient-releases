package net.astraclient.visuals.test;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Path;

import javax.imageio.ImageIO;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.core.Module;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;

/**
 * Focused measurements, run with ASTRA_TEST=probe: average brightness with and without
 * Fullbright (dark room, open night), and whether vanilla's crosshair still shows under ours.
 */
public final class ProbeTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext ctx) {
        if (!"probe".equals(System.getenv("ASTRA_TEST"))) {
            return;
        }
        ctx.runOnClient(mc -> AstraVisuals.MODULES.forEach(m -> m.setEnabled(false)));
        try (TestSingleplayerContext world = ctx.worldBuilder().create()) {
            world.getClientWorld().waitForChunksRender();
            world.getServer().runCommand("time set 18000");
            world.getServer().runCommand("gamerule doDaylightCycle false");
            world.getServer().runCommand("tp @a 0 -60 0 0 20");
            ctx.waitTicks(20);
            luminance(ctx, "night-off", false);
            luminance(ctx, "night-on", true);
            world.getServer().runCommand("fill -5 -61 -5 5 -54 5 minecraft:stone hollow");
            world.getServer().runCommand("setblock 4 -60 4 minecraft:torch");
            world.getServer().runCommand("tp @a 0 -60 0 45 20");
            ctx.waitTicks(40);
            luminance(ctx, "room-off", false);
            luminance(ctx, "room-on", true);

            // Crosshair: dot style; vanilla's arms would light up pixels 4-6 px right of centre.
            world.getServer().runCommand("fill -5 -61 -5 5 -54 5 minecraft:air");
            world.getServer().runCommand("tp @a 0 -60 0 0 -40");
            ctx.runOnClient(mc -> {
                AstraVisuals.CROSSHAIR.style.index = 1;
                AstraVisuals.CROSSHAIR.setEnabled(true);
            });
            ctx.waitTicks(10);
            BufferedImage img = read(ctx.takeScreenshot("probe-crosshair"));
            double scale = ctx.computeOnClient(mc -> mc.getWindow().getGuiScale());
            int cx = img.getWidth() / 2, cy = img.getHeight() / 2;
            int arm = 0;
            for (int d = 3; d <= 6; d++) {
                arm = Math.max(arm, lum(img.getRGB(cx + (int) (d * scale), cy)));
            }
            AstraVisuals.LOG.info("PROBE crosshair centre {} arm {}", lum(img.getRGB(cx, cy)), arm);
        }
    }

    private static void luminance(ClientGameTestContext ctx, String name, boolean fullbright) {
        ctx.runOnClient(mc -> AstraVisuals.FULLBRIGHT.setEnabled(fullbright));
        ctx.waitTicks(10);
        BufferedImage img = read(ctx.takeScreenshot("probe-" + name));
        long sum = 0;
        int n = 0;
        // Lower half (world, not sky), skipping the hotbar.
        for (int y = img.getHeight() / 2; y < img.getHeight() * 8 / 10; y += 2) {
            for (int x = 0; x < img.getWidth(); x += 2) {
                sum += lum(img.getRGB(x, y));
                n++;
            }
        }
        AstraVisuals.LOG.info("PROBE {} mean luminance {}", name, sum / n);
    }

    private static int lum(int rgb) {
        return (int) (0.2126 * (rgb >> 16 & 255) + 0.7152 * (rgb >> 8 & 255) + 0.0722 * (rgb & 255));
    }

    private static BufferedImage read(Path p) {
        try {
            return ImageIO.read(p.toFile());
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
