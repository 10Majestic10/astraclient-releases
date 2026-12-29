package net.astraclient.visuals.mixin;

import com.mojang.blaze3d.vertex.PoseStack;
import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.player.AvatarRenderer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.world.entity.Avatar;
import net.minecraft.resources.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * 3D model skins: the first-person arm is the skin's arm (these methods only draw the local player's hands).
 * Astra badge: confirmed Astra players get it in front of their nametag (team colours stay as they are).
 */
@Mixin(AvatarRenderer.class)
abstract class AvatarRendererMixin {
    @Inject(method = "renderRightHand", at = @At("HEAD"), cancellable = true)
    private void astraVisuals$rightHand(PoseStack pose, SubmitNodeCollector collector, int light, Identifier skin, boolean sleeve, CallbackInfo ci) {
        if (AstraVisuals.MODEL_SKINS.renderHand(pose, collector, light, true)) {
            ci.cancel();
        }
    }

    @Inject(method = "extractRenderState(Lnet/minecraft/world/entity/Avatar;Lnet/minecraft/client/renderer/entity/state/AvatarRenderState;F)V", at = @At("TAIL"))
    private void astraVisuals$badge(Avatar avatar, AvatarRenderState state, float partialTick, CallbackInfo ci) {
        if (state.nameTag != null) {
            state.nameTag = AstraVisuals.ASTRA_PLAYERS.nametag(avatar.getUUID(), state.nameTag);
        }
    }

    @Inject(method = "renderLeftHand", at = @At("HEAD"), cancellable = true)
    private void astraVisuals$leftHand(PoseStack pose, SubmitNodeCollector collector, int light, Identifier skin, boolean sleeve, CallbackInfo ci) {
        if (AstraVisuals.MODEL_SKINS.renderHand(pose, collector, light, false)) {
            ci.cancel();
        }
    }
}
