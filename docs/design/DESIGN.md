# Astra Client – Designrichtung „Immersive Stage“

Status: **Entwurf zur Freigabe.** Mockup: [`mockup.html`](mockup.html) (im Browser öffnen, Zustände oben umschaltbar).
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

```
┌──────────┬────────────────────────────────────────────────────────────┐
│ ✦ Astra  │ [▣ Survival][▣ Modded][+]          [⟳ 42 %]  [◉ Name ▾]   │ 64
│   Client ├─────────────────────────────────────────┬──────────────────┤
│          │                                         │ Neuigkeiten      │
│ ◧ Profile│              ┌ Spielername ┐            │ ┌──────────────┐ │
│ ⧉ Mods   │                 ▆▆▆▆                     │ │  Bild 16:9   │ │
│ ☺ Skins  │                 ████  (3D-Skin)          │ │ Titel        │ │
│ ⚑ Capes  │                 █  █                     │ └──────────────┘ │
│          │              ░░░░░░░░ Schatten           │ ▣ Titel · Datum  │
│          │          [   ▶  Spielen   ] [⋯]          │ ▣ Titel · Datum  │
│ ─────    │            Survival · Fabric 1.21.4      │                  │
│ ✓ 0.1.0  │                                         │                  │
│ ⚙ Einst. │                                         │                  │
└──────────┴─────────────────────────────────────────┴──────────────────┘
  240                       flexibel                         360
```

- **Sidebar 240** – solide Fläche, Logo-Zeile auf Topbar-Höhe, Navigation (40 px Zeilen, Icon 18 + Label), unten Update-Status (echte Version, Phase 6) und Einstellungen.
- **Topbar 64** – transparent über der Bühne. Links Instanz-Pillen (Thumbnail 24 px + Name, aktiv = Glasfläche), „+“ mit Tooltip. Rechts: Aktivitäts-Pille (nur sichtbar bei Downloads), Account-Chip (Kopf-Avatar 28 px, Name, Status-Punkt, Menü).
- **Bühne** – Hintergrundbild (vorgerendert: weiches Licht hinter dem Skin + sehr spärlicher Sternenstaub, statisch, ~150 KB WebP). Skin bei ~45 % Höhe, Nametag in Pixel-Schrift auf dunkler Plakette, elliptischer Bodenschatten. Darunter **Spielen** (52 px hoch) + Optionen-Icon-Button, darunter Instanz-Zeile.
- **News 360** – Glas-Panel, Kopf „Neuigkeiten“ + „vor 5 Min. aktualisiert“. Eine Feature-Karte (Bild 16:9, Tag, Titel, 2 Zeilen Auszug, Datum), danach kompakte Karten (Thumbnail 64 + Titel + Datum). Dünne Scrollbar.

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
| `Toast` | info · success · error; 4 s, nicht fokusstehlend; **unten rechts über der News-Spalte** (nie über Skin, Nametag oder Inline-Fehlern) | Update fertig, Fehler im Hintergrund |
| `EmptyState` | Icon im Kreis, Titel, Satz, optional Aktion | Bereiche ohne Inhalt |
| `Dialog` | Login-Ablauf, Bestätigungen | Phase 7 |
| `Toggle` | an/aus mit Label | Einstellungen |

Bewusst **nicht**: Glow-Rahmen, Partikel, animierter Hintergrund, Server-Banner, Benachrichtigungsglocke, Social-Buttons, zweite Navigationsebene.

## 8. Zustände (Pflicht für jede datengetriebene Komponente)

| Bereich | Leer | Lädt | Fehler |
|---|---|---|---|
| Account | „Mit Microsoft anmelden“-Pille | Avatar-/Name-Skeleton | Pille mit Warn-Icon „Sitzung abgelaufen – erneut anmelden“ |
| Instanzen | Pille „Erste Instanz erstellen“ | Pillen-Skeletons | Toast + Pille bleibt bedienbar |
| Bühne | Steve, Nametag ausgeblendet, Button „Anmelden, um zu spielen“ | Skin-Silhouette + dezenter Shimmer | Steve + kleiner Hinweis unter dem Button |
| News | „Noch keine Neuigkeiten“ (Icon, Satz) | 1 Feature- + 3 Kompakt-Skeletons | „News konnten nicht geladen werden“ + „Erneut versuchen“, zuletzt gecachte News bleiben sichtbar |
| Spielen | – | Button zeigt Fortschritt „Wird vorbereitet … 42 %“ | Inline-Fehler unter dem Button mit Ursache + Lösung; ist die Lösung „neu anmelden“, **wird der Button selbst zu „Erneut anmelden“** (eine Hauptaktion) |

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

## 12. Kosten/Nutzen (Ponytail)

Neu nötige Abhängigkeiten: nur iced-Features `svg`, `image`, `advanced` (Animation) + `windows`-Crate (DWM, wird für DPAPI in Phase 7 ohnehin gebraucht).
Assets: Logo-SVG (selbst gezeichnet), ~12 Lucide-Icons, 1 Hintergrundbild, Monocraft-Schrift (Phase 5).
Weggelassen: rahmenloses Fenster, eigene Blur-Shader, Partikel, Theme-Umschalter (es gibt nur Dunkel), Seitenübergänge zwischen allen Unterseiten (nur Crossfade).
