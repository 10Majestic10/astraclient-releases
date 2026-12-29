# Astra Client – Designrichtung „Immersive Stage“

Status: **umgesetzt** (Navigation v2 ab Version 0.3.2). Mockup: [`mockup.html`](mockup.html) – zeigt noch die Seitenaufteilung vor Navigation v2 (Instanzen oben, kein Start-Eintrag); maßgeblich ist Abschnitt 5.
Quelle der Wahrheit im Code bleibt `crates/astra-app/src/theme.rs`; dieses Dokument beschreibt, was dort hinein muss.

---

## 1. Warum der aktuelle Stand einfach wirkt (ehrliche Analyse)

| Befund | Ursache | Lösung in dieser Richtung |
|---|---|---|
| Bühne ist eine leere Fläche mit kleiner Karte | 3D-Skin fehlt (Phase 5), sonst nichts im Fokus | Skin als Held, Nametag, Bodenschatten, Licht-Hintergrund, **ein** großer „Spielen“-Button |
| Keine Bilder, keine Icons, kein Logo | Phase 4 noch nicht umgesetzt | Stern-Logo, Lucide-Icons, Bild-News, Instanz-Thumbnails |
| Alles flach auf einer Ebene | keine Schatten, keine Transparenz, Hairlines statt Ebenen | 3 Ebenen (Bühne → Glas-Panels → schwebende Karten/Menüs) |
| Obere Leiste besteht aus zwei grauen Texten | Login/Instanzen fehlen | echte Komponenten mit Leer-, Lade-, Fehlerzustand **schon vor** den Features |
| Statisch | keine Übergänge | Motion-Tokens: Hover 120 ms, Zustände 180 ms, Seitenwechsel 260 ms |
| Native Titelleiste in Windows-Weiß/Grau | Standard-Fenster | Titelleiste per DWM in Sidebar-Farbe (Snap-Layouts bleiben) |

Kern-Erkenntnis: Es wirkt unfertig, weil die **visuellen Träger** (Skin, Bilder, Icons, Ebenen, Bewegung) fehlen – nicht wegen der Farben. Deshalb werden diese Träger vorgezogen und jede Komponente bekommt ihre Leer-/Lade-/Fehlerzustände sofort, auch bevor echte Daten fließen.

## 2. Recherche (UI/UX Pro Max) – was übernommen wird und was nicht

| Quelle | Empfehlung | Entscheidung |
|---|---|---|
| Produkt „Gaming“ | 3D & Hyperrealism + Motion-Driven | ✅ Skin als 3D-Held, gezielte Bewegung |
| Produkt „Gaming“ | Neon/vibrant, Accent `#F43F5E` | ❌ widerspricht Vorgabe (kein Neon, kein Rot) |
| Stil „Glassmorphism“ | Layering, transluzente Flächen, 1px-Lichtkante | ✅ ohne Backdrop-Blur (iced kann es nicht) → Glas über weichem, statischem Hintergrundbild |
| Stil „Bento Grid“ | modulare Karten unterschiedlicher Größe | ✅ News: 1 Feature-Karte + kompakte Karten |
| UX „Loading“ | Feedback passend zur Wartezeit, kein Flackern | ✅ Skeletons erst nach 300 ms, Shimmer 1,4 s |
| UX „Errors“ | Fehler am Ort + Weg zur Lösung | ✅ Inline-Fehler mit „Erneut versuchen“, Toast nur für Flüchtiges |
| UX „Hover“ | sichtbares, dezentes Feedback | ✅ Farb-/Flächenwechsel 120 ms, Karten heben 2 px an |
| UX „Reduced Motion“ | Bewegung abschaltbar | ✅ Einstellung + Windows-Animationseinstellung respektieren |
| UX „Active State“ | aktuelle Position sichtbar | ✅ Balken + Fläche + Gewicht |

## 3. Referenzbild – übernommene Prinzipien (nicht Inhalte)

Übernommen: zentrierte Figur als Blickfang, Nametag direkt über dem Kopf, Bild-lastige News-Spalte rechts, kompakte Pillen-Steuerelemente oben rechts, starke einheitliche Farbidentität.
Nicht übernommen: Rot, Name/Version/News, Server-Werbebanner, Icon-only-Sidebar ohne Text, flache Kästen ohne Tiefe, Pixel-Schrift für die ganze UI (nur Nametag).

## 4. Prinzipien

1. **Die Bühne gehört dem Spieler.** Skin + Nametag + „Spielen“ – alles andere tritt zurück.
2. **Eine Hauptaktion pro Ansicht.** Nur ein gefüllter violetter Button sichtbar.
3. **Tiefe durch Ebenen, nicht durch Effekte.** Kein Glow, keine Neonkanten.
4. **Jeder Zustand ist gestaltet.** Leer, lädt, Fehler, deaktiviert – nie eine nackte Fläche.
5. **Bewegung erklärt Ursache und Wirkung.** Nie dekorativ, immer abschaltbar.
6. **Nichts Erfundenes.** Ohne Login kein Name, ohne Server keine News.

## 5. Layout (1280 × 800, min. 1040 × 640)

### Navigation v2 (Version 0.3.2) – Seiten und wem was gehört

| Seite | Inhalt | gehört nur hierher |
|---|---|---|
| **Start** (Home, Standard) | Skin + Nametag, **Spielen** für die gewählte Instanz, News rechts | News |
| **Profile** (in Entwicklung) | Seitenkopf + Karte „Instanzen“: Liste, Auswahl, **Neue Instanz erstellen** | Instanzen, Instanz-Erstellen, Instanz-Auswahl |
| Mods · Skins · Capes · Einstellungen | „In Entwicklung“-Zustand | – |

Die Topbar ist global und zeigt nur Aktivität + Account. Start zeigt die gewählte Instanz nur an; ohne Instanz führt die Hauptaktion „Zu den Instanzen“ nach Profile (kein Erstellen auf Start). Ein Test (`each_feature_has_exactly_one_home`) sichert diese Zuordnung ab.

**Start:**
```
┌──────────┬────────────────────────────────────────────────────────────┐
│ ✦ Astra  │                                   [⟳ 42 %]  [◉ Name ▾]     │ 64
│   Client ├─────────────────────────────────────────┬──────────────────┤
│ ⌂ Start  │              ┌ Spielername ┐            │ Neuigkeiten      │
│ ◧ Profile│                 ▆▆▆▆                     │ ┌──────────────┐ │
│ ⧉ Mods   │                 ████  (3D-Skin)          │ │  Bild 16:9   │ │
│ ☺ Skins  │                 █  █                     │ │ Titel        │ │
│ ⚑ Capes  │              ░░░░░░░░ Schatten           │ └──────────────┘ │
│          │            [   ▶  Spielen   ]            │ ▣ Titel · Datum  │
│ ─────    │            Survival · Fabric 1.21.4      │ ▣ Titel · Datum  │
│ ✦ 0.10.1 │                                         │                  │
│ ⚙ Einst. │                                         │                  │
└──────────┴─────────────────────────────────────────┴──────────────────┘
  240                       flexibel                         360
```

**Profile:**
```
┌──────────┬────────────────────────────────────────────────────────────┐
│          │                                             [◉ Name ▾]     │
│ ◧ Profile│     Profile  [In Entwicklung]                               │
│          │     Dein Konto, deine Instanzen …                           │
│          │     ┌ Instanzen · 2 Instanzen    [ + Neue Instanz erstellen ]┐
│          │     │ ▣ Survival  Fabric 1.21.4                  Ausgewählt │ │
│          │     │ ▣ Modded    NeoForge 1.21.1                          │ │
│          │     └───────────────────────────────────────────────────────┘
└──────────┴────────────────────────────────────────────────────────────┘
```

- **Sidebar 240** – solide Fläche, Logo-Zeile auf Topbar-Höhe, Navigation (40 px Zeilen, Icon 18 + Label) in der Reihenfolge Start · Profile · Mods · Skins · Capes · Clips, unten die Version („Vollversion 1.3.0“) und Einstellungen.
- **Topbar 64** – transparent über der Bühne, rechtsbündig: Aktivitäts-Pille (nur bei Downloads), Account-Chip (Avatar, Name, Status, Menü). Keine Instanzen.
- **Bühne (Start)** – generierter Hintergrund (weiches Licht + Sternenstaub). Skin bei ~45 % Höhe, Nametag in Pixel-Schrift, Bodenschatten. Darunter **Spielen** (52 px), darunter die gewählte Instanz.
- **News 360 (nur Start)** – Glas-Panel, Kopf „Neuigkeiten“. Eine Feature-Karte, danach kompakte Karten. Dünne Scrollbar.
- **Profile** – Inhaltsseite (oben ausgerichtet, max. 760 px): Seitenkopf mit Tag „In Entwicklung“, Glas-Karte „Instanzen“ mit der einzigen Hauptaktion „Neue Instanz erstellen“ (beim Laden deaktiviert).

## 6. Tokens

### Farben
| Token | Wert | Verwendung |
|---|---|---|
| `bg.base` | `#0B0814` | Fensterhintergrund unter dem Bild |
| `bg.stage-light` | `#2A1D55` → transparent | im Hintergrundbild gebacken |
| `surface.sidebar` | `#0F0B1C` | Sidebar, Titelleiste |
| `surface.glass` | `rgba(22,16,40,0.72)` | News-Panel, Menüs über der Bühne |
| `surface.raised` | `#1D1733` | Karten |
| `surface.hover` | `rgba(255,255,255,0.05)` | Hover-Flächen |
| `stroke.subtle` | `rgba(255,255,255,0.06)` | Kartenränder, Trennlinien |
| `stroke.strong` | `rgba(255,255,255,0.12)` | aktive Pillen, Fokus-nahe Ränder |
| `text.primary` | `#F3F0FF` | |
| `text.secondary` | `#B3A9D4` | |
| `text.muted` | `#8F85B3` | Meta, Datum |
| `accent` | `#A78BFA` | Indikatoren, Links, Icons aktiv |
| `primary` | `#7C3AED → #6D28D9` (vertikal) | nur der eine Haupt-Button |
| `focus` | `#C4B5FD` | 2 px Fokusring |
| `status.ok` | `#86D9B9` · `status.warn` `#E9C77B` · `status.error` `#E8A0BF` | immer mit Icon + Text |

Alle Text-/Flächenpaare ≥ 4,5:1 – per Test erzwungen (inkl. Glas über dunkelster und hellster Bildstelle).

### Typografie (DM Sans + Pixel-Schrift nur fürs Nametag)
| Rolle | Größe/Gewicht |
|---|---|
| Display (Spielername auf Profil-Seiten) | 28 / Semibold |
| Section | 20 / Semibold |
| Title | 16 / Semibold |
| Body | 14 / Regular |
| Label (Nav, Buttons) | 14 / Medium |
| Small | 13 / Regular |
| Caption | 12 / Regular |
| Nametag | 18 / Pixel-Schrift (Monocraft, OFL) |

Keine Großbuchstaben-Labels: iced kennt keinen Buchstabenabstand, Versalien ohne Tracking wirken gequetscht.

### Abstand, Radius, Tiefe
- Abstand: 4 · 8 · 12 · 16 · 20 · 24 · 32 · 40 · 48
- Radius: 6 (Tags) · 10 (Buttons, Nav, Pillen) · 14 (Karten) · 20 (Feature-Karte, Panels) · voll (Avatare)
- Ebenen:
  - **E0 Bühne** – Bild, kein Schatten
  - **E1 Panel/Karte** – Rand `stroke.subtle`, Schatten `0 8 24 rgba(4,2,10,.45)`
  - **E2 Schwebend** (Menüs, Toasts, Hover-Karte) – Rand `stroke.strong`, Schatten `0 16 40 rgba(4,2,10,.6)`

### Bewegung
| Token | Dauer | Easing | Einsatz |
|---|---|---|---|
| `fast` | 120 ms | ease-out | Hover-Farbe, Icon-Tönung |
| `base` | 180 ms | ease-out | Drücken, Zustandswechsel, Menü öffnen |
| `slow` | 260 ms | ease-out-cubic | Seitenwechsel (Crossfade + 6 px Versatz), Karte anheben |
| `exit` | 70 % von enter | ease-in | Schließen |
| `shimmer` | 1,4 s linear, Schleife | – | Skeletons |
| `idle` | 4 s ease-in-out | – | Skin atmet (Phase 5, abschaltbar) |

Animiert werden nur Deckkraft, Farbe und Versatz. Frames werden nur angefordert, solange etwas animiert (0 % CPU im Ruhezustand bleibt Pflicht).

## 7. Komponenten (nur was gebraucht wird)

| Komponente | Varianten / Zustände | erster Einsatz |
|---|---|---|
| `Button` | primary · secondary · ghost · icon; hover · pressed · disabled · loading | Spielen, Anmelden, Erneut versuchen |
| `NavItem` | normal · hover · aktiv · fokussiert | Sidebar |
| `Pill` | Instanz (Thumbnail+Name), Aktivität (Ring+%), Account (Avatar+Name+Status) | Topbar |
| `Card` | news-feature · news-compact · empty · error | News, Leere Seiten |
| `Skeleton` | Zeile · Block · Avatar, Shimmer | News, Account, Instanzen |
| `Menu` | Account-Menü (Profil, Abmelden – getrennt, Abmelden zuletzt) | Account-Chip |
| `Tooltip` | Icon-Buttons ohne Text | „+“, Optionen |
| `Toast` | info · success · error; 4 s, nicht fokusstehlend; **unten rechts über der News-Spalte** (nie über Skin, Nametag oder Inline-Fehlern) | Skin gespeichert, Fehler im Hintergrund |
| `EmptyState` | Icon im Kreis, Titel, Satz, optional Aktion | Bereiche ohne Inhalt |
| `Dialog` | Login-Ablauf, Bestätigungen | Phase 7 |
| `Toggle` | an/aus mit Label | Einstellungen |

Bewusst **nicht**: Glow-Rahmen, Partikel, animierter Hintergrund, Server-Banner, Benachrichtigungsglocke, Social-Buttons, zweite Navigationsebene.

## 8. Zustände (Pflicht für jede datengetriebene Komponente)

| Bereich | Leer | Lädt | Fehler |
|---|---|---|---|
| Account | „Mit Microsoft anmelden“-Pille | Avatar-/Name-Skeleton | Pille mit Warn-Icon „Sitzung abgelaufen – erneut anmelden“ |
| Instanzen (Profile) | Karte „Noch keine Instanzen“, Aktion in der Kartenkopfzeile | Karten-Skeletons, Erstellen deaktiviert | Toast, Liste bleibt bedienbar |
| Instanzinhalte | Pro Kategorie eigener Satz + Aktion („Noch keine Mods“ → „Mods hinzufügen“); Vanilla/Forge-Shader/fehlende Welt erklären, warum nichts geht | Zeilen-Skeletons | Toast „Änderung nicht möglich“ (z. B. Spiel läuft noch) |
| Modrinth-Browser | „Keine Treffer“ + „Ohne Versionsfilter suchen“ | 5 Ergebnis-Skeletons, „Mehr laden“ statt Endlos-Scroll | „Modrinth nicht erreichbar“ + „Erneut versuchen“; Install-Fehler direkt an der Karte |
| Bühne (Start) | Steve, Nametag ausgeblendet, Button „Anmelden, um zu spielen“; angemeldet ohne Instanz: „Zu den Instanzen“ | Skin-Silhouette + dezenter Shimmer | Steve + kleiner Hinweis unter dem Button |
| News | „Noch keine Neuigkeiten“ (Icon, Satz) | 1 Feature- + 3 Kompakt-Skeletons | „News konnten nicht geladen werden“ + „Erneut versuchen“, zuletzt gecachte News bleiben sichtbar |
| Spielen | – | Button zeigt Fortschritt „Wird vorbereitet … 42 %“ | Inline-Fehler unter dem Button mit Ursache + Lösung; ist die Lösung „neu anmelden“, **wird der Button selbst zu „Erneut anmelden“** (eine Hauptaktion) |

### Astra Mods und Updates (ab 0.7.1)
- **Erstellen/Import:** Frage „Möchtest du wichtige Astra Mods hinzufügen?“ als Ja/Nein-Segment (Ja vorausgewählt), darunter je Mod eine ruhige Zeile mit Status („Wird hinzugefügt“, „Benötigt Fabric oder Quilt“). Seit 1.1.0 gibt es keine angekündigten Mods mehr (Astra Visuals ist da).
- **Mod-Updates:** in der Mod-Zeile eine kleine getönte Pille (Pfeil-nach-oben + neue Versionsnummer, Tooltip „Auf … aktualisieren“); während des Updates Ring + „Wird aktualisiert …“. Über der Liste ein Hinweis „Für N Mods gibt es Updates“ mit „Alle aktualisieren“. Fehler als Toast, die alte Datei bleibt erhalten.
- **Abhängigkeiten:** schon installierte, passende Abhängigkeiten werden nicht erfragt; in der Bestätigung erscheinen sie als „Bereits installiert“ (Haken). Passt eine installierte nicht, steht der Grund in einer Warnkarte mit „Ersetzen und installieren“ / „Ohne Ersetzen“.

### Mods, Skins, Capes (ab 0.9.0)
- **Mods:** Seite mit Suchfeld (Lupe im Feld, 300 ms Entprellung), darunter eine Filterzeile aus Auswahllisten (Modloader, Minecraft-Version, Kategorie – Listen kommen von Modrinth) und rechts „Sortieren“; aktive Filter lassen sich mit × zurücksetzen. Ergebnisse als 2-spaltiges Kartenraster: Icon, Name, „von Autor“, zwei Zeilen Beschreibung, Loader-Chips + Versionsbereich („1.16.5 – 26.3“), Downloads + „Aktualisiert …“, Hauptaktion **„Installieren“** (Download-Symbol: sagt, was passiert; „Hinzufügen“ war ungenau). „Mehr laden“ statt Endlos-Scroll.
- **„Zu welcher Instanz hinzufügen?“:** Dialog mit Mod-Kopf und einer Zeile pro Instanz. Der Zustand steht in Worten rechts: „Installieren“, „Installiert“ (Haken, nicht wählbar), „Update auf …“ (Pfeil, wählbar), „Nicht kompatibel“ + Grund (gedämpft, nicht wählbar), „Wird geprüft …“, „Wird installiert … 42 %“. Nichts wird automatisch gewählt. Abhängigkeiten/Konflikte zeigen dieselbe Bestätigung wie im Instanz-Browser. Ohne Instanz: Hinweis + „Instanz erstellen“ (führt zu Profile).
- **Skins:** links eine Karte mit 3D-Vorschau (ziehen zum Drehen), Name, Classic/Slim-Segment, „Aktivieren“ (setzt den Skin über Mojang auf dem Konto) bzw. „Aktiv auf deinem Konto“; „Aus Bibliothek entfernen“ dezent mit Rückfrage. Rechts die Bibliothek als 4-spaltiges Raster aus Pixel-Vorderansichten; „Aktiv“ steht als Text mit Haken, ausgewählt = violette Kontur. Ist der Kontoskin nicht in der Bibliothek, bietet ein Hinweis „Speichern“ an.
- **Capes:** links die 3D-Vorschau mit dem eigenen Skin in Rückansicht und dem gewählten Cape, Name, Beschreibung, „Cape anlegen“ / „Cape ablegen“; unten ehrlich, wo es sichtbar ist (Fabric + Cape Provider + Astra Capes; Forge/NeoForge nur in der Vorschau). Rechts Kategorie-Segmente + Suche und ein 3-spaltiges Raster (Außenseite des Capes in Pixeln, Name, Zustand in Worten: „Angelegt“, „Nicht freigeschaltet“ mit Schloss, sonst Kategorie).
- **3D:** ein Renderer für Start, Skins und Capes; das Cape ist ein Quader 10 × 16 × 1 am Rücken, leicht nach hinten geneigt, mit eigener Textur (64 × 32 oder HD). Pro Seite nur eine 3D-Ansicht, Raster sind 2D – kein GPU-Aufwand im Leerlauf.

### Instanzen (ab 0.7.0)
- **Ort:** ausschließlich Profile. Übersicht = Kartenraster (3 Spalten, Thumbnail-Verlauf stabil pro Instanz, Name, „Loader · Version“, „N Mods · Gespielt vor …“). Eine Hauptaktion: „Neue Instanz erstellen“.
- **Dialoge:** zentriert über abgedunkelter App (`scrim`), Schließen-X + Esc, Klick auf den Hintergrund schließt nicht (keine verlorenen Eingaben). Erstellen in zwei Schritten mit Schrittanzeige; inkompatible Loader sind sichtbar, aber gesperrt, mit Grund darunter.
- **Instanzansicht:** „← Profile“ oben links (Sidebar bleibt auf Profile; erneuter Klick auf Profile führt zur Übersicht), Kopf mit Spielen (primär), Einstellungen, Ordner. Kategorien als Segment-Control mit Anzahl, Suchfeld, „… hinzufügen“ folgt der Kategorie.
- **Zerstörerisch** (Entfernen, Instanz löschen): immer Bestätigung, Umrandung im Fehlerton – nie ein gefüllter roter Button.

### Erkenntnisse aus dem Mockup-Review
- Toast oben rechts auf der Bühne verdeckte den Nametag, unten links den Inline-Fehler → feste Position unten rechts über der News-Spalte.
- Ein Button im Button (Account-Chip + Menü) ist ungültig → Chip ist Auslöser, Menü ein eigenes Overlay (`stack`).
- Seitenwechsel-Einblendung 260 ms ist spürbar, aber nicht träge; kürzer wirkt hektisch, länger verzögert.

## 9. Fenster

Native Windows-Titelleiste, per DWM (`DWMWA_USE_IMMERSIVE_DARK_MODE`, `DWMWA_CAPTION_COLOR`) in `surface.sidebar` eingefärbt.
Gegen ein komplett rahmenloses Fenster entschieden: Das kostet Snap-Layouts, Aero-Snap-Verhalten und Barrierefreiheit der Systemknöpfe und erfordert eigenes Resize-Handling – viel Code für wenig Gewinn.

## 10. Code-Struktur (aus der Graphify-Analyse)

Graphify zeigt `App` als Gottobjekt (15 Kanten), alle Bereiche in einer Community. Mit Zuständen pro Bereich würde `Message` explodieren. Deshalb:

```
crates/astra-app/src/
├─ main.rs, app.rs        App hält Unterzustände, leitet Nachrichten weiter
├─ theme.rs               Tokens + Stile (bleibt Quelle der Wahrheit)
├─ motion.rs              Motion-Tokens + kleine Hilfe um iced::Animation
├─ widget/                zustandslose Bausteine: button, pill, card, skeleton, empty, icon
└─ view/                  Bereiche: sidebar, topbar, stage, news (+ eigener State/Message nur wo nötig)
```
Regel (Ponytail): Ein Bereich bekommt eigenen State/Message erst, wenn er eigene Daten lädt (news, account, instances). Rein darstellende Teile bleiben Funktionen.

## 11. Technische Machbarkeit (iced 0.14, geprüft)

| Bedarf | iced | Lösung |
|---|---|---|
| Animationen | ✅ `Animation` (easing, duration) + `window::frames` | nur während Animation abonnieren |
| Ebenen/Overlays | ✅ `stack`, `opaque`, `float`, `tooltip`, `mouse_area` | Menüs, Toasts, Hover-Anheben |
| Schatten | ✅ `Shadow { offset, blur_radius }` | E1/E2 |
| Icons | ✅ `svg` Feature | Lucide (ISC), eingefärbt per Stil |
| Bilder | ✅ `image` Feature | News, Hintergrund, Thumbnails |
| Titelleiste | ✅ `window::raw_id` → HWND → DWM | 1 API-Aufruf |
| Backdrop-Blur | ❌ | Glas über weichem, statischem Bild |
| Radialer Verlauf | ❌ | im Hintergrundbild gebacken |
| Buchstabenabstand / OpenType | ❌ | keine Versal-Labels, keine Tabellenziffern nötig |

### Tastatur (ab 0.5.0)
Alles ist ohne Maus bedienbar (UI/UX Pro Max „Keyboard Navigation“, WCAG „Dragging Movements“):

| Tasten | Wirkung |
|---|---|
| Strg+1 … Strg+7 | Seite in Sidebar-Reihenfolge öffnen (Start … Einstellungen) |
| Strg+Tab / Strg+Umschalt+Tab | nächste / vorige Seite (mit Umlauf) |
| ← / → | Skin auf Start um 30° drehen (Alternative zum Ziehen) |
| Esc | Menü oder Meldung schließen |

iced 0.14 kann Buttons nicht per Tab fokussieren; globale Kürzel sind deshalb der Tastaturweg. Der Hinweis „Ziehen oder ← → zum Drehen“ unter dem Skin macht die Drehung auffindbar.

### 3D-Skin (ab 0.5.0)
Steve (abgemeldet) wird vom offiziellen Textur-Server geladen und gecacht – nie mitgeliefert. 4× MSAA, scharfe Pixel (Nearest), Haupt-/Füll-Licht plus dezentes violettes Randlicht, Überzug-Schicht mit Transparenz. Beim Laden dreht sich das Modell einmal sanft ein (900 ms), danach 0 % CPU/GPU im Ruhezustand. Bodenschatten wird aus der 3D-Projektion der Füße berechnet. Offline ohne Cache: flache Ersatzfigur mit Hinweis. Keine Idle-Animation (bräuchte Dauer-Frames).

### Erkenntnis aus der Umsetzung: lineare Farbmischung
iced/wgpu mischt Transparenz im **linearen** Farbraum, Browser in sRGB. CSS-Alphawerte für Overlays sehen in iced deutlich heller aus (6 % Weiß ≈ `#5E5E66` statt `#36303F`). In `theme.rs` stehen deshalb umgerechnete Werte (weiß: `linear(a)`, schwarz: `1 − (1 − a)^2,4`); ein Test vergleicht GPU- und CSS-Ergebnis. Neue Overlay-Farben immer so umrechnen.

## 12. Kosten/Nutzen (Ponytail)

Neu nötige Abhängigkeiten: nur iced-Features `svg`, `image`, `advanced` (Animation) + `windows`-Crate (DWM, wird für DPAPI in Phase 7 ohnehin gebraucht).
Assets: Logo-SVG (selbst gezeichnet), ~12 Lucide-Icons, 1 Hintergrundbild, Monocraft-Schrift (Phase 5).
Weggelassen: rahmenloses Fenster, eigene Blur-Shader, Partikel, Theme-Umschalter (es gibt nur Dunkel), Seitenübergänge zwischen allen Unterseiten (nur Crossfade).

### Astra Visuals im Spiel (ab 1.1.0)
- Gleiche Tokens wie der Launcher (`gui/Palette.java`): Base `#0B0814`, Sidebar `#0F0B1C`, Surface `#1D1733`, Akzent `#A78BFA`, Primär `#7C3AED`/`#6D28D9`, Text `#F3F0FF`/`#B3A9D4`/`#8F85B3`. Kein Glow, kein Neon, keine Verläufe auf Flächen.
- Aufbau: Sidebar mit 9×9-Pixel-Icon je Kategorie (nur solche mit echten Modulen, Zähler „aktiv/gesamt“) + „Allgemein“; rechts Kopf mit Titel, Untertitel, Suche (einfach tippen, Lupen-Icon) und „x von y aktiv“; darunter Filter-Chips „Alle / Aktiv / Aus“ und Modul-Karten (Radius 4 wie im Launcher) mit Schalter und Pfeil, aufklappbar für Regler, Auswahl-Chips und Farbfelder (9 geprüfte Farben statt freiem Picker). Leere Suche/Filter zeigt Grund und Vorschläge statt einer leeren Liste. Keine Emojis als Icons.
- 3D-Skins-Galerie (Button „Galerie“ an der Modul-Karte): links große Live-Vorschau der eigenen Figur (folgt der Maus), rechts Karten je Figur mit Farbpunkt ihres Leucht-Details und „Getragen“-Badge; „Anlegen“ (primär), „Ohne 3D-Skin“, Esc verwirft. Pfeiltasten + Enter bedienen sie ohne Maus. Karten werden bei wenig Platz kompakt (nur Name).
- Im Spiel nur leicht abgedunkelt, Spiel läuft weiter: Änderungen sind sofort in der Welt sichtbar. Animationen (Öffnen 200 ms, Schalter) abschaltbar unter „Allgemein“.
- HUD-Elemente: kleine Pillen (Surface 75 %, 1-px-Rand), Label in Akzentfarbe. Im HUD-Editor rasten Kanten an Rand, Mitte und anderen Elementen ein; Mausrad ändert die Größe.
