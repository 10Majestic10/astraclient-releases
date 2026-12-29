package net.astraclient.visuals.core;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.List;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import net.astraclient.visuals.AstraVisuals;
import net.fabricmc.loader.api.FabricLoader;

/**
 * {@code config/astra-visuals.json}. Read once at start, written when the menu or HUD editor
 * closes (never per frame). A broken or hand-edited file never crashes the game: unknown or
 * invalid values fall back to the defaults.
 */
public final class Config {
    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    private static final int VERSION = 1;

    /** Menu animations (open, toggles, hover). */
    public static boolean animations = true;

    private Config() {}

    private static Path file() {
        return FabricLoader.getInstance().getConfigDir().resolve("astra-visuals.json");
    }

    public static void load(List<Module> modules) {
        Path file = file();
        if (!Files.exists(file)) {
            return;
        }
        try {
            JsonObject root = JsonParser.parseString(Files.readString(file, StandardCharsets.UTF_8)).getAsJsonObject();
            if (root.has("animations") && root.get("animations").isJsonPrimitive()) {
                animations = root.get("animations").getAsBoolean();
            }
            JsonObject all = root.has("modules") && root.get("modules").isJsonObject() ? root.getAsJsonObject("modules") : new JsonObject();
            for (Module m : modules) {
                if (!all.has(m.id) || !all.get(m.id).isJsonObject()) {
                    continue;
                }
                JsonObject o = all.getAsJsonObject(m.id);
                if (o.has("enabled") && o.get("enabled").isJsonPrimitive()) {
                    m.enabled = o.get("enabled").getAsBoolean();
                }
                JsonObject s = o.has("settings") && o.get("settings").isJsonObject() ? o.getAsJsonObject("settings") : new JsonObject();
                for (Setting setting : m.settings) {
                    setting.load(s.get(setting.id));
                }
                if (m instanceof HudModule h) {
                    h.x = unit(o.get("x"), h.x);
                    h.y = unit(o.get("y"), h.y);
                }
            }
        } catch (RuntimeException | IOException e) {
            AstraVisuals.LOG.warn("astra-visuals.json is unreadable, using defaults", e);
        }
    }

    private static float unit(JsonElement e, float fallback) {
        if (e != null && e.isJsonPrimitive() && e.getAsJsonPrimitive().isNumber()) {
            float v = e.getAsFloat();
            if (Float.isFinite(v)) {
                return Math.max(0, Math.min(1, v));
            }
        }
        return fallback;
    }

    public static void save(List<Module> modules) {
        JsonObject root = new JsonObject();
        root.addProperty("version", VERSION);
        root.addProperty("animations", animations);
        JsonObject all = new JsonObject();
        for (Module m : modules) {
            JsonObject o = new JsonObject();
            o.addProperty("enabled", m.enabled);
            JsonObject s = new JsonObject();
            for (Setting setting : m.settings) {
                s.add(setting.id, setting.save());
            }
            o.add("settings", s);
            if (m instanceof HudModule h) {
                o.addProperty("x", h.x);
                o.addProperty("y", h.y);
            }
            all.add(m.id, o);
        }
        root.add("modules", all);
        Path file = file();
        Path tmp = file.resolveSibling("astra-visuals.json.tmp");
        try {
            Files.createDirectories(file.getParent());
            Files.writeString(tmp, GSON.toJson(root), StandardCharsets.UTF_8);
            try {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(tmp, file, StandardCopyOption.REPLACE_EXISTING);
            }
        } catch (IOException e) {
            AstraVisuals.LOG.warn("could not save astra-visuals.json", e);
        }
    }
}
