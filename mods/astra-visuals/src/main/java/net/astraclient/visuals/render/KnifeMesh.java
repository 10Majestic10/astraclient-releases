package net.astraclient.visuals.render;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.texture.OverlayTexture;
import net.minecraft.resources.Identifier;

/**
 * A knife model converted from glTF by tools/knife_meshes.py: parts (the butterfly's handle A,
 * blade and handle B; one part for a karambit) with their hinge pivots, each a few batches of
 * textured triangles. Read once from the jar, then only vertices are emitted per frame.
 */
public final class KnifeMesh {
    /** Item model units (16 per block, model centre at 8,8,8), like the old cube knives. */
    public final float gripY;
    public final float[] pivotX, pivotY;
    private final Batch[][] parts;

    private record Batch(RenderType type, int colour, float[] data) {}

    private KnifeMesh(float gripY, float[] pivotX, float[] pivotY, Batch[][] parts) {
        this.gripY = gripY;
        this.pivotX = pivotX;
        this.pivotY = pivotY;
        this.parts = parts;
    }

    public int parts() {
        return parts.length;
    }

    public static KnifeMesh load(String id) {
        String path = "/assets/astra_visuals/knife/" + id + ".mesh";
        try (InputStream raw = KnifeMesh.class.getResourceAsStream(path)) {
            if (raw == null) {
                throw new IllegalStateException("missing knife mesh " + path);
            }
            DataInputStream in = new DataInputStream(new java.io.BufferedInputStream(raw));
            if (in.readInt() != 0x414D5348 || in.readInt() != 1) { // "AMSH", version 1
                throw new IllegalStateException("not a knife mesh: " + path);
            }
            float grip = in.readFloat();
            int count = in.readInt();
            float[] px = new float[count], py = new float[count];
            Batch[][] parts = new Batch[count][];
            for (int p = 0; p < count; p++) {
                px[p] = in.readFloat();
                py[p] = in.readFloat();
                parts[p] = new Batch[in.readInt()];
                for (int b = 0; b < parts[p].length; b++) {
                    Identifier texture = Identifier.parse(in.readUTF());
                    int colour = in.readInt(), vertices = in.readInt();
                    float[] data = new float[vertices * 8];
                    for (int i = 0; i < data.length; i++) {
                        float v = in.readFloat();
                        int field = i % 8;
                        // positions to blocks around the model centre, like an item model after its -0.5 shift
                        data[i] = field < 3 ? (v - 8) / 16 : v;
                    }
                    parts[p][b] = new Batch(RenderTypes.entityCutoutNoCull(texture), colour, data);
                }
            }
            return new KnifeMesh(grip, px, py, parts);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /** Queues one part with the current pose. */
    public void submit(SubmitNodeCollector collector, PoseStack pose, int part, int light) {
        for (Batch batch : parts[part]) {
            collector.submitCustomGeometry(pose, batch.type, (p, vc) -> emit(p, vc, batch, light));
        }
    }

    private static void emit(PoseStack.Pose pose, VertexConsumer vc, Batch batch, int light) {
        float[] d = batch.data;
        // The entity pipelines draw quads: each triangle becomes a quad with its last corner doubled.
        for (int i = 0; i < d.length; i += 24) {
            vertex(pose, vc, d, i, batch.colour, light);
            vertex(pose, vc, d, i + 8, batch.colour, light);
            vertex(pose, vc, d, i + 16, batch.colour, light);
            vertex(pose, vc, d, i + 16, batch.colour, light);
        }
    }

    private static void vertex(PoseStack.Pose pose, VertexConsumer vc, float[] d, int i, int colour, int light) {
        vc.addVertex(pose, d[i], d[i + 1], d[i + 2])
            .setColor(colour)
            .setUv(d[i + 3], d[i + 4])
            .setOverlay(OverlayTexture.NO_OVERLAY)
            .setLight(light)
            .setNormal(pose, d[i + 5], d[i + 6], d[i + 7]);
    }
}
