package net.astraclient.visuals.mixin;

import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.renderer.LightTexture;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.ModifyArg;

/**
 * Fullbright through the lightmap's brightness (gamma) uniform: dark light levels are lifted,
 * hues stay as they are, nothing is saved to options.txt. Applied to the value as it is written
 * to the GPU, so it also wins over mods that change gamma earlier in the method (Gamma Utils
 * can make it negative = darker). Never lowers what the player already has.
 */
@Mixin(LightTexture.class)
abstract class LightTextureMixin {
    /** 7th float of the LightmapInfo block = BrightnessFactor. */
    @ModifyArg(method = "updateLightTexture", at = @At(value = "INVOKE",
        target = "Lcom/mojang/blaze3d/buffers/Std140Builder;putFloat(F)Lcom/mojang/blaze3d/buffers/Std140Builder;", ordinal = 6))
    private float astraVisuals$fullbright(float brightness) {
        return AstraVisuals.FULLBRIGHT.enabled ? Math.max(brightness, AstraVisuals.FULLBRIGHT.factor()) : brightness;
    }
}
