package net.astraclient.visuals.mixin;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.Camera;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

@Mixin(GameRenderer.class)
abstract class GameRendererMixin {
    /** Zoom: narrows the field of view (the factor eases in and out in {@code Zoom}). */
    @ModifyReturnValue(method = "getFov", at = @At("RETURN"))
    private float astraVisuals$zoom(float fov, Camera camera, float partialTick, boolean useSetting) {
        return useSetting ? fov / AstraVisuals.ZOOM.factor() : fov;
    }
}
