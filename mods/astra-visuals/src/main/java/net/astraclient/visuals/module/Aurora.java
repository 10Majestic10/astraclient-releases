package net.astraclient.visuals.module;

import com.mojang.blaze3d.vertex.VertexConsumer;
import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.render.Glow;
import net.fabricmc.fabric.api.client.rendering.v1.world.WorldRenderContext;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.state.SkyRenderState;
import net.minecraft.util.Util;
import net.minecraft.world.level.dimension.DimensionType;
import org.joml.Matrix4f;

/**
 * Northern lights as a soft veil over the night sky (like the reference: a wide teal-green glow
 * with a dark band above the horizon, slow cloudy movement and faint rays, no hard shapes). A
 * camera-centred sky dome band, textured twice with {@code textures/fx/aurora.png} drifting in
 * opposite directions; the band's shape (horizon fade, zenith fade, bright patches that wander
 * around the sky) is vertex alpha. Every function of longitude is periodic, so there is no seam.
 * 64 × 10 quads per layer, trig tables precomputed: a few hundred sines per frame.
 */
public final class Aurora extends Module {
    private static final int LON = 64, LAT = 10;
    /** Elevation of the rows (degrees above the horizon): dense near the bottom where it changes fastest. */
    private static final float[] ELEVATION = {2, 5, 9, 14, 20, 28, 38, 50, 63, 76, 88};
    private static final float[] COS_LON = new float[LON + 1], SIN_LON = new float[LON + 1];
    private static final float[] COS_EL = new float[LAT + 1], SIN_EL = new float[LAT + 1], PROFILE = new float[LAT + 1];
    /** Lower and upper colour per palette. */
    private static final int[][] PALETTES = {
        {0x43E39A, 0x2BBFB0}, // Polar: emerald into teal (like the reference)
        {0x34D399, 0x8B5CF6}, // Astra: green into violet
        {0xA78BFA, 0xF0ABFC}, // Nebula: violet into pink
        {0x60A5FA, 0x8B5CF6}, // Eis: blue into violet
    };

    static {
        for (int i = 0; i <= LON; i++) {
            double a = i * 2 * Math.PI / LON;
            COS_LON[i] = (float) Math.cos(a);
            SIN_LON[i] = (float) Math.sin(a);
        }
        for (int j = 0; j <= LAT; j++) {
            double e = Math.toRadians(ELEVATION[j]);
            COS_EL[j] = (float) Math.cos(e);
            SIN_EL[j] = (float) Math.sin(e);
            // Dark just above the horizon, brightest at 15–35°, gone at the zenith (where the
            // dome's columns meet the rays would converge into a star).
            float el = ELEVATION[j];
            PROFILE[j] = smoothstep(3, 16, el) * (1 - 0.55f * smoothstep(30, 62, el)) * (1 - smoothstep(55, 88, el));
        }
    }

    private final Setting.Choice palette = add(new Setting.Choice("palette", "Farben", 0, "Polar", "Astra", "Nebula", "Eis"));
    private final Setting.Slider intensity = add(new Setting.Slider("intensity", "Helligkeit", 0.2f, 1f, 0.05f, 0.8f, "%.0f %%", 100f));
    private final Setting.Slider rays = add(new Setting.Slider("rays", "Strahlen", 0f, 1f, 0.05f, 0.5f, "%.0f %%", 100f));
    private final Setting.Slider speed = add(new Setting.Slider("speed", "Bewegung", 0f, 2f, 0.1f, 1f, "%.1fx", 1f));
    private final Setting.Toggle daytime = add(new Setting.Toggle("day", "Auch tagsüber", false));
    private final float[] lonBright = new float[LON + 1];

    public Aurora() {
        super("aurora", "Polarlicht", "Weicher grüner Schleier über den ganzen Nachthimmel mit langsam wandernden Leuchtwolken und feinen Strahlen.", Category.WORLD, false);
    }

    public void render(WorldRenderContext ctx) {
        if (!enabled) {
            return;
        }
        SkyRenderState sky = ctx.worldState().skyRenderState;
        if (sky.skybox != DimensionType.Skybox.OVERWORLD) {
            return;
        }
        float night = daytime.value ? 1f : Math.min(1f, sky.starBrightness * 2.2f);
        float strength = night * sky.rainBrightness * intensity.value;
        if (strength < 0.01f) {
            return;
        }
        // Smooth wall-clock time (game ticks would step at 20 Hz).
        float t = (float) ((Util.getMillis() % 3_600_000L) / 1000.0) * speed.value;
        float radius = Minecraft.getInstance().gameRenderer.getDepthFar() * 0.8f;
        for (int i = 0; i <= LON; i++) {
            // Bright patches drifting around the sky; integer frequencies keep 0° and 360° equal.
            float a = i * (float) (2 * Math.PI / LON);
            float w = 0.55f * sin(2 * a + t * 0.031f) + 0.3f * sin(3 * a - t * 0.047f + 1.3f) + 0.15f * sin(7 * a + t * 0.09f + 4f);
            lonBright[i] = 0.45f + 0.55f * (0.5f + 0.5f * w);
        }
        int[] colours = PALETTES[palette.index];
        Matrix4f m = ctx.matrices().last().pose();
        VertexConsumer vc = ctx.consumers().getBuffer(Glow.AURORA);
        // Base veil: broad, slow. Ray layer: finer texture repeat, drifting the other way.
        layer(vc, m, radius, colours, strength * 0.7f, 2f, t * 0.0035f, 0.9f, t * 0.002f);
        if (rays.value > 0) {
            layer(vc, m, radius, colours, strength * 0.35f * rays.value, 5f, -t * 0.006f, 1.6f, 0.37f);
        }
    }

    private void layer(VertexConsumer vc, Matrix4f m, float r, int[] colours, float alpha, float uRepeat, float uShift, float vRepeat, float vShift) {
        for (int j = 0; j < LAT; j++) {
            float y0 = SIN_EL[j] * r, y1 = SIN_EL[j + 1] * r, h0 = COS_EL[j] * r, h1 = COS_EL[j + 1] * r;
            float v0 = vShift + vRepeat * j / LAT, v1 = vShift + vRepeat * (j + 1) / LAT;
            float p0 = PROFILE[j] * alpha, p1 = PROFILE[j + 1] * alpha;
            int c0 = mix(colours[0], colours[1], j / (float) LAT), c1 = mix(colours[0], colours[1], (j + 1) / (float) LAT);
            for (int i = 0; i < LON; i++) {
                float ua = uShift + uRepeat * i / LON, ub = uShift + uRepeat * (i + 1) / LON;
                float ba = lonBright[i], bb = lonBright[i + 1];
                vc.addVertex(m, COS_LON[i] * h0, y0, SIN_LON[i] * h0).setUv(ua, v0).setColor(Glow.argb(c0, p0 * ba));
                vc.addVertex(m, COS_LON[i + 1] * h0, y0, SIN_LON[i + 1] * h0).setUv(ub, v0).setColor(Glow.argb(c0, p0 * bb));
                vc.addVertex(m, COS_LON[i + 1] * h1, y1, SIN_LON[i + 1] * h1).setUv(ub, v1).setColor(Glow.argb(c1, p1 * bb));
                vc.addVertex(m, COS_LON[i] * h1, y1, SIN_LON[i] * h1).setUv(ua, v1).setColor(Glow.argb(c1, p1 * ba));
            }
        }
    }

    private static int mix(int a, int b, float t) {
        int r = Math.round(((a >> 16) & 255) * (1 - t) + ((b >> 16) & 255) * t);
        int g = Math.round(((a >> 8) & 255) * (1 - t) + ((b >> 8) & 255) * t);
        int bl = Math.round((a & 255) * (1 - t) + (b & 255) * t);
        return r << 16 | g << 8 | bl;
    }

    private static float smoothstep(float e0, float e1, float x) {
        float t = Math.max(0, Math.min(1, (x - e0) / (e1 - e0)));
        return t * t * (3 - 2 * t);
    }

    private static float sin(float v) {
        return (float) Math.sin(v);
    }
}
