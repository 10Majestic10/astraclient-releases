package net.astraclient.visuals.module;

import com.mojang.blaze3d.vertex.VertexConsumer;
import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.gui.Palette;
import net.astraclient.visuals.render.Glow;
import net.fabricmc.fabric.api.client.rendering.v1.world.WorldRenderContext;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.phys.Vec3;
import org.joml.Matrix4f;

/** A glowing Astra sigil spreads on the ground where you jump (textures/fx/sigil.png). Fixed pool of 8: no allocations. */
public final class JumpCircles extends Module {
    private static final int POOL = 8;

    private final Setting.Colour colour = add(new Setting.Colour("colour", "Farbe", Palette.SWATCHES[0]));
    private final Setting.Slider size = add(new Setting.Slider("size", "Größe", 0.5f, 3f, 0.1f, 1.4f, "%.1f Blöcke", 1f));
    private final Setting.Slider duration = add(new Setting.Slider("duration", "Dauer", 0.3f, 2f, 0.1f, 0.8f, "%.1f s", 1f));

    private final double[] x = new double[POOL], y = new double[POOL], z = new double[POOL];
    private final long[] start = new long[POOL];
    private int next;
    private boolean wasOnGround = true;

    public JumpCircles() {
        super("jump_circles", "Sprungkreise", "Ein leuchtendes Astra-Sigil breitet sich am Boden aus, wenn du springst.", Category.PLAYER, false);
    }

    @Override
    public void tick(Minecraft mc) {
        LocalPlayer p = mc.player;
        if (p == null) {
            return;
        }
        boolean ground = p.onGround();
        if (wasOnGround && !ground && p.getDeltaMovement().y > 0.2) {
            x[next] = p.getX();
            y[next] = p.yo + 0.02;
            z[next] = p.getZ();
            start[next] = System.nanoTime();
            next = (next + 1) % POOL;
        }
        wasOnGround = ground;
    }

    public void render(WorldRenderContext ctx) {
        if (!enabled) {
            return;
        }
        long now = System.nanoTime();
        float life = duration.value * 1e9f;
        Vec3 cam = ctx.worldState().cameraRenderState.pos;
        VertexConsumer vc = null;
        Matrix4f m = ctx.matrices().last().pose();
        int rgb = colour.value & 0xFFFFFF;
        for (int i = 0; i < POOL; i++) {
            if (start[i] == 0) {
                continue;
            }
            float t = (now - start[i]) / life;
            if (t >= 1) {
                start[i] = 0;
                continue;
            }
            if (vc == null) {
                vc = ctx.consumers().getBuffer(Glow.SIGIL);
            }
            float ease = 1 - (1 - t) * (1 - t) * (1 - t);
            float r = size.value * (0.3f + 0.7f * ease);
            float a = (t < 0.1f ? t / 0.1f : 1 - (t - 0.1f) / 0.9f) * 0.95f;
            float turn = t * 1.2f + i; // slow spin while it spreads
            float c = (float) Math.cos(turn) * r, n = (float) Math.sin(turn) * r;
            float cx = (float) (x[i] - cam.x), cy = (float) (y[i] - cam.y), cz = (float) (z[i] - cam.z);
            int col = Glow.argb(rgb, a);
            vc.addVertex(m, cx - c + n, cy, cz - n - c).setUv(0, 0).setColor(col);
            vc.addVertex(m, cx - c - n, cy, cz - n + c).setUv(0, 1).setColor(col);
            vc.addVertex(m, cx + c - n, cy, cz + n + c).setUv(1, 1).setColor(col);
            vc.addVertex(m, cx + c + n, cy, cz + n - c).setUv(1, 0).setColor(col);
        }
    }
}
