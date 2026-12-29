package net.astraclient.visuals.module;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.gui.Palette;
import net.fabricmc.fabric.api.client.rendering.v1.world.WorldRenderContext;
import net.minecraft.client.renderer.ShapeRenderer;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.state.BlockOutlineRenderState;
import net.minecraft.core.BlockPos;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import org.joml.Matrix4f;

/** The outline of the block you look at, in your colour and thickness, optionally filled. */
public final class BlockOutline extends Module {
    private final Setting.Colour colour = add(new Setting.Colour("colour", "Farbe", Palette.SWATCHES[8]));
    private final Setting.Slider width = add(new Setting.Slider("width", "Linienstärke", 1f, 6f, 0.5f, 2.5f, "%.1f", 1f));
    private final Setting.Slider opacity = add(new Setting.Slider("opacity", "Deckkraft", 0.2f, 1f, 0.05f, 0.9f, "%.0f %%", 100f));
    private final Setting.Slider fill = add(new Setting.Slider("fill", "Füllung", 0f, 0.5f, 0.05f, 0.1f, "%.0f %%", 100f));

    public BlockOutline() {
        super("outline", "Blockrahmen", "Klarer Rahmen um den anvisierten Block – Farbe, Stärke und Füllung frei wählbar.", Category.WORLD, false);
    }

    /** @return false when this module drew the outline (vanilla must not). */
    public boolean render(WorldRenderContext ctx, BlockOutlineRenderState state) {
        if (!enabled) {
            return true;
        }
        Vec3 cam = ctx.worldState().cameraRenderState.pos;
        BlockPos p = state.pos();
        double ox = p.getX() - cam.x, oy = p.getY() - cam.y, oz = p.getZ() - cam.z;
        PoseStack pose = ctx.matrices();
        int rgb = colour.value & 0xFFFFFF;
        if (fill.value > 0.01f) {
            VertexConsumer quads = ctx.consumers().getBuffer(RenderTypes.debugQuads());
            int c = (int) (fill.value * 255) << 24 | rgb;
            Matrix4f m = pose.last().pose();
            for (AABB box : state.shape().toAabbs()) {
                box(quads, m, box.inflate(0.002).move(ox, oy, oz), c);
            }
        }
        VertexConsumer lines = ctx.consumers().getBuffer(RenderTypes.lines());
        int line = (int) (opacity.value * 255) << 24 | rgb;
        ShapeRenderer.renderShape(pose, lines, state.shape(), ox, oy, oz, line, width.value);
        return false;
    }

    private static void box(VertexConsumer vc, Matrix4f m, AABB b, int c) {
        float x0 = (float) b.minX, y0 = (float) b.minY, z0 = (float) b.minZ;
        float x1 = (float) b.maxX, y1 = (float) b.maxY, z1 = (float) b.maxZ;
        face(vc, m, c, x0, y0, z0, x1, y0, z0, x1, y0, z1, x0, y0, z1);
        face(vc, m, c, x0, y1, z0, x0, y1, z1, x1, y1, z1, x1, y1, z0);
        face(vc, m, c, x0, y0, z0, x0, y1, z0, x1, y1, z0, x1, y0, z0);
        face(vc, m, c, x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1);
        face(vc, m, c, x0, y0, z0, x0, y0, z1, x0, y1, z1, x0, y1, z0);
        face(vc, m, c, x1, y0, z0, x1, y1, z0, x1, y1, z1, x1, y0, z1);
    }

    private static void face(VertexConsumer vc, Matrix4f m, int c, float... v) {
        for (int i = 0; i < 12; i += 3) {
            vc.addVertex(m, v[i], v[i + 1], v[i + 2]).setColor(c);
        }
    }
}
