package net.astraclient.fpsboost.mixin;

import com.mojang.blaze3d.platform.FramerateLimitTracker;
import net.astraclient.fpsboost.AstraFpsBoost;
import net.astraclient.fpsboost.Benchmark;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Vanilla only slows down when minimised or AFK. While another window has focus the game still
 * renders at full speed for nobody; cap it so CPU, GPU and fans get a rest.
 */
@Mixin(FramerateLimitTracker.class)
abstract class FramerateLimitTrackerMixin {
    @Inject(method = "getFramerateLimit", at = @At("RETURN"), cancellable = true)
    private void astra$limitInBackground(CallbackInfoReturnable<Integer> cir) {
        if (!AstraFpsBoost.optimize() || Benchmark.ACTIVE) {
            return;
        }
        Minecraft mc = Minecraft.getInstance();
        if (mc != null && !mc.isWindowActive() && cir.getReturnValue() > AstraFpsBoost.BACKGROUND_FPS) {
            cir.setReturnValue(AstraFpsBoost.BACKGROUND_FPS);
        }
    }
}
