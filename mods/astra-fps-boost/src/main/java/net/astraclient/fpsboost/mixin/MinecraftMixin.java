package net.astraclient.fpsboost.mixin;

import net.astraclient.fpsboost.AstraFpsBoost;
import net.astraclient.fpsboost.Benchmark;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(Minecraft.class)
abstract class MinecraftMixin {
    /** No telemetry events: fewer requests and less work when joining a world. */
    @Inject(method = "allowsTelemetry", at = @At("HEAD"), cancellable = true)
    private void astra$noTelemetry(CallbackInfoReturnable<Boolean> cir) {
        if (AstraFpsBoost.optimize()) {
            cir.setReturnValue(false);
        }
    }

    /** One call per rendered frame; only does work when a benchmark run was requested. */
    @Inject(method = "runTick", at = @At("HEAD"))
    private void astra$frame(boolean render, CallbackInfo ci) {
        Benchmark.onFrame((Minecraft) (Object) this);
    }
}
