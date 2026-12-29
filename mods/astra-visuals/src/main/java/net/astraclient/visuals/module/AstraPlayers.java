package net.astraclient.visuals.module;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

import net.astraclient.visuals.AstraVisuals;
import net.astraclient.visuals.core.Category;
import net.astraclient.visuals.core.Module;
import net.astraclient.visuals.core.Setting;
import net.astraclient.visuals.presence.AstraPresence;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.resources.Identifier;

/**
 * "✦ Astra | Name" in nametags and the tab list – only for players the Astra service confirms
 * (see {@link AstraPresence}). Everyone else keeps the exact name the server sends.
 */
public final class AstraPlayers extends Module {
    /** The Astra star from the app logo, as a glyph of its own font (assets/astra_visuals/font/badge.json). */
    private static final FontDescription BADGE_FONT = new FontDescription.Resource(Identifier.fromNamespaceAndPath(AstraVisuals.ID, "badge"));
    private static final int STAR = 0xB69CFF, LABEL = 0xDDD6FE, DIVIDER = 0x8F85B3;
    /** Built once; every decorated name shares it. */
    public static final Component BADGE = Component.empty()
        .append(Component.literal("").withStyle(s -> s.withFont(BADGE_FONT).withColor(STAR)))
        .append(Component.literal(" Astra").withStyle(s -> s.withColor(LABEL)))
        .append(Component.literal(" | ").withStyle(s -> s.withColor(DIVIDER)));

    private final Setting.Toggle nametag = add(new Setting.Toggle("nametag", "Im Nametag", true));
    private final Setting.Toggle tab = add(new Setting.Toggle("tab", "In der Tabliste", true));
    public AstraPresence presence = new AstraPresence();
    /** Name as the game built it → name with badge; names are rebuilt every frame, the badge is not. */
    private final Map<Component, Component> decorated = new HashMap<>();
    private int ticks;

    public AstraPlayers() {
        super("astra_players", "Astra-Spieler", "Zeigt ✦ Astra bei Spielern, die ebenfalls mit Astra Client spielen – im Nametag und in der Tabliste. Erkannt über den Astra-Dienst: nur bestätigte Astra-Spieler werden markiert.", Category.PLAYER, true);
    }

    @Override
    public void tick(Minecraft mc) {
        if (++ticks % 20 != 0) {
            return;
        }
        ClientPacketListener connection = mc.getConnection();
        List<UUID> online = new ArrayList<>();
        if (connection != null) {
            for (PlayerInfo info : connection.getOnlinePlayers()) {
                online.add(info.getProfile().id());
            }
        }
        presence.update(connection, online, System.currentTimeMillis());
        if (decorated.size() > 512) {
            decorated.clear();
        }
    }

    @Override
    protected void onDisable() {
        presence.clear();
        decorated.clear();
    }

    /** Render thread, per player and frame: a map lookup unless the player is a confirmed Astra player. */
    public Component nametag(UUID id, Component name) {
        return enabled && nametag.value && presence.isAstra(id) ? withBadge(name) : name;
    }

    public Component tab(UUID id, Component name) {
        return enabled && tab.value && presence.isAstra(id) ? withBadge(name) : name;
    }

    private Component withBadge(Component name) {
        return decorated.computeIfAbsent(name, n -> Component.empty().append(BADGE).append(n));
    }
}
