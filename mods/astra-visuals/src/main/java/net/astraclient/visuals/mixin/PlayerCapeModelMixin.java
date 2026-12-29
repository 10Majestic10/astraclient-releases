package net.astraclient.visuals.mixin;

import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.model.player.PlayerCapeModel;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Cape physics: the cape angles are sprung before Minecraft poses the cape with them. */
@Mixin(PlayerCapeModel.class)
abstract class PlayerCapeModelMixin {
    @Inject(method = "setupAnim(Lnet/minecraft/client/renderer/entity/state/AvatarRenderState;)V", at = @At("HEAD"))
    private void astraVisuals$capePhysics(AvatarRenderState state, CallbackInfo ci) {
        AstraVisuals.CAPE_PHYSICS.apply(state);
    }
}
