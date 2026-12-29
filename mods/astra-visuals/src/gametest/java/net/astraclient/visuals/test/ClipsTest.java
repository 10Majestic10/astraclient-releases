package net.astraclient.visuals.test;

import java.io.PrintWriter;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;

import net.astraclient.visuals.clips.AstraClips;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.minecraft.client.gui.components.toasts.SystemToast;

/**
 * Astra Clips notices: line format (always), then a fake launcher on a local port sends
 * "saving" and "saved" and the toast is checked and photographed. ASTRA_TEST=clips.
 */
public final class ClipsTest implements FabricClientGameTest {
    @Override
    public void runTest(ClientGameTestContext ctx) {
        AstraClips.selfTest();
        if (!"clips".equals(System.getenv("ASTRA_TEST"))) {
            return;
        }
        try (ServerSocket launcher = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            AstraClips.connect(launcher.getLocalPort());
            try (Socket game = launcher.accept();
                 PrintWriter out = new PrintWriter(game.getOutputStream(), true, StandardCharsets.UTF_8)) {
                out.println("saving");
                ctx.waitTicks(10);
                ctx.takeScreenshot("clips-saving");
                out.println("saved\t30\t18:42");
                ctx.waitTicks(10);
                ctx.runOnClient(mc -> {
                    SystemToast t = mc.getToastManager().getToast(SystemToast.class, AstraClips.TOAST);
                    if (t == null) {
                        throw new AssertionError("no clip toast");
                    }
                });
                ctx.takeScreenshot("clips-saved");
                out.println("failed\tNicht genug Speicherplatz für den Clip.");
                ctx.waitTicks(10);
                ctx.takeScreenshot("clips-failed");
            }
        } catch (java.io.IOException e) {
            throw new AssertionError(e);
        }
    }
}
