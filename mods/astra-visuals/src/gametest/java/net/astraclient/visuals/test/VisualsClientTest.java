package net.astraclient.visuals.test;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.core.Config;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.gui.HudEditorScreen;
import net.astraclient.visuals.gui.VisualsScreen;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.TitleScreen;
import org.lwjgl.glfw.GLFW;

/**
 * Drives the real client with real (simulated) mouse and keyboard input: title screen button,
 * menu controls, search, HUD editor, config robustness, then a world with every module on.
 * Screenshots land in run/screenshots; FPS numbers in the log.
 */
public final class VisualsClientTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext ctx) {
        if (System.getenv("ASTRA_TEST") != null) {
            return; // a focused probe runs instead (ProbeTest)
        }
        Path config = FabricLoader.getInstance().getConfigDir().resolve("astra-visuals.json");

        // 1. Broken or hostile config files must never crash, only fall back to defaults.
        for (String bad : List.of("{ kaputt", "[]", "null",
            "{\"modules\":{\"zoom\":{\"enabled\":\"ja\",\"settings\":{\"factor\":\"NaN\",\"smooth\":7}},\"fps\":{\"x\":1e308,\"y\":-5}}}",
            "{\"modules\":{\"knife\":{\"settings\":{\"shape\":99,\"skin\":-1}},\"outline\":{\"settings\":{\"colour\":\"#ZZZZZZ\",\"width\":1e9}}}}")) {
            ctx.runOnClient(mc -> {
                io(() -> Files.writeString(config, bad, StandardCharsets.UTF_8));
                AstraVisuals.MODULES.forEach(Module::resetToDefaults);
                Config.load(AstraVisuals.MODULES);
            });
        }
        ctx.runOnClient(mc -> {
            check(AstraVisuals.ZOOM.enabled, "zoom default kept");
            check(AstraVisuals.FPS.x >= 0 && AstraVisuals.FPS.x <= 1 && AstraVisuals.FPS.y >= 0, "hud position clamped");
            AstraVisuals.MODULES.forEach(Module::resetToDefaults);
            io(() -> Files.deleteIfExists(config));
        });

        // 2. Title screen: our button is there, our menu is not opened by itself.
        ctx.waitForScreen(TitleScreen.class);
        ctx.waitTicks(10);
        check(ctx.computeOnClient(mc -> mc.screen instanceof TitleScreen), "title screen, no auto-open");
        check(ctx.computeOnClient(mc -> Screens.getButtons(mc.screen).stream()
            .noneMatch(w -> w.getMessage().getString().equals("Astra Visuals"))), "no button on the title screen");
        ctx.takeScreenshot("01-title");
        ctx.setScreen(() -> new VisualsScreen(new TitleScreen()));
        ctx.waitForScreen(VisualsScreen.class);
        ctx.waitTicks(10);
        ctx.takeScreenshot("02-menu-welt");

        // 3. Real clicks on module switch, card (expand), chip, slider, swatch.
        clickHit(ctx, "MODULE", AstraVisuals.AURORA, 0);
        check(ctx.computeOnClient(mc -> AstraVisuals.AURORA.enabled), "switch turns aurora on");
        clickHit(ctx, "EXPAND", AstraVisuals.AURORA, 0);
        clickHit(ctx, "CHOICE", setting(AstraVisuals.AURORA, "palette"), 3);
        check(ctx.computeOnClient(mc -> ((net.astraclient.visuals.core.Setting.Choice) setting(AstraVisuals.AURORA, "palette")).index == 3), "chip selects Eis");
        double[] slider = centre(ctx, "SLIDER", setting(AstraVisuals.AURORA, "intensity"), 0);
        dragSlider(ctx, slider);
        check(ctx.computeOnClient(mc -> ((net.astraclient.visuals.core.Setting.Slider) setting(AstraVisuals.AURORA, "intensity")).value) > 0.95f, "slider drag to max");
        ctx.getInput().scroll(-10);
        ctx.waitTicks(2);
        clickHit(ctx, "EXPAND", AstraVisuals.OUTLINE, 0);
        ctx.getInput().scroll(-10);
        ctx.waitTicks(2);
        clickHit(ctx, "SWATCH", setting(AstraVisuals.OUTLINE, "colour"), net.astraclient.visuals.gui.Palette.SWATCHES[4]);
        check(ctx.computeOnClient(mc -> ((net.astraclient.visuals.core.Setting.Colour) setting(AstraVisuals.OUTLINE, "colour")).value) == net.astraclient.visuals.gui.Palette.SWATCHES[4], "swatch picks Türkis");
        clickHit(ctx, "MODULE", AstraVisuals.OUTLINE, 0);
        ctx.takeScreenshot("03-menu-controls");

        // 4. Type-to-search across categories.
        ctx.getInput().typeChars("zoom");
        ctx.waitTicks(3);
        ctx.takeScreenshot("04-search");
        for (int i = 0; i < 4; i++) {
            ctx.getInput().pressKey(GLFW.GLFW_KEY_BACKSPACE);
        }

        // 5. HUD page, switch elements on, open the editor and drag one.
        clickHit(ctx, "PAGE", null, 3);
        clickHit(ctx, "MODULE", AstraVisuals.CPS, 0);
        clickHit(ctx, "MODULE", AstraVisuals.COORDS, 0);
        clickHit(ctx, "MODULE", AstraVisuals.CROSSHAIR, 0);
        ctx.getInput().scroll(-10);
        ctx.waitTicks(2);
        clickHit(ctx, "MODULE", AstraVisuals.KEYS, 0);
        check(ctx.computeOnClient(mc -> AstraVisuals.KEYS.enabled && AstraVisuals.CROSSHAIR.enabled), "hud switches");
        ctx.takeScreenshot("05-menu-hud");
        clickHit(ctx, "ACTION", null, 2);
        ctx.waitForScreen(HudEditorScreen.class);
        float before = ctx.computeOnClient(mc -> AstraVisuals.FPS.x);
        double[] fps = ctx.computeOnClient(mc -> new double[] {
            AstraVisuals.FPS.screenX(mc.getWindow().getGuiScaledWidth(), mc) + 8,
            AstraVisuals.FPS.screenY(mc.getWindow().getGuiScaledHeight(), mc) + 6});
        double s = scale(ctx);
        ctx.getInput().setCursorPos(fps[0] * s, fps[1] * s);
        ctx.waitTick();
        ctx.getInput().holdMouse(GLFW.GLFW_MOUSE_BUTTON_LEFT);
        for (int i = 1; i <= 10; i++) {
            ctx.getInput().setCursorPos((fps[0] + i * 12) * s, (fps[1] + i * 8) * s);
            ctx.waitTick();
        }
        ctx.takeScreenshot("06-hud-editor-drag");
        ctx.getInput().releaseMouse(GLFW.GLFW_MOUSE_BUTTON_LEFT);
        check(ctx.computeOnClient(mc -> AstraVisuals.FPS.x) > before, "drag moves the FPS element");
        ctx.getInput().pressKey(GLFW.GLFW_KEY_ESCAPE);
        ctx.waitForScreen(VisualsScreen.class);
        clickHit(ctx, "PAGE", null, -1);
        ctx.takeScreenshot("07-allgemein");
        ctx.getInput().pressKey(GLFW.GLFW_KEY_ESCAPE);
        ctx.waitForScreen(TitleScreen.class);

        // 6. Saved on close, and read back.
        ctx.runOnClient(mc -> {
            String json = io(() -> Files.readString(config));
            check(json.contains("\"aurora\": {\n      \"enabled\": true"), "aurora saved");
            float x = AstraVisuals.FPS.x;
            AstraVisuals.MODULES.forEach(Module::resetToDefaults);
            Config.load(AstraVisuals.MODULES);
            check(AstraVisuals.AURORA.enabled && Math.abs(AstraVisuals.FPS.x - x) < 1e-4, "config round trip");
        });

        // 7. In a world: every module on, at night, with a sword.
        try (TestSingleplayerContext world = ctx.worldBuilder().create()) {
            world.getClientWorld().waitForChunksRender();
            world.getServer().runCommand("time set 18000");
            world.getServer().runCommand("weather clear");
            world.getServer().runCommand("give @a minecraft:diamond_sword");
            ctx.waitTicks(20);

            int fpsOff = measureFps(ctx);
            ctx.runOnClient(mc -> {
                for (Module m : AstraVisuals.MODULES) {
                    m.setEnabled(m != AstraVisuals.FULLBRIGHT);
                }
                mc.player.setXRot(-25);
            });
            ctx.waitTicks(40);
            ctx.takeScreenshot("08-world-night");
            int fpsOn = measureFps(ctx);
            AstraVisuals.LOG.info("FPS all off: {}, all on: {}", fpsOff, fpsOn);

            // Menu key in game, live preview, close.
            ctx.getInput().pressKey(o -> AstraVisuals.menuKey);
            ctx.waitForScreen(VisualsScreen.class);
            ctx.waitTicks(10);
            ctx.takeScreenshot("09-menu-in-game");
            ctx.getInput().pressKey(GLFW.GLFW_KEY_ESCAPE);
            ctx.waitForScreen(null);

            // Knife: draw animation on switching to the sword, inspect key.
            ctx.runOnClient(mc -> mc.player.setXRot(10));
            ctx.getInput().pressKey(o -> o.keyHotbarSlots[1]);
            ctx.getInput().pressKey(o -> o.keyHotbarSlots[0]);
            ctx.waitTicks(30);
            ctx.takeScreenshot("10-knife");
            ctx.getInput().pressKey(o -> AstraVisuals.KNIFE.inspectKey);
            ctx.waitTicks(16);
            ctx.takeScreenshot("11-knife-inspect");
            ctx.waitTicks(40);

            // Jump circle and trail.
            ctx.runOnClient(mc -> mc.options.setCameraType(net.minecraft.client.CameraType.THIRD_PERSON_BACK));
            ctx.getInput().holdKeyFor(o -> o.keyUp, 20);
            ctx.getInput().pressKey(o -> o.keyJump);
            ctx.waitTicks(6);
            ctx.takeScreenshot("12-trail-jump");
            ctx.runOnClient(mc -> mc.options.setCameraType(net.minecraft.client.CameraType.FIRST_PERSON));
            ctx.waitTicks(20);
            ctx.runOnClient(mc -> { mc.player.setXRot(89); AstraVisuals.OUTLINE.setEnabled(false); });
            ctx.getInput().holdKeyFor(o -> o.keyJump, 2);
            ctx.waitTicks(3);
            ctx.takeScreenshot("12b-jump-circle");
            ctx.runOnClient(mc -> mc.player.setXRot(10));

            // Zoom while held.
            ctx.getInput().holdKey(o -> AstraVisuals.ZOOM.key);
            ctx.waitTicks(15);
            ctx.takeScreenshot("13-zoom");
            ctx.getInput().releaseKey(o -> AstraVisuals.ZOOM.key);

            // Fullbright underground-like darkness: midnight, look down.
            ctx.runOnClient(mc -> AstraVisuals.FULLBRIGHT.setEnabled(true));
            ctx.waitTicks(10);
            ctx.takeScreenshot("14-fullbright");

            // Every setting at its extremes for a few frames: nothing may throw.
            ctx.runOnClient(mc -> {
                for (Module m : AstraVisuals.MODULES) {
                    for (var st : m.settings) {
                        if (st instanceof net.astraclient.visuals.core.Setting.Slider sl) {
                            sl.set(sl.max);
                        } else if (st instanceof net.astraclient.visuals.core.Setting.Choice c) {
                            c.index = c.options.length - 1;
                        }
                    }
                }
            });
            ctx.waitTicks(20);
            ctx.takeScreenshot("15-extremes");
            ctx.runOnClient(mc -> AstraVisuals.MODULES.forEach(m -> m.settings.forEach(net.astraclient.visuals.core.Setting::reset)));

            // Respawn: every effect keeps running, the crosshair stays ours.
            world.getServer().runCommand("kill @a");
            ctx.waitForScreen(net.minecraft.client.gui.screens.DeathScreen.class);
            ctx.waitTicks(25); // the respawn button unlocks after a second
            ctx.runOnClient(mc -> {
                mc.player.respawn(); // what the death screen's button does
                mc.setScreen(null);
            });
            ctx.waitTicks(40);
            check(ctx.computeOnClient(mc -> mc.player != null && mc.player.isAlive()), "respawned");
            ctx.takeScreenshot("16-after-respawn");

            // Pause screen: the menu is reachable from there.
            ctx.getInput().pressKey(GLFW.GLFW_KEY_ESCAPE);
            ctx.waitForScreen(net.minecraft.client.gui.screens.PauseScreen.class);
            ctx.waitTicks(5);
            check(ctx.computeOnClient(mc -> Screens.getButtons(mc.screen).stream()
                .anyMatch(w -> w.getMessage().getString().equals("Astra Visuals"))), "button on the pause screen");
            ctx.takeScreenshot("17-pause");
            ctx.getInput().pressKey(GLFW.GLFW_KEY_ESCAPE);
            ctx.waitForScreen(null);
        }

        // World change: a second world with everything still on must render normally.
        try (TestSingleplayerContext world = ctx.worldBuilder().create()) {
            world.getClientWorld().waitForChunksRender();
            world.getServer().runCommand("time set 18000");
            ctx.waitTicks(60);
            check(ctx.computeOnClient(mc -> AstraVisuals.AURORA.enabled && AstraVisuals.FIREFLIES.enabled), "modules survive a world change");
            ctx.takeScreenshot("18-second-world");
        }
        ctx.runOnClient(mc -> {
            AstraVisuals.MODULES.forEach(Module::resetToDefaults);
            io(() -> Files.deleteIfExists(config));
        });
    }

    private interface Io<T> { T get() throws java.io.IOException; }

    private static <T> T io(Io<T> action) {
        try {
            return action.get();
        } catch (java.io.IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
    }

    private static int measureFps(ClientGameTestContext ctx) {
        ctx.waitTicks(60);
        return ctx.computeOnClient(Minecraft::getFps);
    }

    private static net.astraclient.visuals.core.Setting setting(Module m, String id) {
        return m.settings.stream().filter(s -> s.id.equals(id)).findFirst().orElseThrow();
    }

    private static double scale(ClientGameTestContext ctx) {
        return ctx.computeOnClient(mc -> mc.getWindow().getGuiScale());
    }

    private static double[] centre(ClientGameTestContext ctx, String kind, Object target, int arg) {
        ctx.waitTicks(2);
        double[] c = ctx.computeOnClient(mc -> mc.screen instanceof VisualsScreen v ? v.centreOf(kind, target, arg) : null);
        check(c != null, "control " + kind + " " + target + " " + arg + " visible");
        return c;
    }

    private static void clickHit(ClientGameTestContext ctx, String kind, Object target, int arg) {
        click(ctx, centre(ctx, kind, target, arg));
    }

    private static void click(ClientGameTestContext ctx, double[] gui) {
        double s = scale(ctx);
        ctx.getInput().setCursorPos(gui[0] * s, gui[1] * s);
        ctx.waitTick();
        ctx.getInput().pressMouse(GLFW.GLFW_MOUSE_BUTTON_LEFT);
        ctx.waitTicks(2);
    }

    private static void dragSlider(ClientGameTestContext ctx, double[] knobArea) {
        double s = scale(ctx);
        ctx.getInput().setCursorPos(knobArea[0] * s, knobArea[1] * s);
        ctx.waitTick();
        ctx.getInput().holdMouse(GLFW.GLFW_MOUSE_BUTTON_LEFT);
        for (int i = 1; i <= 8; i++) {
            ctx.getInput().setCursorPos((knobArea[0] + i * 25) * s, knobArea[1] * s);
            ctx.waitTick();
        }
        ctx.getInput().releaseMouse(GLFW.GLFW_MOUSE_BUTTON_LEFT);
        ctx.waitTicks(2);
    }

    private static void check(boolean ok, String what) {
        if (!ok) {
            throw new AssertionError("Astra Visuals test failed: " + what);
        }
        AstraVisuals.LOG.info("ok: {}", what);
    }
}
