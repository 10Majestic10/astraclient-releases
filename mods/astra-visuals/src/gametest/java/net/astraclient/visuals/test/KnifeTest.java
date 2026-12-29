package net.astraclient.visuals.test;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.core.Setting;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.minecraft.client.CameraType;
import org.lwjgl.glfw.GLFW;

/** Screenshots of the knife: draw, idle, inspect, attack, karambit, third person. ASTRA_TEST=knife. */
public final class KnifeTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext ctx) {
        if (!"knife".equals(System.getenv("ASTRA_TEST"))) {
            return;
        }
        ctx.runOnClient(mc -> AstraVisuals.MODULES.forEach(m -> m.setEnabled(false)));
        try (TestSingleplayerContext world = ctx.worldBuilder().create()) {
            world.getClientWorld().waitForChunksRender();
            world.getServer().runCommand("time set 6000");
            world.getServer().runCommand("gamerule doDaylightCycle false");
            world.getServer().runCommand("item replace entity @a hotbar.0 with minecraft:diamond_sword");
            world.getServer().runCommand("tp @a 0 -60 0 0 10");
            ctx.runOnClient(mc -> AstraVisuals.KNIFE.setEnabled(true));
            ctx.getInput().pressKey(o -> o.keyHotbarSlots[1]);
            ctx.waitTicks(5);
            ctx.getInput().pressKey(o -> o.keyHotbarSlots[0]);
            ctx.waitTicks(3);
            ctx.takeScreenshot("knife-draw-early");
            ctx.waitTicks(5);
            ctx.takeScreenshot("knife-draw-late");
            ctx.waitTicks(30);
            ctx.takeScreenshot("knife-idle");
            ctx.getInput().pressKey(o -> AstraVisuals.KNIFE.inspectKey);
            ctx.waitTicks(12);
            ctx.takeScreenshot("knife-inspect-1");
            ctx.waitTicks(14);
            ctx.takeScreenshot("knife-inspect-2");
            ctx.waitTicks(40);
            ctx.getInput().pressMouse(GLFW.GLFW_MOUSE_BUTTON_LEFT);
            ctx.waitTicks(2);
            ctx.takeScreenshot("knife-attack");
            ctx.waitTicks(20);
            ctx.runOnClient(mc -> mc.options.setCameraType(CameraType.THIRD_PERSON_FRONT));
            ctx.waitTicks(5);
            ctx.takeScreenshot("knife-third");
            ctx.runOnClient(mc -> {
                mc.options.setCameraType(CameraType.FIRST_PERSON);
                for (Setting s : AstraVisuals.KNIFE.settings) {
                    if (s instanceof Setting.Choice c && s.id.equals("shape")) {
                        c.index = 1;
                    }
                }
            });
            ctx.getInput().pressKey(o -> o.keyHotbarSlots[1]);
            ctx.waitTicks(3);
            ctx.getInput().pressKey(o -> o.keyHotbarSlots[0]);
            ctx.waitTicks(6);
            ctx.takeScreenshot("karambit-draw");
            ctx.waitTicks(30);
            ctx.takeScreenshot("karambit-idle");
            for (int k = 1; k < 5; k++) { // every karambit design must load and render
                int design = k;
                ctx.runOnClient(mc -> {
                    for (Setting s : AstraVisuals.KNIFE.settings) {
                        if (s instanceof Setting.Choice c && s.id.equals("skin")) {
                            c.index = design;
                        }
                    }
                });
                ctx.waitTicks(3);
                ctx.takeScreenshot("karambit-design-" + k);
            }
            ctx.getInput().pressKey(GLFW.GLFW_KEY_E);
            ctx.waitTicks(5);
            ctx.takeScreenshot("knife-inventory");
        }
    }
}
