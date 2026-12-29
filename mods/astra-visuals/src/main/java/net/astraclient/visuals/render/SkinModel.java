package net.astraclient.visuals.render;

import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import net.minecraft.client.model.EntityModel;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.geom.PartPose;
import net.minecraft.client.model.geom.builders.CubeListBuilder;
import net.minecraft.client.model.geom.builders.LayerDefinition;
import net.minecraft.client.model.geom.builders.MeshDefinition;
import net.minecraft.client.model.geom.builders.PartDefinition;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Mth;
import net.minecraft.world.entity.HumanoidArm;
import org.jspecify.annotations.Nullable;

/**
 * A 3D model skin that replaces the player model: built once from
 * {@code assets/astra_visuals/skins/<id>.json} (written by tools/skin_models.py) and animated
 * from the player's render state by the role of each part (head, arms, legs, antenna).
 */
public final class SkinModel extends EntityModel<AvatarRenderState> {
    private static final float DEG = Mth.DEG_TO_RAD;

    public final String id, name;
    public final Identifier texture, glow;
    private final boolean floats;
    private final List<ModelPart> heads = new ArrayList<>(), bodies = new ArrayList<>(), rightArms = new ArrayList<>(),
        leftArms = new ArrayList<>(), rightLegs = new ArrayList<>(), leftLegs = new ArrayList<>(), antennas = new ArrayList<>();

    private SkinModel(String id, JsonObject json, ModelPart root) {
        super(root);
        this.id = id;
        this.name = json.get("name").getAsString();
        this.floats = json.get("float").getAsBoolean();
        this.texture = Identifier.fromNamespaceAndPath("astra_visuals", "textures/skin/" + id + ".png");
        this.glow = Identifier.fromNamespaceAndPath("astra_visuals", "textures/skin/" + id + "_glow.png");
        collect(root, json.getAsJsonArray("parts"));
    }

    /** Reads and bakes a skin from the mod jar (once; the result is cached by the caller). */
    public static SkinModel load(String id) {
        String path = "/assets/astra_visuals/skins/" + id + ".json";
        try (InputStream in = SkinModel.class.getResourceAsStream(path)) {
            if (in == null) {
                throw new IllegalStateException("missing " + path);
            }
            JsonObject json = JsonParser.parseReader(new InputStreamReader(in, StandardCharsets.UTF_8)).getAsJsonObject();
            MeshDefinition mesh = new MeshDefinition();
            define(mesh.getRoot(), json.getAsJsonArray("parts"));
            JsonArray size = json.getAsJsonArray("texture");
            return new SkinModel(id, json, LayerDefinition.create(mesh, size.get(0).getAsInt(), size.get(1).getAsInt()).bakeRoot());
        } catch (IOException e) {
            throw new IllegalStateException("cannot read " + path, e);
        }
    }

    private static void define(PartDefinition parent, JsonArray parts) {
        for (JsonElement e : parts) {
            JsonObject p = e.getAsJsonObject();
            CubeListBuilder cubes = CubeListBuilder.create();
            for (JsonElement b : p.getAsJsonArray("boxes")) {
                JsonObject box = b.getAsJsonObject();
                float[] from = floats(box.getAsJsonArray("from")), size = floats(box.getAsJsonArray("size"));
                JsonArray uv = box.getAsJsonArray("uv");
                cubes.texOffs(uv.get(0).getAsInt(), uv.get(1).getAsInt()).addBox(from[0], from[1], from[2], size[0], size[1], size[2]);
            }
            float[] pivot = floats(p.getAsJsonArray("pivot")), rot = floats(p.getAsJsonArray("rotation"));
            PartDefinition child = parent.addOrReplaceChild(p.get("name").getAsString(), cubes,
                PartPose.offsetAndRotation(pivot[0], pivot[1], pivot[2], rot[0] * DEG, rot[1] * DEG, rot[2] * DEG));
            define(child, p.getAsJsonArray("children"));
        }
    }

    private void collect(ModelPart parent, JsonArray parts) {
        for (JsonElement e : parts) {
            JsonObject p = e.getAsJsonObject();
            ModelPart part = parent.getChild(p.get("name").getAsString());
            List<ModelPart> group = switch (p.get("role").getAsString()) {
                case "head" -> heads;
                case "body" -> bodies;
                case "right_arm" -> rightArms;
                case "left_arm" -> leftArms;
                case "right_leg" -> rightLegs;
                case "left_leg" -> leftLegs;
                case "antenna" -> antennas;
                default -> null;
            };
            if (group != null) {
                group.add(part);
            }
            collect(part, p.getAsJsonArray("children"));
        }
    }

    private static float[] floats(JsonArray a) {
        float[] f = new float[a.size()];
        for (int i = 0; i < f.length; i++) {
            f[i] = a.get(i).getAsFloat();
        }
        return f;
    }

    /** The arm drawn in first person, or null if this model has none. */
    public @Nullable ModelPart arm(boolean right) {
        List<ModelPart> arms = right ? rightArms : leftArms;
        return arms.isEmpty() ? null : arms.get(0);
    }

    @Override
    public void setupAnim(AvatarRenderState s) {
        super.setupAnim(s); // back to the rest pose
        float pos = s.walkAnimationPos, speed = s.walkAnimationSpeed, age = s.ageInTicks;
        float swing = Mth.cos(pos * 0.6662f), counter = Mth.cos(pos * 0.6662f + Mth.PI);
        for (ModelPart head : heads) {
            head.xRot += s.xRot * DEG;
            head.yRot += s.yRot * DEG;
        }
        float breathe = Mth.cos(age * 0.09f) * 0.05f + 0.05f, sway = Mth.sin(age * 0.067f) * 0.05f;
        for (ModelPart arm : rightArms) {
            arm.xRot += counter * speed + sway;
            arm.zRot += breathe;
        }
        for (ModelPart arm : leftArms) {
            arm.xRot += swing * speed - sway;
            arm.zRot -= breathe;
        }
        for (ModelPart leg : rightLegs) {
            leg.xRot += swing * 1.4f * speed;
        }
        for (ModelPart leg : leftLegs) {
            leg.xRot += counter * 1.4f * speed;
        }
        for (ModelPart a : antennas) {
            a.zRot += Mth.sin(age * 0.25f) * 0.18f + Mth.sin(pos * 0.6662f) * 0.3f * speed;
        }
        if (s.attackTime > 0) {
            float t = s.attackTime;
            for (ModelPart body : bodies) {
                body.yRot += Mth.sin(Mth.sqrt(t) * Mth.TWO_PI) * 0.2f;
            }
            for (ModelPart arm : s.attackArm == HumanoidArm.RIGHT ? rightArms : leftArms) {
                arm.xRot -= Mth.sin(t * Mth.PI) * 1.3f;
                arm.yRot += Mth.sin(t * Mth.PI) * -0.4f;
            }
        }
        if (s.isCrouching) {
            for (ModelPart body : bodies) {
                body.xRot += 0.4f;
            }
            for (ModelPart p : heads) {
                p.y += 3f;
            }
            for (ModelPart p : rightArms) {
                p.y += 3f;
                p.xRot += 0.4f;
            }
            for (ModelPart p : leftArms) {
                p.y += 3f;
                p.xRot += 0.4f;
            }
        }
        if (floats) {
            root.y += 4f + Mth.sin(age * 0.1f) * 1.2f; // hovers, no legs
            for (ModelPart body : bodies) {
                body.zRot += Mth.sin(age * 0.08f) * 0.06f;
                body.xRot += speed * 0.5f; // leans into the movement
            }
        }
    }
}
