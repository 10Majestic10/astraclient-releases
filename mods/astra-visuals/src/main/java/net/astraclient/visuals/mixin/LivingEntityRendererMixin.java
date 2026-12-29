package net.astraclient.visuals.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.llamalad7.mixinextras.sugar.Local;
import com.mojang.blaze3d.vertex.PoseStack;
import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.model.Model;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.LivingEntityRenderer;
import net.minecraft.client.renderer.entity.state.LivingEntityRenderState;
import net.minecraft.client.renderer.feature.ModelFeatureRenderer;
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.texture.TextureAtlasSprite;
import org.jspecify.annotations.Nullable;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** 3D model skins: the local player's body model is swapped for the chosen 3D figure. */
@Mixin(LivingEntityRenderer.class)
abstract class LivingEntityRendererMixin {
    @WrapOperation(method = "submit", at = @At(value = "INVOKE",
        target = "Lnet/minecraft/client/renderer/SubmitNodeCollector;submitModel(Lnet/minecraft/client/model/Model;Ljava/lang/Object;Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/rendertype/RenderType;IIILnet/minecraft/client/renderer/texture/TextureAtlasSprite;ILnet/minecraft/client/renderer/feature/ModelFeatureRenderer$CrumblingOverlay;)V"))
    private void astraVisuals$modelSkin(SubmitNodeCollector collector, Model<?> model, Object state, PoseStack pose, RenderType type,
                                       int light, int overlay, int tint, @Nullable TextureAtlasSprite sprite, int outline,
                                       ModelFeatureRenderer.@Nullable CrumblingOverlay crumbling, Operation<Void> original) {
        if (!AstraVisuals.MODEL_SKINS.submit(collector, state, pose, light, overlay, tint, outline)) {
            original.call(collector, model, state, pose, type, light, overlay, tint, sprite, outline, crumbling);
        }
    }

    // shortcut: all layers (armour, cape, held items) are skipped on a 3D skin – they are fitted to
    // the player model and would float around a different shape. Re-attach items to the skin's arms if wanted.
    @ModifyExpressionValue(method = "submit", at = @At(value = "INVOKE",
        target = "Lnet/minecraft/client/renderer/entity/LivingEntityRenderer;shouldRenderLayers(Lnet/minecraft/client/renderer/entity/state/LivingEntityRenderState;)Z"))
    private boolean astraVisuals$layers(boolean render, @Local(argsOnly = true) LivingEntityRenderState state) {
        return render && !AstraVisuals.MODEL_SKINS.replaces(state);
    }
}
