# Spike T02 – iced + shader-Widget

**Ergebnis: bestanden → iced 0.14.0 wird verwendet.**

## Getestet
- iced `=0.14.0` (Features: `wgpu`, `advanced`, `crisp`, `thread-pool`, `tokio`), wgpu 27.0.1, glam 0.30
- Eigener wgpu-Renderer im `shader`-Widget: Vertex/Index-Buffer, Uniforms, Textur, **eigener Tiefenpuffer**, Lambert + Rim-Licht
- `Primitive::render` (eigener Render-Pass) statt `draw`, weil `draw` den iced-Pass ohne Depth-Attachment teilt
- Drag-Rotation mit Trägheit; Frames werden nur per `Action::request_redraw()` angefordert

## Messwerte (Release-Build, Windows 11)
| Backend | Working Set | Private | Threads | CPU idle |
|---|---|---|---|---|
| Standard (Auto) | ~210 MB | ~227 MB | 60 | 0 ms / 5 s |
| Vulkan | 149 MB | 173 MB | 56 | 0 ms / 5 s |
| **DX12** | **109 MB** | **121 MB** | 44 | 0 ms / 5 s |

→ Render-on-demand funktioniert: im Leerlauf keine CPU-Last.
→ **Entscheidung: auf Windows DX12 fest einstellen** (Budget < 150 MB nur so erreichbar). Umsetzung in T07, z. B. `WGPU_BACKEND=dx12` vor dem Start setzen oder per iced-Renderer-Einstellung.

## Erkenntnisse für die Umsetzung
- Nearest-Sampling liefert scharfe Pixel (Screenshot geprüft).
- Kanten sind ohne MSAA stufig → T11: in eigene MSAA-Textur rendern und auflösen, dann ins Ziel komponieren.
- Tiefenpuffer muss die **ganze** Render-Target-Größe haben (`viewport.physical_size()`), Viewport des Passes auf die Widget-Bounds × Scale-Factor setzen, Scissor auf `clip_bounds`.
- `shader::Program::update` bekommt `iced::Event`; Trägheit läuft über `window::Event::RedrawRequested`.
- Velocity ist pro Frame, nicht pro Zeit → in T11 zeitbasiert machen (unterschiedliche Bildwiederholraten).

## Offen
- Manueller Test der Maus-Drehung durch den Nutzer (Fenster lief nach dem Spike weiter).
