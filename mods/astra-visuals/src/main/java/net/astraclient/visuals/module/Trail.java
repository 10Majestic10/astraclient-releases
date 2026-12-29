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
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.util.RandomSource;
import net.minecraft.util.Util;
import net.minecraft.world.phys.Vec3;
import org.joml.Matrix4f;

/**
 * A glowing ribbon follows you, built from your last positions (one per tick) and the
 * interpolated current one: camera-facing, tapering, fading towards the tail, with its texture
 * (textures/fx/trail.png) flowing along it. Optional four-pointed sparkles drift off the path.
 * Not Minecraft particles; fixed arrays, one batch per texture.
 */
public final class Trail extends Module {
    private static final int HISTORY = 41, SPARKS = 64;

    private final Setting.Choice style = add(new Setting.Choice("style", "Stil", 0, "Band + Sterne", "Band", "Sterne"));
    private final Setting.Colour colour = add(new Setting.Colour("colour", "Farbe", Palette.SWATCHES[2]));
    private final Setting.Slider length = add(new Setting.Slider("length", "Länge", 0.3f, 2f, 0.1f, 1f, "%.1f s", 1f));
    private final Setting.Slider width = add(new Setting.Slider("width", "Breite", 0.1f, 1f, 0.05f, 0.5f, "%.2f Blöcke", 1f));
    private final Setting.Slider height = add(new Setting.Slider("height", "Höhe", 0f, 1.8f, 0.1f, 0.9f, "%.1f Blöcke", 1f));
    private final Setting.Toggle firstPerson = add(new Setting.Toggle("first_person", "Auch in der Ich-Perspektive", false));

    private final double[] hx = new double[HISTORY], hy = new double[HISTORY], hz = new double[HISTORY];
    private int head, filled;
    private final double[] sx = new double[SPARKS], sy = new double[SPARKS], sz = new double[SPARKS];
    private final float[] svx = new float[SPARKS], svy = new float[SPARKS], svz = new float[SPARKS], spin = new float[SPARKS];
    private final int[] sAge = new int[SPARKS], sLife = new int[SPARKS];
    private int sNext;
    private final RandomSource random = RandomSource.create();
    private ClientLevel level;
    // Per-frame scratch for the ribbon points (camera-relative).
    private final float[] rx = new float[HISTORY + 1], ry = new float[HISTORY + 1], rz = new float[HISTORY + 1];

    public Trail() {
        super("trail", "Partikelspur", "Ein leuchtendes Band mit Funkelsternen folgt dir, wenn du dich bewegst.", Category.PLAYER, false);
    }

    @Override
    public void tick(Minecraft mc) {
        LocalPlayer p = mc.player;
        double x = p.getX(), y = p.getY() + height.value, z = p.getZ();
        if (mc.level != level || (filled > 0 && dist2(x, y, z, hx[head], hy[head], hz[head]) > 16)) {
            level = mc.level; // world change or teleport: start a fresh trail
            filled = 0;
            java.util.Arrays.fill(sLife, 0);
        }
        head = (head + 1) % HISTORY;
        hx[head] = x; hy[head] = y; hz[head] = z;
        filled = Math.min(filled + 1, HISTORY);

        for (int i = 0; i < SPARKS; i++) {
            if (sLife[i] > 0 && ++sAge[i] < sLife[i]) {
                sx[i] += svx[i]; sy[i] += svy[i]; sz[i] += svz[i];
                svx[i] *= 0.92f; svy[i] = svy[i] * 0.92f - 0.002f; svz[i] *= 0.92f;
            } else {
                sLife[i] = 0;
            }
        }
        double moved = dist2(p.getX(), p.getY(), p.getZ(), p.xo, p.yo, p.zo);
        if (style.index != 1 && moved > 0.0025) {
            for (int n = 0; n < 2; n++) {
                spark(x, y, z);
            }
        }
    }

    private void spark(double x, double y, double z) {
        int i = sNext;
        sNext = (sNext + 1) % SPARKS;
        float w = width.value + 0.3f;
        sx[i] = x + (random.nextFloat() - 0.5f) * w * 2;
        sy[i] = y + (random.nextFloat() - 0.5f) * w * 2;
        sz[i] = z + (random.nextFloat() - 0.5f) * w * 2;
        svx[i] = (random.nextFloat() - 0.5f) * 0.03f;
        svy[i] = random.nextFloat() * 0.02f;
        svz[i] = (random.nextFloat() - 0.5f) * 0.03f;
        spin[i] = (random.nextFloat() - 0.5f) * 4f;
        sAge[i] = 0;
        sLife[i] = 14 + random.nextInt(14);
    }

    public void render(WorldRenderContext ctx) {
        Minecraft mc = Minecraft.getInstance();
        LocalPlayer p = mc.player;
        if (!enabled || p == null || filled < 2 || p.isSpectator() || p.isInvisible()
            || (!firstPerson.value && mc.options.getCameraType().isFirstPerson())) {
            return;
        }
        float partial = mc.getDeltaTracker().getGameTimeDeltaPartialTick(false);
        Vec3 cam = ctx.worldState().cameraRenderState.pos;
        Matrix4f m = ctx.matrices().last().pose();
        Glow.cameraAxes(ctx.worldState().cameraRenderState.orientation);
        int rgb = colour.value;
        if (style.index != 2) {
            ribbon(ctx.consumers().getBuffer(Glow.TRAIL), m, p, cam, partial, rgb);
        }
        if (style.index != 1) {
            VertexConsumer vc = null;
            float time = (Util.getMillis() % 3_600_000L) / 1000f;
            int spark = Palette.mix(0xFF000000 | rgb, 0xFFFFFFFF, 0.35f);
            for (int i = 0; i < SPARKS; i++) {
                if (sLife[i] == 0) {
                    continue;
                }
                if (vc == null) {
                    vc = ctx.consumers().getBuffer(Glow.SPARKLE);
                }
                float t = (sAge[i] + partial) / sLife[i];
                float a = t < 0.2f ? t / 0.2f : 1 - (t - 0.2f) / 0.8f;
                float s = 0.12f * (1 - t * 0.5f) * (0.6f + width.value);
                Glow.billboard(vc, m, (float) (sx[i] + svx[i] * partial - cam.x), (float) (sy[i] + svy[i] * partial - cam.y),
                    (float) (sz[i] + svz[i] * partial - cam.z), s, time * spin[i] + i, Glow.argb(spark, a));
            }
        }
    }

    /** Camera-facing strip through the newest {@code length} seconds of positions, head first. */
    private void ribbon(VertexConsumer vc, Matrix4f m, LocalPlayer p, Vec3 cam, float partial, int rgb) {
        int points = Math.min(filled - 1, Math.round(length.value * 20));
        // Point 0 is the interpolated position this frame (between the last two ticks), then the
        // recorded history from the previous tick backwards.
        rx[0] = (float) (p.xo + (p.getX() - p.xo) * partial - cam.x);
        ry[0] = (float) (p.yo + (p.getY() - p.yo) * partial + height.value - cam.y);
        rz[0] = (float) (p.zo + (p.getZ() - p.zo) * partial - cam.z);
        for (int k = 1; k <= points; k++) {
            int h = Math.floorMod(head - k, HISTORY);
            rx[k] = (float) (hx[h] - cam.x); ry[k] = (float) (hy[h] - cam.y); rz[k] = (float) (hz[h] - cam.z);
        }
        float half = width.value / 2, flow = (Util.getMillis() % 100_000L) / 1000f * 1.5f;
        float pSideX = 0, pSideY = 0, pSideZ = 0, pu = 0, arc = 0;
        boolean hasPrev = false;
        float plx = 0, ply = 0, plz = 0, prx = 0, pry = 0, prz = 0, pa = 0;
        for (int k = 0; k <= points; k++) {
            int a0 = Math.max(0, k - 1), a1 = Math.min(points, k + 1);
            float tx = rx[a0] - rx[a1], ty = ry[a0] - ry[a1], tz = rz[a0] - rz[a1];
            // side = tangent × (point → camera), so the strip always faces the camera
            float cx = -rx[k], cy = -ry[k], cz = -rz[k];
            float sx = ty * cz - tz * cy, sy = tz * cx - tx * cz, sz = tx * cy - ty * cx;
            float len = (float) Math.sqrt(sx * sx + sy * sy + sz * sz);
            if (len > 1e-5f) {
                sx /= len; sy /= len; sz /= len;
                pSideX = sx; pSideY = sy; pSideZ = sz;
            } else {
                sx = pSideX; sy = pSideY; sz = pSideZ; // standing still: keep the last direction
            }
            if (k > 0) {
                arc += (float) Math.sqrt(sq(rx[k] - rx[k - 1]) + sq(ry[k] - ry[k - 1]) + sq(rz[k] - rz[k - 1]));
            }
            float f = 1 - k / (float) points; // 1 at the head, 0 at the tail
            float w = half * (0.35f + 0.65f * f);
            float alpha = f * (0.4f + 0.6f * f);
            float u = arc / (width.value * 4) - flow;
            float lx = rx[k] + sx * w, ly = ry[k] + sy * w, lz = rz[k] + sz * w;
            float qx = rx[k] - sx * w, qy = ry[k] - sy * w, qz = rz[k] - sz * w;
            if (hasPrev && (pSideX != 0 || pSideY != 0 || pSideZ != 0)) {
                vc.addVertex(m, plx, ply, plz).setUv(pu, 0).setColor(Glow.argb(rgb, pa));
                vc.addVertex(m, prx, pry, prz).setUv(pu, 1).setColor(Glow.argb(rgb, pa));
                vc.addVertex(m, qx, qy, qz).setUv(u, 1).setColor(Glow.argb(rgb, alpha));
                vc.addVertex(m, lx, ly, lz).setUv(u, 0).setColor(Glow.argb(rgb, alpha));
            }
            hasPrev = true;
            plx = lx; ply = ly; plz = lz; prx = qx; pry = qy; prz = qz; pu = u; pa = alpha;
        }
    }

    private static float sq(float v) {
        return v * v;
    }

    private static double dist2(double ax, double ay, double az, double bx, double by, double bz) {
        return (ax - bx) * (ax - bx) + (ay - by) * (ay - by) + (az - bz) * (az - bz);
    }
}
