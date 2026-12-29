package net.astraclient.visuals.module;

import com.mojang.blaze3d.vertex.VertexConsumer;
import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.gui.Palette;
import net.astraclient.visuals.render.Glow;
import net.fabricmc.fabric.api.client.rendering.v1.world.WorldRenderContext;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.core.BlockPos;
import net.minecraft.util.RandomSource;
import net.minecraft.util.Util;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.phys.Vec3;
import org.joml.Matrix4f;

/**
 * A swarm of glowing fireflies of our own (not Minecraft particles): each one wanders on a smooth,
 * curving path above the ground, blinks in its own rhythm and fades in and out. Simulated per tick
 * in flat arrays (no allocations), drawn per frame as interpolated glow sprites in one batch.
 */
public final class Fireflies extends Module {
    private static final int MAX = 300;

    private final Setting.Slider amount = add(new Setting.Slider("amount", "Anzahl", 10f, 300f, 10f, 90f, "%.0f", 1f));
    private final Setting.Slider radius = add(new Setting.Slider("radius", "Umkreis", 6f, 32f, 1f, 16f, "%.0f Blöcke", 1f));
    private final Setting.Slider size = add(new Setting.Slider("size", "Größe", 0.5f, 2f, 0.1f, 1f, "%.1fx", 1f));
    private final Setting.Colour colour = add(new Setting.Colour("colour", "Farbe", Palette.SWATCHES[7]));
    private final Setting.Toggle onlyNight = add(new Setting.Toggle("night", "Nur nachts", true));

    private final RandomSource random = RandomSource.create();
    private final double[] x = new double[MAX], y = new double[MAX], z = new double[MAX];
    private final double[] px = new double[MAX], py = new double[MAX], pz = new double[MAX];
    private final float[] vx = new float[MAX], vy = new float[MAX], vz = new float[MAX];
    private final float[] home = new float[MAX], phase = new float[MAX], rate = new float[MAX];
    private final int[] age = new int[MAX], life = new int[MAX];
    private int count;
    private ClientLevel level;
    /** Player position last tick and its smoothed velocity (blocks/tick): the swarm drifts along. */
    private double lastX, lastZ;
    private float followX, followZ;
    private final BlockPos.MutableBlockPos pos = new BlockPos.MutableBlockPos();

    public Fireflies() {
        super("fireflies", "Glühwürmchen", "Ein Schwarm leuchtender Glühwürmchen schwirrt um dich herum – jedes blinkt in seinem eigenen Rhythmus.", Category.WORLD, false);
    }

    @Override
    public void tick(Minecraft mc) {
        if (mc.level != level) {
            level = mc.level;
            count = 0; // new world or dimension: old swarm is meaningless
        }
        if (level == null || mc.player == null || !enabled) {
            count = 0;
            return;
        }
        double cx = mc.player.getX(), cy = mc.player.getY(), cz = mc.player.getZ();
        float r = radius.value;
        // Smoothed player velocity; teleports (> 4 blocks) do not count as movement.
        float mx = (float) (cx - lastX), mz = (float) (cz - lastZ);
        if (mx * mx + mz * mz > 16) {
            mx = mz = 0;
        }
        followX += (mx - followX) * 0.15f;
        followZ += (mz - followZ) * 0.15f;
        lastX = cx;
        lastZ = cz;
        for (int i = 0; i < count; i++) {
            if (++age[i] > life[i] || sq(x[i] - cx) + sq(z[i] - cz) > sq(r * 1.6) || Math.abs(y[i] - cy) > 24) {
                remove(i--);
                continue;
            }
            move(i, cx, cy, cz, r);
        }
        boolean active = level.dimensionType().hasSkyLight() && (!onlyNight.value || isNight());
        // New ones appear a little ahead when walking, so the swarm seems to come along.
        double ax = cx + followX * 25, az = cz + followZ * 25;
        for (int tries = 0; active && count < Math.min(MAX, (int) amount.value) && tries < 6; tries++) {
            spawn(ax, cy, az, r);
        }
    }

    private boolean isNight() {
        long t = level.getDayTime() % 24000L;
        return t > 12600 && t < 23400;
    }

    /**
     * Wander: small random steering, a pull back to its hover height, damping, bounce off blocks.
     * Follow: a soft pull towards the player that only grows outside the inner circle, plus a gentle
     * share of the player's own movement – so they drift along without snapping or trailing in a line.
     */
    private void move(int i, double cx, double cy, double cz, float r) {
        px[i] = x[i]; py[i] = y[i]; pz[i] = z[i];
        float dx = (float) (cx - x[i]), dz = (float) (cz - z[i]);
        float dist = (float) Math.sqrt(dx * dx + dz * dz), inner = r * 0.55f;
        float pull = dist > inner ? Math.min(1f, (dist - inner) / r) * 0.006f / dist : 0;
        vx[i] = (vx[i] + (random.nextFloat() - 0.5f) * 0.014f + dx * pull + (followX - vx[i]) * 0.035f) * 0.96f;
        vz[i] = (vz[i] + (random.nextFloat() - 0.5f) * 0.014f + dz * pull + (followZ - vz[i]) * 0.035f) * 0.96f;
        if (Math.abs(home[i] - (float) cy) > 5) { // keep hovering at the player's level on hills
            home[i] += ((float) cy + 1.5f - home[i]) * 0.01f;
        }
        vy[i] = (vy[i] + (random.nextFloat() - 0.5f) * 0.008f + (home[i] - (float) y[i]) * 0.0015f) * 0.94f;
        // Speed cap: calm when you stand, enough to keep up (smoothly) when you walk or sprint.
        float cap = 0.08f + 0.9f * (float) Math.sqrt(followX * followX + followZ * followZ);
        float speed = vx[i] * vx[i] + vy[i] * vy[i] + vz[i] * vz[i];
        if (speed > cap * cap) {
            float k = cap / (float) Math.sqrt(speed);
            vx[i] *= k; vy[i] *= k; vz[i] *= k;
        }
        double nx = x[i] + vx[i], ny = y[i] + vy[i], nz = z[i] + vz[i];
        if (level.getBlockState(pos.set(nx, ny, nz)).isAir()) {
            x[i] = nx; y[i] = ny; z[i] = nz;
        } else {
            vx[i] *= -0.6f; vy[i] = Math.abs(vy[i]) * 0.6f + 0.01f; vz[i] *= -0.6f;
        }
    }

    private void spawn(double cx, double cy, double cz, float r) {
        double d = Math.sqrt(random.nextDouble()) * r, a = random.nextDouble() * Math.PI * 2;
        double sx = cx + Math.cos(a) * d, sz = cz + Math.sin(a) * d;
        int ground = level.getHeight(Heightmap.Types.MOTION_BLOCKING, (int) Math.floor(sx), (int) Math.floor(sz));
        double sy = ground + 0.4 + random.nextDouble() * 2.6;
        if (Math.abs(sy - cy) > 16 || !level.getBlockState(pos.set(sx, sy, sz)).isAir()) {
            return;
        }
        int i = count++;
        x[i] = px[i] = sx; y[i] = py[i] = sy; z[i] = pz[i] = sz;
        vx[i] = vy[i] = vz[i] = 0;
        home[i] = (float) sy;
        phase[i] = random.nextFloat() * 6.283f;
        rate[i] = 1.2f + random.nextFloat() * 1.8f;
        age[i] = 0;
        life[i] = 200 + random.nextInt(400);
    }

    /** Swap-remove: order does not matter. */
    private void remove(int i) {
        int last = --count;
        x[i] = x[last]; y[i] = y[last]; z[i] = z[last];
        px[i] = px[last]; py[i] = py[last]; pz[i] = pz[last];
        vx[i] = vx[last]; vy[i] = vy[last]; vz[i] = vz[last];
        home[i] = home[last]; phase[i] = phase[last]; rate[i] = rate[last];
        age[i] = age[last]; life[i] = life[last];
    }

    public void render(WorldRenderContext ctx) {
        if (!enabled || count == 0) {
            return;
        }
        float partial = Minecraft.getInstance().getDeltaTracker().getGameTimeDeltaPartialTick(false);
        float time = (Util.getMillis() % 3_600_000L) / 1000f;
        Vec3 cam = ctx.worldState().cameraRenderState.pos;
        Glow.cameraAxes(ctx.worldState().cameraRenderState.orientation);
        Matrix4f m = ctx.matrices().last().pose();
        VertexConsumer vc = ctx.consumers().getBuffer(Glow.FIREFLY);
        float far = radius.value * 1.25f;
        for (int i = 0; i < count; i++) {
            float fx = (float) (px[i] + (x[i] - px[i]) * partial - cam.x);
            float fy = (float) (py[i] + (y[i] - py[i]) * partial - cam.y);
            float fz = (float) (pz[i] + (z[i] - pz[i]) * partial - cam.z);
            float t = age[i] + partial;
            float fade = Math.min(1f, Math.min(t / 30f, (life[i] - t) / 30f));
            float dist = (float) Math.sqrt(fx * fx + fy * fy + fz * fz);
            fade *= Math.min(1f, (far - dist) / 4f);
            if (fade <= 0) {
                continue;
            }
            // Blink: mostly dim, brief bright flashes.
            float wave = 0.5f + 0.5f * (float) Math.sin(time * rate[i] + phase[i]);
            float blink = 0.35f + 0.65f * wave * wave * wave;
            float s = 0.17f * size.value * (0.8f + 0.5f * blink);
            Glow.billboard(vc, m, fx, fy, fz, s, 0, Glow.argb(colour.value, fade * blink));
        }
    }

    private static double sq(double v) {
        return v * v;
    }
}
