package net.astraclient.visuals.mixin;

import com.llamalad7.mixinextras.injector.wrapoperation.Operation;
import com.llamalad7.mixinextras.injector.wrapoperation.WrapOperation;
import com.mojang.blaze3d.vertex.PoseStack;
import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.renderer.ItemInHandRenderer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.item.ItemDisplayContext;
import net.minecraft.world.item.ItemStack;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;

/** First-person knives: the knife mesh is drawn and animated instead of the sword (see Knife). */
@Mixin(ItemInHandRenderer.class)
abstract class ItemInHandRendererMixin {
    @WrapOperation(method = "renderArmWithItem", at = @At(value = "INVOKE",
        target = "Lnet/minecraft/client/renderer/ItemInHandRenderer;renderItem(Lnet/minecraft/world/entity/LivingEntity;Lnet/minecraft/world/item/ItemStack;Lnet/minecraft/world/item/ItemDisplayContext;Lcom/mojang/blaze3d/vertex/PoseStack;Lnet/minecraft/client/renderer/SubmitNodeCollector;I)V",
        ordinal = 1))
    private void astraVisuals$animate(ItemInHandRenderer self, LivingEntity entity, ItemStack stack, ItemDisplayContext context,
                                      PoseStack pose, SubmitNodeCollector collector, int light, Operation<Void> original) {
        if (!AstraVisuals.KNIFE.renderFirstPerson(stack, context, pose, collector, light)) {
            original.call(self, entity, stack, context, pose, collector, light);
        }
    }
}
