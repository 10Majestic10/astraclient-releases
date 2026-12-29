package net.astraclient.visuals.test;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.gui.SkinGalleryScreen;
import net.astraclient.visuals.gui.VisualsScreen;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import org.lwjgl.glfw.GLFW;

/** The redesigned menu in a world: pages, filter chips, empty search, skin gallery. ASTRA_TEST=gui. */
public final class GuiTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext ctx) {
        if (!"gui".equals(System.getenv("ASTRA_TEST"))) {
            return;
        }
        ctx.runOnClient(mc -> AstraVisuals.MODULES.forEach(m -> m.resetToDefaults()));
        try (TestSingleplayerContext world = ctx.worldBuilder().create()) {
            world.getClientWorld().waitForChunksRender();
            world.getServer().runCommand("time set 14000");
            world.getServer().runCommand("tp @a 0 -60 0 0 0");
            ctx.runOnClient(mc -> AstraVisuals.AURORA.setEnabled(true));
            ctx.setScreen(() -> new VisualsScreen(null));
            ctx.waitTicks(10);
            for (int page = 0; page < 4; page++) {
                click(ctx, "PAGE", page);
                ctx.takeScreenshot("gui-page-" + page);
            }
            click(ctx, "PAGE", -1);
            ctx.takeScreenshot("gui-general");
            click(ctx, "PAGE", 0);
            click(ctx, "FILTER", 1);
            ctx.takeScreenshot("gui-filter-active");
            click(ctx, "FILTER", 0);
            ctx.getInput().typeChars("xyz");
            ctx.waitTicks(3);
            ctx.takeScreenshot("gui-search-empty");
            ctx.getInput().pressKey(GLFW.GLFW_KEY_ESCAPE);
            click(ctx, "PAGE", 1);
            click(ctx, "ACTION", 3);
            ctx.waitTicks(5);
            Check.that(ctx.computeOnClient(mc -> mc.screen instanceof SkinGalleryScreen), "gallery opens");
            ctx.takeScreenshot("gui-gallery");
            ctx.getInput().pressKey(GLFW.GLFW_KEY_DOWN);
            ctx.waitTicks(3);
            ctx.takeScreenshot("gui-gallery-robot");
            ctx.getInput().pressKey(GLFW.GLFW_KEY_ENTER);
            ctx.waitTicks(3);
            Check.that(ctx.computeOnClient(mc -> AstraVisuals.MODEL_SKINS.enabled && AstraVisuals.MODEL_SKINS.skin.index == 1), "gallery wears robot");
            Check.that(ctx.computeOnClient(mc -> mc.screen instanceof VisualsScreen), "back in the menu");
            ctx.takeScreenshot("gui-after-gallery");
        }
    }

    private static void click(ClientGameTestContext ctx, String kind, int arg) {
        ctx.waitTicks(2);
        double[] c = ctx.computeOnClient(mc -> mc.screen instanceof VisualsScreen v ? v.centreOf(kind, null, arg) : null);
        Check.that(c != null, kind + " " + arg + " visible");
        double s = ctx.computeOnClient(mc -> mc.getWindow().getGuiScale());
        ctx.getInput().setCursorPos(c[0] * s, c[1] * s);
        ctx.waitTick();
        ctx.getInput().pressMouse(GLFW.GLFW_MOUSE_BUTTON_LEFT);
        ctx.waitTicks(3);
    }

    static final class Check {
        static void that(boolean ok, String what) {
            if (!ok) {
                throw new AssertionError("failed: " + what);
            }
            AstraVisuals.LOG.info("CHECK ok: {}", what);
        }
    }
}
