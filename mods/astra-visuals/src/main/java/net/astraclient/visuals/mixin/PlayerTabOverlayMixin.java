package net.astraclient.visuals.mixin;

import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.gui.components.PlayerTabOverlay;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Astra badge in the tab list; the column width follows the decorated name automatically. */
@Mixin(PlayerTabOverlay.class)
abstract class PlayerTabOverlayMixin {
    @Inject(method = "getNameForDisplay", at = @At("RETURN"), cancellable = true)
    private void astraVisuals$badge(PlayerInfo info, CallbackInfoReturnable<Component> cir) {
        cir.setReturnValue(AstraVisuals.ASTRA_PLAYERS.tab(info.getProfile().id(), cir.getReturnValue()));
    }
}
