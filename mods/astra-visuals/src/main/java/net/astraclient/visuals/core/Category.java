package net.astraclient.visuals.core;

/** Menu sections. Only categories that have real modules exist. */
public enum Category {
    WORLD("Welt", "Himmel, Licht und Umgebung"),
    PLAYER("Spieler", "Effekte rund um deine Figur"),
    ITEMS("Items", "Wie du deine Waffen hältst"),
    HUD("HUD", "Anzeigen auf dem Bildschirm");

    public final String label;
    public final String subtitle;

    Category(String label, String subtitle) {
        this.label = label;
        this.subtitle = subtitle;
    }
}
