package net.astraclient.visuals.core;

import java.util.ArrayList;
import java.util.List;

import net.minecraft.client.Minecraft;

/**
 * One visual feature: its own settings, its own hooks. A disabled module costs nothing: every
 * render and tick hook checks {@link #enabled} first.
 */
public abstract class Module {
    public final String id;
    public final String name;
    public final String description;
    public final Category category;
    private final boolean enabledByDefault;
    public boolean enabled;
    public final List<Setting> settings = new ArrayList<>();

    protected Module(String id, String name, String description, Category category, boolean enabledByDefault) {
        this.id = id;
        this.name = name;
        this.description = description;
        this.category = category;
        this.enabledByDefault = this.enabled = enabledByDefault;
    }

    protected <T extends Setting> T add(T setting) {
        settings.add(setting);
        return setting;
    }

    public void setEnabled(boolean on) {
        if (on != enabled) {
            enabled = on;
            if (on) {
                onEnable();
            } else {
                onDisable();
            }
        }
    }

    public void resetToDefaults() {
        setEnabled(enabledByDefault);
        settings.forEach(Setting::reset);
    }

    /** Client tick (20 per second), only while enabled and in a world. */
    public void tick(Minecraft mc) {}

    protected void onEnable() {}

    protected void onDisable() {}
}
