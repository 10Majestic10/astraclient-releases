package net.astraclient.fpsboost;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

import net.fabricmc.loader.api.FabricLoader;
import net.fabricmc.loader.api.entrypoint.PreLaunchEntrypoint;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * Astra FPS Boost. Everything here is a plain client-side change that Minecraft itself offers or
 * tolerates; nothing fakes FPS counters, ping or touches what a server decides.
 *
 * <ul>
 *   <li>New instances start without the vanilla frame cap: vanilla ships VSync on and 120 FPS.</li>
 *   <li>In the background (window not focused) the game is limited to {@link #BACKGROUND_FPS}.</li>
 *   <li>Telemetry is not sent (fewer network requests, less work on world join).</li>
 * </ul>
 */
public final class AstraFpsBoost implements PreLaunchEntrypoint {
    public static final Logger LOG = LoggerFactory.getLogger("Astra FPS Boost");

    /** Frame limit while another window has focus: enough for a smooth preview, a fraction of the load. */
    public static final int BACKGROUND_FPS = 30;

    /** Turns every optimisation off (for A/B measurements): {@code -Dastra.fpsboost.disable=true}. */
    public static final boolean DISABLED = Boolean.getBoolean("astra.fpsboost.disable");

    public static boolean optimize() {
        return !DISABLED;
    }

    @Override
    public void onPreLaunch() {
        if (DISABLED) {
            LOG.info("disabled by system property");
            return;
        }
        // Runs before Minecraft reads its options: only a brand-new instance gets these defaults,
        // existing settings are never touched.
        Path options = FabricLoader.getInstance().getGameDir().resolve("options.txt");
        if (Files.exists(options)) {
            return;
        }
        try {
            // 260 is "unlimited" in the video settings; missing keys keep Minecraft's defaults.
            Files.writeString(options, "enableVsync:false\nmaxFps:260\n", StandardCharsets.UTF_8);
            LOG.info("new instance: VSync off, frame rate unlimited");
        } catch (IOException e) {
            LOG.warn("could not write default options", e);
        }
    }
}
