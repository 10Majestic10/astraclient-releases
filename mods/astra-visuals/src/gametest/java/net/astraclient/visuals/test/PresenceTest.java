package net.astraclient.visuals.test;

import java.util.UUID;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.presence.AstraPresence;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestSingleplayerContext;

/**
 * Astra badge: cache rules (always), then screenshots of nametags (Astra player with a long name,
 * normal player, distant Astra player) and the tab list at GUI scale 2 and 4. ASTRA_TEST=presence.
 */
public final class PresenceTest implements FabricClientGameTest {
    // Mannequins render like players; their UUIDs are fixed so the test can mark them.
    private static final UUID LONG = new UUID(0x1111111111114111L, 0x8111111111111111L);
    private static final UUID NORMAL = new UUID(0x2222222222224222L, 0x8222222222222222L);
    private static final UUID FAR = new UUID(0x3333333333334333L, 0x8333333333333333L);

    @Override
    public void runTest(ClientGameTestContext ctx) {
        AstraPresence.selfTest();
        if (!"presence".equals(System.getenv("ASTRA_TEST"))) {
            return;
        }
        ctx.runOnClient(mc -> AstraVisuals.MODULES.forEach(m -> m.setEnabled(m == AstraVisuals.ASTRA_PLAYERS)));
        try (TestSingleplayerContext world = ctx.worldBuilder().create()) {
            world.getClientWorld().waitForChunksRender();
            var server = world.getServer();
            server.runCommand("time set 6000");
            server.runCommand("gamerule doDaylightCycle false");
            server.runCommand("tp @a 0 -60 0 180 0");
            server.runCommand(summon(-1.4, -4, "Langer_Name_1234", LONG));
            server.runCommand(summon(1.4, -4, "Steve", NORMAL));
            server.runCommand(summon(0, -18, "Fernspieler", FAR));
            server.runCommand("scoreboard objectives add hp health");
            server.runCommand("scoreboard objectives setdisplay list hp");
            ctx.waitTicks(20);
            ctx.runOnClient(mc -> {
                // Mannequins are not in the tab list, so the real update would forget them at once.
                AstraPresence p = new AstraPresence(ids -> java.util.concurrent.CompletableFuture.completedFuture(java.util.Set.of())) {
                    @Override
                    public void update(Object session, java.util.Collection<UUID> online, long now) {}
                };
                AstraVisuals.ASTRA_PLAYERS.presence = p;
                for (var e : mc.level.entitiesForRendering()) {
                    String n = e.getCustomName() == null ? "" : e.getCustomName().getString();
                    AstraVisuals.LOG.info("presence test entity {} {}", n, e.getUUID());
                    if (!n.isEmpty()) {
                        p.remember(e.getUUID(), n.equals("Steve") ? AstraPresence.Status.NOT_ASTRA : AstraPresence.Status.ASTRA);
                    }
                }
                p.remember(mc.player.getUUID(), AstraPresence.Status.ASTRA);
            });
            ctx.waitTicks(5);
            ctx.takeScreenshot("presence-nametags");
            for (int scale : new int[] {2, 4}) {
                ctx.runOnClient(mc -> {
                    mc.options.guiScale().set(scale);
                    mc.resizeDisplay();
                });
                ctx.getInput().holdKey(o -> o.keyPlayerList);
                ctx.waitTicks(3);
                ctx.takeScreenshot("presence-tab-scale" + scale);
                ctx.getInput().releaseKey(o -> o.keyPlayerList);
            }
            // Badge switched off: the same players, plain names.
            ctx.runOnClient(mc -> AstraVisuals.ASTRA_PLAYERS.setEnabled(false));
            ctx.waitTicks(3);
            ctx.takeScreenshot("presence-off");
        }
    }

    private static String summon(double x, double z, String name, UUID id) {
        long hi = id.getMostSignificantBits(), lo = id.getLeastSignificantBits();
        return String.format(java.util.Locale.ROOT, "summon minecraft:mannequin %.1f -60 %.1f {CustomName:\"%s\",CustomNameVisible:1b,Rotation:[0f,0f],UUID:[I;%d,%d,%d,%d]}",
            x, z, name, (int) (hi >> 32), (int) hi, (int) (lo >> 32), (int) lo);
    }
}
