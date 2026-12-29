package net.astraclient.visuals.mixin.compat;

import net.astraclient.visuals.AstraVisuals;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Pseudo;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Custom Crosshair Mod draws its crosshair straight from GameRenderer, outside the HUD element
 * we replace. While the Astra crosshair is on, that one stays hidden (no double crosshair).
 * Skipped silently when the mod is not installed.
 */
@Pseudo
@Mixin(targets = "com.wjbaker.ccm.crosshair.rendering.CrosshairRenderManager", remap = false)
abstract class CustomCrosshairModMixin {
    @Inject(method = "draw", at = @At("HEAD"), cancellable = true, remap = false, require = 0)
    private void astraVisuals$hideWhileAstraCrosshair(CallbackInfo ci) {
        if (AstraVisuals.CROSSHAIR.enabled) {
            ci.cancel();
        }
    }
}
