package net.astraclient.visuals.module;

import com.mojang.blaze3d.vertex.PoseStack;
import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.render.SkinModel;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.texture.OverlayTexture;
import org.jspecify.annotations.Nullable;

/**
 * 3D model skins: your player is drawn as one of Astra's own 3D figures instead of the Minecraft
 * player model – in third person, in inventories and as your first-person arm. Client-side only:
 * other players still see your normal skin. Models are baked once and cached.
 */
public final class ModelSkins extends Module {
    public static final String[] IDS = {"astronaut", "robot", "golem", "ghost"};
    public static final String[] NAMES = {"Astronaut", "Roboter Bolt", "Kristallgolem", "Geist"};
    public static final String[] DESCRIPTIONS = {
        "Raumanzug mit goldenem Visier, Rucksack und Funkantenne.",
        "Kantiger Roboter mit leuchtendem Visier, Kern und wippender Antenne.",
        "Massiger Steingolem mit violett glühenden Kristallen.",
        "Freundlicher Geist, der über dem Boden schwebt.",
    };

    public final Setting.Choice skin = add(new Setting.Choice("skin", "Figur", 0, NAMES));
    private final Setting.Toggle hand = add(new Setting.Toggle("hand", "Auch als Arm in der Ich-Perspektive", true));
    private final SkinModel[] models = new SkinModel[IDS.length];

    public ModelSkins() {
        super("model_skins", "3D-Skins", "Spiele als eigene 3D-Figur – Astronaut, Roboter, Kristallgolem oder Geist. Nur für dich sichtbar.", Category.PLAYER, false);
    }

    public SkinModel model(int index) {
        if (models[index] == null) {
            models[index] = SkinModel.load(IDS[index]);
        }
        return models[index];
    }

    /** True when this render state is the local player and a 3D skin is active. */
    public boolean replaces(Object state) {
        Minecraft mc = Minecraft.getInstance();
        return enabled && state instanceof AvatarRenderState a && mc.player != null && a.id == mc.player.getId();
    }

    /** Draws the 3D skin instead of the player model; false when vanilla should draw. */
    public boolean submit(SubmitNodeCollector c, Object state, PoseStack pose, int light, int overlay, int tint, int outline) {
        if (!replaces(state)) {
            return false;
        }
        AvatarRenderState s = (AvatarRenderState) state;
        SkinModel m = model(skin.index);
        c.submitModel(m, s, pose, RenderTypes.entityCutoutNoCull(m.texture), light, overlay, tint, null, outline, null);
        c.submitModel(m, s, pose, RenderTypes.eyes(m.glow), light, overlay, -1, null, 0, null);
        return true;
    }

    /** First-person arm; false when vanilla should draw its own. */
    public boolean renderHand(PoseStack pose, SubmitNodeCollector c, int light, boolean right) {
        if (!enabled || !hand.value) {
            return false;
        }
        SkinModel m = model(skin.index);
        @Nullable ModelPart arm = m.arm(right);
        if (arm == null) {
            return false;
        }
        arm.resetPose();
        arm.zRot += right ? 0.1f : -0.1f;
        c.submitModelPart(arm, pose, RenderTypes.entityTranslucent(m.texture), light, OverlayTexture.NO_OVERLAY, null);
        c.submitModelPart(arm, pose, RenderTypes.eyes(m.glow), light, OverlayTexture.NO_OVERLAY, null);
        return true;
    }
}
