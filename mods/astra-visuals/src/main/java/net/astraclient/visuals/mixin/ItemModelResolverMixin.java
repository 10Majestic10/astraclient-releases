package net.astraclient.visuals.mixin;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.sugar.Local;
import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.renderer.item.ItemModelResolver;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.ItemOwner;
import net.minecraft.world.item.ItemDisplayContext;
import net.minecraft.world.item.ItemStack;
import org.jspecify.annotations.Nullable;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** Knife skins: swords are drawn with an Astra knife model; the item itself stays a sword. */
@Mixin(ItemModelResolver.class)
abstract class ItemModelResolverMixin {
    @ModifyExpressionValue(method = "appendItemLayers", at = @At(value = "INVOKE",
        target = "Lnet/minecraft/world/item/ItemStack;get(Lnet/minecraft/core/component/DataComponentType;)Ljava/lang/Object;"))
    private Object astraVisuals$knife(Object model, @Local(argsOnly = true) ItemStack stack,
                                      @Local(argsOnly = true) ItemDisplayContext context, @Local(argsOnly = true) @Nullable ItemOwner owner) {
        Identifier knife = AstraVisuals.KNIFE.modelFor(stack, context, owner);
        return knife != null ? knife : model;
    }
}
