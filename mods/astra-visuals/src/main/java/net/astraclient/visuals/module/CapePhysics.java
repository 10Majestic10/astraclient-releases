package net.astraclient.visuals.module;

import java.util.HashMap;
import java.util.Map;

import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;

/**
 * Softer cape movement for every cape (Minecraft's, Astra's, OptiFine's …): the three cape angles
 * Minecraft computes are followed by a damped spring per player, so the cape lags a little,
 * overshoots and settles like cloth instead of snapping. Walking adds a light flutter, standing
 * a slow sway. Runs where the cape model is posed; nothing is sent anywhere.
 */
public final class CapePhysics extends Module {
    private static final float STIFFNESS = 70f, DAMPING = 10f, STEP = 0.01f;

    private final Setting.Slider flutter = add(new Setting.Slider("flutter", "Flattern", 0f, 1f, 0.05f, 0.6f, "%.0f %%", 100f));
    /** Per player id: angle, velocity for flap, lean, lean2 – and the last time (ns) as float bits. */
    private final Map<Integer, double[]> springs = new HashMap<>();

    public CapePhysics() {
        super("cape_physics", "Cape-Physik", "Capes schwingen weich nach, flattern beim Laufen und wiegen sich im Stand – für alle Capes, auch die anderer Dienste.", Category.PLAYER, false);
    }

    /** Replaces the three cape angles in the render state with the sprung ones. */
    public void apply(AvatarRenderState s) {
        if (!enabled) {
            return;
        }
        long now = System.nanoTime();
        if (springs.size() > 256) {
            springs.clear(); // full servers: forget players nobody looked at for a while
        }
        double[] sp = springs.get(s.id);
        if (sp == null) {
            sp = new double[] {s.capeFlap, 0, s.capeLean, 0, s.capeLean2, 0, now};
            springs.put(s.id, sp);
        }
        float dt = Math.min(0.1f, Math.max(0f, (now - (long) sp[6]) / 1e9f));
        sp[6] = now;
        float t = (now / 1_000_000L % 3_600_000L) / 1000f;
        float moving = Math.max(0f, Math.min(1f, s.capeLean / 60f));
        float f = flutter.value;
        float lean = s.capeLean + f * ((float) Math.sin(t * 11) * 5 * moving + (float) Math.sin(t * 1.7f) * 2);
        float lean2 = s.capeLean2 + f * (float) Math.sin(t * 7 + 1) * 3 * moving;
        // Small fixed steps: a spring integrated in one big step explodes at low FPS.
        for (float left = dt; left > 0; left -= STEP) {
            float h = Math.min(STEP, left);
            step(sp, 0, s.capeFlap, h);
            step(sp, 2, lean, h);
            step(sp, 4, lean2, h);
        }
        s.capeFlap = (float) sp[0];
        s.capeLean = (float) sp[2];
        s.capeLean2 = (float) sp[4];
    }

    private static void step(double[] sp, int i, float target, float h) {
        sp[i + 1] += ((target - sp[i]) * STIFFNESS - sp[i + 1] * DAMPING) * h;
        sp[i] += sp[i + 1] * h;
    }
}
