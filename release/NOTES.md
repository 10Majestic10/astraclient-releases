## Astra Client {{VERSION}}

Die erste öffentliche Version: ein schneller Launcher für Minecraft: Java Edition unter Windows.

**Download:** [{{ZIP}}]({{URL}}) ({{SIZE}}) · Anleitung und SmartScreen-Hinweis: https://10majestic10.github.io/astraclient-releases/

**SHA-256:** `{{SHA256}}`

Prüfen in PowerShell: `Get-FileHash .\{{ZIP}} -Algorithm SHA256`

### Was drin ist
- Anmeldung mit dem Microsoft-Konto (offizieller Ablauf im Browser, Token verschlüsselt per Windows DPAPI)
- Instanzen: Vanilla, Fabric, Quilt, Forge, NeoForge; Import von `.mrpack`, Prism/MultiMC und CurseForge-Exporten
- Mods, Resourcepacks, Shader und Datapacks über Modrinth – mit Abhängigkeiten, Updates und Kompatibilitätsprüfung
- Astra Mods: Astra FPS Boost, Astra Capes und Astra Visuals 1.1.0 (Polarlicht als weicher Schleier über den Nachthimmel, Glühwürmchen-Schwarm, der dir sanft folgt, Lichtspur mit Funkelsternen, Sprung-Sigil, 3D-Skins mit Galerie, echte 3D-Messer (Butterfly mit klappenden Griffen, Karambit in fünf Designs; Modelle CC-BY-4.0, Credits im Mod), Blockrahmen, Zoom, eigenes Fadenkreuz, verschiebbares HUD, Cape-Physik: Capes schwingen weich nach und flattern beim Laufen; Menü im Pausenmenü) – beim Erstellen oder später in den Instanz-Einstellungen
- Skins mit 3D-Vorschau, News
- Capes (neu in 1.2.0): eine Sammlung von 57 Astra-Capes in elf Kategorien, 15 davon animiert – auch im Spiel. Galerie mit Suche, Kategorien, Sortierung, Filtern (animiert, statisch, Favoriten) und animierter 3D-Vorschau. Optional zeigt Cape Provider zusätzlich die Capes von OptiFine, MinecraftCapes, LabyMod und Cosmetica, Astra-Capes haben Vorrang. Freunde ohne Astra sehen dein Cape mit Cape Provider über eine kopierbare Konfigurationszeile. Der Mod „Capes“ kann keine fremden Dienste einbinden und zeigt Astra-Capes deshalb nicht an.
- Astra-Spieler erkennen (neu in 1.2.1): Wer ebenfalls mit Astra Client spielt, bekommt im Spiel ✦ Astra vor seinem Namen – im Nametag und in der Tabliste, auch auf Servern ohne Astra. Die Erkennung läuft über den Astra-Dienst und ist mit dem Mojang-Zertifikat des Spielers signiert, niemand kann sich als jemand anderes ausgeben. Übertragen wird nur „spielt gerade mit Astra“. Abschaltbar im Launcher (Capes → „Als Astra-Spieler erkennbar“) und in Astra Visuals (Spieler → Astra-Spieler). Bestehende Instanzen erhalten das aktualisierte Astra Visuals beim nächsten Start automatisch.
- Astra Clips (neu in 1.3.0): Besondere Momente rückwirkend speichern. Ist Clips eingeschaltet (Launcher → Clips), hält Astra beim Spielen die letzten Sekunden im Arbeitsspeicher bereit; ein Druck auf die Clip-Taste (Standard F8) speichert sie als MP4 mit Spielsound – ohne das Spiel anzuhalten. Länge 5 bis 120 Sekunden, Qualität, 30/60 FPS, Auflösung und Speicherort einstellbar; Warnung, wenn die Taste im Spiel schon belegt ist. Aufgenommen wird nur das Minecraft-Fenster und nur sein Ton – kein Mikrofon, keine anderen Programme, kein Upload. Die neue Seite „Clips“ zeigt alle Clips mit Vorschaubild, Länge, Datum und Instanz, mit Suche, Sortierung, Filter, Abspielen, Umbenennen und Löschen (Papierkorb). Mit Astra Visuals erscheint im Spiel „Clip gespeichert · 30 Sekunden · 18:42“. Standardmäßig aus.

### Hinweise
- Nicht signiert: Windows SmartScreen warnt beim ersten Start („Weitere Informationen“ → „Trotzdem ausführen“).
- Deine Daten liegen in `%LOCALAPPDATA%\AstraClient`, getrennt vom Programmordner.
