package net.astraclient.visuals.clips;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;

import net.astraclient.visuals.AstraVisuals;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.toasts.SystemToast;
import net.minecraft.network.chat.Component;

/**
 * In-game notices for Astra Clips. The launcher records and saves clips; it tells the game what
 * happened over a local connection (port in {@code -Dastra.clips.port}, 127.0.0.1 only) and this
 * class shows it as a toast. Without that property (clips off, other launcher) it does nothing.
 *
 * Lines: {@code ready<TAB>seconds<TAB>key}, {@code saving}, {@code saved<TAB>seconds<TAB>HH:MM},
 * {@code failed<TAB>text}.
 */
public final class AstraClips {
    /** One toast slot: "saving" is replaced by "saved" instead of stacking. */
    public static final SystemToast.SystemToastId TOAST = new SystemToast.SystemToastId(4000L);

    private AstraClips() {}

    public static void init() {
        String port = System.getProperty("astra.clips.port");
        if (port == null) {
            return;
        }
        try {
            connect(Integer.parseInt(port));
        } catch (NumberFormatException e) {
            AstraVisuals.LOG.warn("Astra Clips: bad port {}", port);
        }
    }

    /** Listens on a daemon thread; tries a few times while the launcher is still starting. */
    public static void connect(int port) {
        Thread t = new Thread(() -> {
            for (int attempt = 0; attempt < 10; attempt++) {
                try (Socket s = new Socket(InetAddress.getLoopbackAddress(), port);
                     BufferedReader in = new BufferedReader(new InputStreamReader(s.getInputStream(), StandardCharsets.UTF_8))) {
                    String line;
                    while ((line = in.readLine()) != null) {
                        Component[] toast = toast(line);
                        boolean wrap = line.startsWith("failed");
                        if (toast != null) {
                            Minecraft mc = Minecraft.getInstance();
                            mc.execute(() -> show(mc, toast, wrap));
                        }
                    }
                    return; // launcher closed the connection: the game is ending
                } catch (Exception e) {
                    try {
                        Thread.sleep(1000);
                    } catch (InterruptedException ie) {
                        return;
                    }
                }
            }
            AstraVisuals.LOG.warn("Astra Clips: launcher not reachable, no in-game notices");
        }, "Astra Clips");
        t.setDaemon(true);
        t.start();
    }

    /** Short notices update the one slot in place; error texts are wrapped over several lines. */
    private static void show(Minecraft mc, Component[] toast, boolean wrap) {
        if (wrap) {
            SystemToast.forceHide(mc.getToastManager(), TOAST);
            mc.getToastManager().addToast(SystemToast.multiline(mc, TOAST, toast[0], toast[1]));
        } else {
            SystemToast.addOrUpdate(mc.getToastManager(), TOAST, toast[0], toast[1]);
        }
    }

    /** Title and text for one line from the launcher; null for unknown lines. */
    public static Component[] toast(String line) {
        String[] p = line.split("\t", -1);
        return switch (p[0]) {
            case "ready" -> p.length < 3 ? null : new Component[] {
                Component.literal("✦ Astra Clips bereit"),
                Component.literal("Taste " + p[2] + " · letzte " + p[1] + " Sek.")};
            case "saving" -> new Component[] {
                Component.literal("✦ Clip wird gespeichert …"), Component.literal("Spiel einfach weiter")};
            case "saved" -> p.length < 3 ? null : new Component[] {
                Component.literal("✦ Clip gespeichert"),
                Component.literal(p[1] + " Sekunden · " + p[2])};
            case "failed" -> new Component[] {
                Component.literal("Clip nicht gespeichert"),
                Component.literal(p.length > 1 ? p[1] : "Unbekannter Fehler")};
            default -> null;
        };
    }

    /** Checks the line format; run by the client game test. */
    public static void selfTest() {
        check(toast("saved\t30\t18:42")[1].getString().equals("30 Sekunden · 18:42"), "saved");
        check(toast("failed\tNicht genug Speicherplatz für den Clip.")[1].getString().startsWith("Nicht genug"), "failed");
        check(toast("ready\t30\tF8")[1].getString().equals("Taste F8 · letzte 30 Sek."), "ready");
        check(toast("saved") == null && toast("unknown") == null, "bad lines are ignored");
    }

    private static void check(boolean ok, String what) {
        if (!ok) {
            throw new AssertionError("AstraClips: " + what);
        }
    }
}
