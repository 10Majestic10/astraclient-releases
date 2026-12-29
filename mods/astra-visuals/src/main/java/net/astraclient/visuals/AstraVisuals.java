package net.astraclient.visuals;

import java.util.List;

import com.mojang.blaze3d.platform.InputConstants;
import net.astraclient.visuals.core.Config;
import net.astraclient.visuals.core.HudModule;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.gui.VisualsScreen;
import net.astraclient.visuals.hud.CoordsHud;
import net.astraclient.visuals.hud.CpsHud;
import net.astraclient.visuals.hud.FpsHud;
import net.astraclient.visuals.hud.KeysHud;
import net.astraclient.visuals.module.AstraPlayers;
import net.astraclient.visuals.module.Aurora;
import net.astraclient.visuals.module.BlockOutline;
import net.astraclient.visuals.module.CapePhysics;
import net.astraclient.visuals.module.Crosshair;
import net.astraclient.visuals.module.Fireflies;
import net.astraclient.visuals.module.Fullbright;
import net.astraclient.visuals.module.JumpCircles;
import net.astraclient.visuals.module.Knife;
import net.astraclient.visuals.module.ModelSkins;
import net.astraclient.visuals.module.Trail;
import net.astraclient.visuals.module.Zoom;
import net.astraclient.visuals.render.Glow;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.rendering.v1.hud.VanillaHudElements;
import net.fabricmc.fabric.api.client.rendering.v1.world.WorldRenderEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;
import org.lwjgl.glfw.GLFW;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class AstraVisuals implements ClientModInitializer {
    public static final String ID = "astra_visuals";
    public static final Logger LOG = LoggerFactory.getLogger("Astra Visuals");

    public static final Aurora AURORA = new Aurora();
    public static final Fireflies FIREFLIES = new Fireflies();
    public static final Fullbright FULLBRIGHT = new Fullbright();
    public static final BlockOutline OUTLINE = new BlockOutline();
    public static final Trail TRAIL = new Trail();
    public static final JumpCircles JUMP_CIRCLES = new JumpCircles();
    public static final Zoom ZOOM = new Zoom();
    public static final Knife KNIFE = new Knife();
    public static final ModelSkins MODEL_SKINS = new ModelSkins();
    public static final CapePhysics CAPE_PHYSICS = new CapePhysics();
    public static final Crosshair CROSSHAIR = new Crosshair();
    public static final AstraPlayers ASTRA_PLAYERS = new AstraPlayers();
    public static final FpsHud FPS = new FpsHud();
    public static final CpsHud CPS = new CpsHud();
    public static final CoordsHud COORDS = new CoordsHud();
    public static final KeysHud KEYS = new KeysHud();

    public static final List<Module> MODULES = List.of(
        AURORA, FIREFLIES, FULLBRIGHT, OUTLINE, TRAIL, JUMP_CIRCLES, MODEL_SKINS, CAPE_PHYSICS, ASTRA_PLAYERS, ZOOM, KNIFE, CROSSHAIR, FPS, CPS, COORDS, KEYS);
    public static final List<HudModule> HUD = List.of(FPS, CPS, COORDS, KEYS);

    public static KeyMapping menuKey;

    @Override
    public void onInitializeClient() {
        Glow.init();
        net.astraclient.visuals.clips.AstraClips.init();
        Config.load(MODULES);

        KeyMapping.Category category = KeyMapping.Category.register(Identifier.fromNamespaceAndPath(ID, "main"));
        menuKey = KeyBindingHelper.registerKeyBinding(new KeyMapping("key.astra_visuals.menu", InputConstants.Type.KEYSYM, GLFW.GLFW_KEY_RIGHT_SHIFT, category));
        ZOOM.key = KeyBindingHelper.registerKeyBinding(new KeyMapping("key.astra_visuals.zoom", InputConstants.Type.KEYSYM, GLFW.GLFW_KEY_C, category));
        KNIFE.inspectKey = KeyBindingHelper.registerKeyBinding(new KeyMapping("key.astra_visuals.inspect", InputConstants.Type.KEYSYM, GLFW.GLFW_KEY_V, category));

        ClientTickEvents.END_CLIENT_TICK.register(AstraVisuals::tick);
        ClientLifecycleEvents.CLIENT_STOPPING.register(mc -> Config.save(MODULES));

        WorldRenderEvents.AFTER_ENTITIES.register(ctx -> {
            AURORA.render(ctx);
            FIREFLIES.render(ctx);
            TRAIL.render(ctx);
            JUMP_CIRCLES.render(ctx);
        });
        WorldRenderEvents.BEFORE_BLOCK_OUTLINE.register(OUTLINE::render);

        HudElementRegistry.replaceElement(VanillaHudElements.CROSSHAIR, vanilla -> (g, delta) -> {
            Minecraft mc = Minecraft.getInstance();
            if (CROSSHAIR.enabled && mc.options.getCameraType().isFirstPerson() && mc.player != null && !mc.player.isSpectator()) {
                CROSSHAIR.drawHud(g, mc);
            } else {
                vanilla.render(g, delta);
            }
        });
        HudElementRegistry.addLast(Identifier.fromNamespaceAndPath(ID, "hud"), (g, delta) -> {
            Minecraft mc = Minecraft.getInstance();
            if (!mc.options.hideGui && !(mc.screen instanceof net.astraclient.visuals.gui.HudEditorScreen) && !(mc.screen instanceof VisualsScreen)) {
                drawHud(g, mc, false);
            }
        });

        ScreenEvents.AFTER_INIT.register((mc, screen, w, h) -> {
            // Only the real pause menu (not the button-less F3+Esc variant).
            if (screen instanceof PauseScreen pause && pause.showsPauseMenu()) {
                Screens.getButtons(screen).add(Button.builder(Component.literal("Astra Visuals"), b -> mc.setScreen(new VisualsScreen(screen)))
                    .bounds(6, 6, 96, 20).build());
            }
        });
    }

    private static void tick(Minecraft mc) {
        while (menuKey.consumeClick()) {
            if (mc.screen == null) {
                mc.setScreen(new VisualsScreen(null));
            }
        }
        if (mc.level == null || mc.player == null) {
            return;
        }
        for (Module m : MODULES) {
            if (m.enabled) {
                m.tick(mc);
            }
        }
    }

    public static void drawHud(GuiGraphics g, Minecraft mc, boolean preview) {
        int sw = g.guiWidth(), sh = g.guiHeight();
        for (HudModule m : HUD) {
            if (!m.enabled) {
                continue;
            }
            g.pose().pushMatrix();
            g.pose().translate(m.screenX(sw, mc), m.screenY(sh, mc));
            g.pose().scale(m.scale.value, m.scale.value);
            m.draw(g, mc, preview);
            g.pose().popMatrix();
        }
    }

    public static void save() {
        Config.save(MODULES);
    }
}
