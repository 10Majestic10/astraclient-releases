package net.astraclient.visuals.test;

import net.astraclient.visuals.AstraVisuals;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.CameraType;

/** Screenshots of the world effects (aurora, fireflies, trail, jump sigil). Run with ASTRA_TEST=fx. */
public final class FxTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext ctx) {
        if (!"fx".equals(System.getenv("ASTRA_TEST"))) {
            return;
        }
        ctx.runOnClient(mc -> AstraVisuals.MODULES.forEach(m -> m.setEnabled(false)));
        try (TestSingleplayerContext world = ctx.worldBuilder().create()) {
            world.getClientWorld().waitForChunksRender();
            world.getServer().runCommand("time set 18000");
            world.getServer().runCommand("gamerule doDaylightCycle false");
            world.getServer().runCommand("weather clear");

            ctx.runOnClient(mc -> AstraVisuals.AURORA.setEnabled(true));
            world.getServer().runCommand("tp @a 0 -60 0 180 -22");
            ctx.waitTicks(20);
            ctx.takeScreenshot("fx-aurora-north");
            world.getServer().runCommand("tp @a 0 -60 0 150 -70");
            ctx.waitTicks(5);
            ctx.takeScreenshot("fx-aurora-up");
            ctx.waitTicks(40);
            ctx.takeScreenshot("fx-aurora-later");
            ctx.runOnClient(mc -> AstraVisuals.AURORA.setEnabled(false));

            ctx.runOnClient(mc -> AstraVisuals.FIREFLIES.setEnabled(true));
            world.getServer().runCommand("tp @a 0 -60 0 0 15");
            ctx.waitTicks(80);
            ctx.takeScreenshot("fx-fireflies");
            ctx.runOnClient(mc -> AstraVisuals.FIREFLIES.setEnabled(false));

            ctx.runOnClient(mc -> {
                AstraVisuals.TRAIL.setEnabled(true);
                mc.options.setCameraType(CameraType.THIRD_PERSON_BACK);
            });
            world.getServer().runCommand("tp @a 0 -60 0 0 25");
            ctx.getInput().holdKey(o -> o.keyUp);
            ctx.getInput().holdKey(o -> o.keyLeft);
            ctx.waitTicks(25);
            ctx.takeScreenshot("fx-trail");
            ctx.getInput().releaseKey(o -> o.keyLeft);
            ctx.getInput().releaseKey(o -> o.keyUp);
            ctx.runOnClient(mc -> {
                AstraVisuals.TRAIL.setEnabled(false);
                AstraVisuals.JUMP_CIRCLES.setEnabled(true);
            });
            world.getServer().runCommand("tp @a 0 -60 0 0 45");
            ctx.waitTicks(10);
            ctx.getInput().holdKeyFor(o -> o.keyJump, 2);
            ctx.waitTicks(3);
            ctx.takeScreenshot("fx-jump");
            // Cape physics: the sprung angle follows a step change smoothly and settles on it.
            float[] seen = ctx.computeOnClient(mc -> {
                AstraVisuals.CAPE_PHYSICS.setEnabled(true);
                var s = new net.minecraft.client.renderer.entity.state.AvatarRenderState();
                s.id = -4242;
                s.capeLean = 0;
                AstraVisuals.CAPE_PHYSICS.apply(s);
                float first = 0, last = 0;
                for (int i = 0; i < 40; i++) {
                    long until = System.nanoTime() + 20_000_000L;
                    while (System.nanoTime() < until) { Thread.onSpinWait(); }
                    s.capeLean = 50;
                    s.capeFlap = 0;
                    s.capeLean2 = 0;
                    AstraVisuals.CAPE_PHYSICS.apply(s);
                    if (i == 0) first = s.capeLean;
                    last = s.capeLean;
                }
                return new float[] {first, last};
            });
            AstraVisuals.LOG.info("cape physics: after 20 ms {}, after 0.8 s {}", seen[0], seen[1]);
            if (!(seen[0] > 0 && seen[0] < 25 && Math.abs(seen[1] - 50) < 12)) {
                throw new AssertionError("cape physics does not follow smoothly: " + seen[0] + " / " + seen[1]);
            }
            ctx.runOnClient(mc -> mc.options.setCameraType(CameraType.FIRST_PERSON));
        }
    }
}
