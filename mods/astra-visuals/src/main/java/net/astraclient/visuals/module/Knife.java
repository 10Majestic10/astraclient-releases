package net.astraclient.visuals.module;

import com.mojang.blaze3d.vertex.PoseStack;
import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.render.KnifeMesh;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.resources.Identifier;
import net.minecraft.tags.ItemTags;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.HumanoidArm;
import net.minecraft.world.entity.ItemOwner;
import net.minecraft.world.item.ItemDisplayContext;
import net.minecraft.world.item.ItemStack;
import org.joml.Quaternionf;
import org.jspecify.annotations.Nullable;

/**
 * Swords look like Astra knives, client-side only: the item and its damage stay a sword. The
 * knives are real 3D models (converted from 3dmodell/ by tools/knife_meshes.py, credits in
 * knife/CREDITS.txt). GUI, ground and item frames show a rendered icon; first and third person
 * draw the mesh. The butterfly has three hinged parts (handle A held in the hand, blade, handle B),
 * so draw, idle, attack and inspect really flip the handles around their pins. All animation is
 * computed per frame from timestamps: no per-frame allocation besides the vertex upload.
 */
public final class Knife extends Module {
    private static final String[] KARAMBITS = {"karambit_fade", "karambit_rose", "karambit_ozean", "karambit_magenta", "karambit_rubin"};
    private static final float RING_Y = 1.5f;
    private static final float IDLE_B = -32f;

    private final Setting.Choice shape = add(new Setting.Choice("shape", "Form", 0, "Butterfly", "Karambit"));
    private final Setting.Choice skin = add(new Setting.Choice("skin", "Karambit-Design", 0, "Fade", "Rosé", "Ozean", "Magenta", "Rubin"));
    private final Setting.Toggle draw = add(new Setting.Toggle("draw", "Zieh-Animation", true));
    private final Setting.Toggle idle = add(new Setting.Toggle("idle", "Leerlauf-Bewegung", true));
    private final Setting.Toggle inspect = add(new Setting.Toggle("inspect", "Ansehen-Animation (Taste V)", true));
    private final Setting.Toggle others = add(new Setting.Toggle("others", "Auch bei anderen Spielern", false));

    public KeyMapping inspectKey;
    private static final long DRAW_NS = 900_000_000L, INSPECT_NS = 2_600_000_000L;
    private long drawStart, inspectStart;
    private int lastSlot = -1;
    private boolean lastWasKnife;
    private @Nullable KnifeMesh butterflyMesh;
    private final KnifeMesh[] karambitMeshes = new KnifeMesh[KARAMBITS.length];
    private final Quaternionf q = new Quaternionf();

    public Knife() {
        super("knife", "Messer", "Schwerter werden zu 3D-Messern – Butterfly mit klappenden Griffen oder Karambit in fünf Designs, mit Zieh-, Schlag- und Ansehen-Animation. Nur für dich sichtbar.", Category.ITEMS, false);
    }

    private String variant() {
        return shape.index == 0 ? "butterfly" : KARAMBITS[skin.index];
    }

    private KnifeMesh mesh() {
        if (shape.index == 0) {
            if (butterflyMesh == null) {
                butterflyMesh = KnifeMesh.load("butterfly");
            }
            return butterflyMesh;
        }
        if (karambitMeshes[skin.index] == null) {
            karambitMeshes[skin.index] = KnifeMesh.load(KARAMBITS[skin.index]);
        }
        return karambitMeshes[skin.index];
    }

    private static boolean isSword(ItemStack stack) {
        return !stack.isEmpty() && stack.is(ItemTags.SWORDS);
    }

    private boolean appliesTo(@Nullable Entity holder) {
        return others.value || holder == null || holder == Minecraft.getInstance().player;
    }

    /** The icon model for GUI, ground and frames (hands draw the mesh, see the render methods). */
    public @Nullable Identifier modelFor(ItemStack stack, ItemDisplayContext context, @Nullable ItemOwner owner) {
        if (!enabled || !isSword(stack) || owner != null && !appliesTo(owner.asLivingEntity())) {
            return null;
        }
        return Identifier.fromNamespaceAndPath("astra_visuals", "knife/" + variant());
    }

    @Override
    public void tick(Minecraft mc) {
        LocalPlayer p = mc.player;
        boolean knife = isSword(p.getMainHandItem());
        int slot = p.getInventory().getSelectedSlot();
        if (knife && (!lastWasKnife || slot != lastSlot) && draw.value) {
            drawStart = System.nanoTime();
            inspectStart = 0;
        }
        lastWasKnife = knife;
        lastSlot = slot;
        while (inspectKey != null && inspectKey.consumeClick()) {
            if (knife && inspect.value && drawStart == 0) {
                inspectStart = System.nanoTime();
            }
        }
    }

    /**
     * Third person: draws the knife mesh in the hand (after ItemInHandLayer moved the pose to the
     * hand). Returns false when vanilla should render the item itself.
     */
    public boolean renderThirdPerson(Object state, ItemStack stack, HumanoidArm arm, PoseStack pose, SubmitNodeCollector collector, int light) {
        if (!enabled || !isSword(stack) || !(state instanceof AvatarRenderState a)) {
            return false;
        }
        Minecraft mc = Minecraft.getInstance();
        if (!others.value && (mc.player == null || a.id != mc.player.getId())) {
            return false;
        }
        KnifeMesh mesh = mesh();
        float side = arm == HumanoidArm.RIGHT ? 1 : -1;
        pose.pushPose();
        // Like an item display transform: blade along +Y turned like a vanilla sword, grip in the fist.
        pose.translate(0, 4f / 16, 0.5f / 16);
        pose.mulPose(q.rotationXYZ(0, rad(-90 * side), rad(14 * side)));
        pose.scale(0.8f, 0.8f, 0.8f);
        pose.translate(0, (4 - mesh.gripY) / 16, 0);
        for (int part = 0; part < mesh.parts(); part++) {
            mesh.submit(collector, pose, part, light);
        }
        pose.popPose();
        return true;
    }

    /** First person: places and animates the knife mesh. Returns false when vanilla should render. */
    public boolean renderFirstPerson(ItemStack stack, ItemDisplayContext context, PoseStack pose, SubmitNodeCollector collector, int light) {
        boolean right = context == ItemDisplayContext.FIRST_PERSON_RIGHT_HAND;
        if (!enabled || !right && context != ItemDisplayContext.FIRST_PERSON_LEFT_HAND || !isSword(stack)) {
            return false;
        }
        Minecraft mc = Minecraft.getInstance();
        KnifeMesh mesh = mesh();
        float side = right ? 1 : -1;
        long now = System.nanoTime();
        float time = (now / 1_000_000L % 3_600_000L) / 1000f;
        boolean mainHand = right == (mc.player.getMainArm() == HumanoidArm.RIGHT);
        float swing = mainHand ? (float) Math.sin(Math.PI * mc.player.getAttackAnim(mc.getDeltaTracker().getGameTimeDeltaPartialTick(false))) : 0;
        float d = progress(now, drawStart, DRAW_NS);
        if (d >= 1) {
            drawStart = 0;
        }
        float in = inspectStart == 0 ? -1 : progress(now, inspectStart, INSPECT_NS);
        if (in >= 1) {
            inspectStart = 0;
            in = -1;
        }
        boolean butterfly = shape.index == 0;
        float gripY = mesh.gripY;

        pose.pushPose();
        // Hold: the old display transform (verified in game), then shift so the grip sits in the hand.
        pose.translate(side * (1.13f / 16 - 0.16f), 4.2f / 16 + 0.05f, 1.13f / 16);
        pose.mulPose(q.rotationZ(rad(-20 * side))); // blade leans towards the screen centre
        pose.mulPose(q.rotationXYZ(0, rad(-90 * side), rad(35 * side)));
        float size = butterfly ? 0.42f : 0.46f; // the butterfly is long when open: keep it compact
        pose.scale(size, size, size);
        pose.translate(0, (4 - gripY) / 16, 0);

        // Whole-knife motion around the grip: rise in on draw, lift and turn on inspect, sway.
        if (d < 1) {
            float e = easeOut(seg(d, 0, 0.4f));
            pose.translate(0, -0.45f * (1 - e), 0.1f * (1 - e));
            rotate(pose, 8, gripY, 'x', -65 * (1 - e));
        }
        if (in >= 0) {
            float lift = bell(in, 0.12f, 0.88f);
            pose.translate(0, 0.08f * lift, 0.04f * lift);
            rotate(pose, 8, gripY, 'y', 60 * lift);
            rotate(pose, 8, gripY, 'z', 15 * lift);
        }
        if (idle.value) {
            rotate(pose, 8, gripY, 'z', 2.5f * (float) Math.sin(time * 1.3f));
        }
        rotate(pose, 8, gripY, 'z', -18 * swing);

        if (butterfly) {
            // Hinge angles relative to the blade: A 0 / B IDLE_B is the idle pose, ±180° is closed
            // (both handles over the blade). Parts: 0 handle A, 1 blade (pin A), 2 handle B (pin B).
            float aA = 0, aB = IDLE_B + (idle.value ? 5 * (float) Math.sin(time * 1.7f) : 0);
            if (d < 1) {
                aA = -180 * (1 - easeInOut(seg(d, 0.1f, 0.6f)));
                aB = -180 + (aB + 180) * backOut(seg(d, 0.35f, 0.95f));
            }
            if (in >= 0) {
                aA -= 360 * easeInOut(seg(in, 0.2f, 0.5f));       // blade spins once around pin A
                aB -= 360 * easeInOut(seg(in, 0.55f, 0.8f));      // then handle B does a full turn
            }
            aB -= 40 * swing;
            float ax = mesh.pivotX[1], ay = mesh.pivotY[1];
            // Handle A stays in the hand: everything else turns around its pin.
            rotate(pose, ax, ay, 'z', aA);
            mesh.submit(collector, pose, 1, light);
            pose.pushPose();
            rotate(pose, ax, ay, 'z', -aA);
            mesh.submit(collector, pose, 0, light);
            pose.popPose();
            rotate(pose, mesh.pivotX[2], mesh.pivotY[2], 'z', aB);
            mesh.submit(collector, pose, 2, light);
        } else {
            // Karambit: spins around the finger ring on draw and inspect, digs in on attack.
            float spin = 0;
            if (d < 1) {
                spin -= 360 * easeOut(seg(d, 0.05f, 0.85f));
            }
            if (in >= 0) {
                spin -= 720 * easeInOut(seg(in, 0.25f, 0.75f));
            }
            rotate(pose, 8, RING_Y, 'z', spin - 35 * swing);
            mesh.submit(collector, pose, 0, light);
        }
        pose.popPose();
        return true;
    }

    /** Rotation around a point given in model units (the renderer centres models at 8,8,8). */
    private void rotate(PoseStack pose, float x, float y, char axis, float degrees) {
        if (degrees == 0) {
            return;
        }
        float cx = x / 16 - 0.5f, cy = y / 16 - 0.5f;
        pose.translate(cx, cy, 0);
        float r = rad(degrees);
        pose.mulPose(axis == 'x' ? q.rotationX(r) : axis == 'y' ? q.rotationY(r) : q.rotationZ(r));
        pose.translate(-cx, -cy, 0);
    }

    private static float progress(long now, long start, long length) {
        return start == 0 ? 1 : Math.min(1, (now - start) / (float) length);
    }

    /** 0..1 within [a, b] of t. */
    private static float seg(float t, float a, float b) {
        return Math.max(0, Math.min(1, (t - a) / (b - a)));
    }

    /** Rises over [0, a], holds, falls over [b, 1]. */
    private static float bell(float t, float a, float b) {
        return easeInOut(Math.min(seg(t, 0, a), 1 - seg(t, b, 1)));
    }

    private static float easeOut(float t) {
        return 1 - (1 - t) * (1 - t) * (1 - t);
    }

    private static float easeInOut(float t) {
        return t * t * (3 - 2 * t);
    }

    /** Overshoots a little and settles: the snap of a handle hitting its stop. */
    private static float backOut(float t) {
        float c = 1.9f, u = t - 1;
        return 1 + (c + 1) * u * u * u + c * u * u;
    }

    private static float rad(float degrees) {
        return degrees * (float) (Math.PI / 180);
    }
}
