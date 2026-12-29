package net.astraclient.visuals.test;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.module.ModelSkins;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.CameraType;
import org.lwjgl.glfw.GLFW;

/** Screenshots of every 3D model skin: front, walking, first-person arm, inventory. ASTRA_TEST=skin. */
public final class SkinTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext ctx) {
        if (!"skin".equals(System.getenv("ASTRA_TEST"))) {
            return;
        }
        ctx.runOnClient(mc -> AstraVisuals.MODULES.forEach(m -> m.setEnabled(false)));
        try (TestSingleplayerContext world = ctx.worldBuilder().create()) {
            world.getClientWorld().waitForChunksRender();
            world.getServer().runCommand("time set 6000");
            world.getServer().runCommand("gamerule doDaylightCycle false");
            ctx.runOnClient(mc -> {
                AstraVisuals.MODEL_SKINS.setEnabled(true);
                mc.options.setCameraType(CameraType.THIRD_PERSON_FRONT);
            });
            for (int i = 0; i < ModelSkins.IDS.length; i++) {
                int index = i;
                ctx.runOnClient(mc -> AstraVisuals.MODEL_SKINS.skin.index = index);
                world.getServer().runCommand("tp @a 0 -60 0 0 15");
                ctx.waitTicks(5);
                ctx.takeScreenshot("skin-" + ModelSkins.IDS[i]);
            }
            ctx.runOnClient(mc -> mc.options.setCameraType(CameraType.THIRD_PERSON_BACK));
            ctx.runOnClient(mc -> AstraVisuals.MODEL_SKINS.skin.index = 0);
            ctx.getInput().holdKey(o -> o.keyUp);
            ctx.waitTicks(12);
            ctx.takeScreenshot("skin-walk");
            ctx.getInput().releaseKey(o -> o.keyUp);
            ctx.runOnClient(mc -> {
                mc.options.setCameraType(CameraType.FIRST_PERSON);
                AstraVisuals.MODEL_SKINS.skin.index = 1;
            });
            ctx.waitTicks(10);
            ctx.takeScreenshot("skin-hand");
            ctx.getInput().pressKey(GLFW.GLFW_KEY_E);
            ctx.waitTicks(5);
            ctx.takeScreenshot("skin-inventory");
        }
    }
}
