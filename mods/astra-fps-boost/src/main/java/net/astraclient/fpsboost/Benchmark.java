package net.astraclient.fpsboost;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.Locale;

import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;

/**
 * Measurement harness for Astra's own A/B runs, off unless {@code -Dastra.benchmark.seconds=N}.
 * Measures real frame-to-frame times inside a world (no menu open), writes
 * {@code astra-benchmark.json} into the game folder and closes the game.
 */
public final class Benchmark {
    private static final int SECONDS = Integer.getInteger("astra.benchmark.seconds", 0);
    /** A measurement run is in progress (background limits stay off so focus does not matter). */
    public static final boolean ACTIVE = SECONDS > 0;
    private static final long WARMUP_NANOS = 15_000_000_000L;
    private static final int MAX_FRAMES = 2_000_000;

    private static long[] frameNanos;
    private static int frames;
    private static long inWorldSince;
    private static long measureStart;
    private static long lastFrame;
    private static boolean done;

    private Benchmark() {}

    public static void onFrame(Minecraft mc) {
        if (SECONDS <= 0 || done) {
            return;
        }
        long now = System.nanoTime();
        if (mc.level == null || mc.player == null || Compat.menuOpen(mc)) {
            // A focus change must not pause the run.
            mc.options.pauseOnLostFocus = false;
            inWorldSince = 0;
            return;
        }
        if (inWorldSince == 0) {
            inWorldSince = now;
            return;
        }
        if (now - inWorldSince < WARMUP_NANOS) {
            lastFrame = now;
            return;
        }
        if (frameNanos == null) {
            frameNanos = new long[MAX_FRAMES];
            measureStart = now;
        } else if (frames < MAX_FRAMES) {
            frameNanos[frames++] = now - lastFrame;
        }
        lastFrame = now;
        if (now - measureStart >= SECONDS * 1_000_000_000L) {
            done = true;
            write(now - measureStart);
            mc.stop();
        }
    }

    private static void write(long totalNanos) {
        long[] sorted = Arrays.copyOf(frameNanos, frames);
        Arrays.sort(sorted);
        double avgFps = frames / (totalNanos / 1e9);
        double p50 = sorted[frames / 2] / 1e6;
        double p99 = sorted[Math.min(frames - 1, (int) (frames * 0.99))] / 1e6;
        double p999 = sorted[Math.min(frames - 1, (int) (frames * 0.999))] / 1e6;
        String json = String.format(Locale.ROOT,
            "{\"frames\":%d,\"seconds\":%.2f,\"avg_fps\":%.1f,\"median_ms\":%.3f,\"p99_ms\":%.3f,\"p999_ms\":%.3f,\"low1_fps\":%.1f,\"optimized\":%b}%n",
            frames, totalNanos / 1e9, avgFps, p50, p99, p999, 1000.0 / p99, AstraFpsBoost.optimize());
        try {
            Files.writeString(FabricLoader.getInstance().getGameDir().resolve("astra-benchmark.json"), json, StandardCharsets.UTF_8);
            AstraFpsBoost.LOG.info("benchmark: {}", json.trim());
        } catch (IOException e) {
            AstraFpsBoost.LOG.warn("could not write benchmark result", e);
        }
    }
}
