<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode

[Italiano](README.md) · [English](README.en.md) · **Español** · [Français](README.fr.md) · [Deutsch](README.de.md)

Jarvis CCode es una app para Mac que reúne todas tus sesiones de **Claude Code** en una sola ventana: un mosaico de terminales reales que pone delante la sesión que espera tu decisión.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Doce sesiones de Claude Code en el mosaico de Jarvis CCode: trabajan, esperan un prompt, abren una vista previa del navegador y un mockup; el coordinador abre sesiones nuevas, propone prompts y manda a la pila las inactivas; una sesión pide un permiso"></p>

- **Mosaico de terminales reales**: escribes directamente en ellos; la tesela en la que escribes no se mueve.
- **Permisos y preguntas en primer plano**, con botones para las respuestas. Ninguna sesión aprueba nada sola: siempre decides tú.
- **Sesiones siempre vivas**: las mantiene un proceso aparte, el custodio, aunque cierres la ventana. Las sesiones paradas salen del mosaico y, al rato, pasan a reposo para liberar memoria; se reanudan desde la misma conversación.
- **Coordinador** (Claude o ChatGPT/Codex): sigue las sesiones, aconseja, les escribe y propone abrir proyectos, también por voz.
- **Revisiones con otros modelos**: adversariales con Codex o GLM, de seguridad periódicas con GLM, y sobre el uso de herramientas y skills. Los revisores trabajan en un sandbox sin acceso a credenciales.
- **Editor, imágenes, maquetas y terminal libre** sobre el mosaico, con ⌘+clic desde un terminal.
- **Dictado** con transcripción en tiempo real, temas, efecto retro por terminal, limpieza de Docker y uso de recursos.
- **Actualización automática** desde las releases de GitHub, con verificación sha256 y vuelta a la versión anterior si la nueva no arranca.

La interfaz y la guía completa ([docs/guida.md](docs/guida.md), también en la app en **Aiuto → Guida di Jarvis CCode**, ⌘?) están en italiano.

## Instalación

1. Descarga `jarvis-ccode-X.Y.Z.dmg` de la [última release](https://github.com/deduzzo/jarvis-ccode/releases/latest).
2. Ábrelo, arrastra Jarvis CCode a la carpeta Aplicaciones y ábrela desde allí.

Necesita macOS 13 o posterior con [Claude Code](https://code.claude.com) instalado. Codex, GLM, Docker y SoX son opcionales.

Las versiones nuevas llegan solas: en la barra superior aparece «Jarvis CCode X disponibile · Aggiorna». La versión instalada está siempre en la barra: un clic abre las novedades ([CHANGELOG.md](CHANGELOG.md)).

## Desde el código fuente

Necesita Rust (edición 2024).

```sh
cargo test --workspace              # todas las pruebas
./crates/finestra/impacchetta.sh    # crea target/Jarvis CCode.app
./crates/finestra/installa.sh       # la instala en /Applications (con Jarvis CCode cerrada)
```

### Publicar una versión

```sh
./crates/finestra/rilascia.sh 0.2.0
```

Las novedades se escriben sobre la marcha en [CHANGELOG.md](CHANGELOG.md), bajo `## [Unreleased]`, en el mismo commit que el código. El script las convierte en la versión nueva con fecha y hora, las usa como notas de la release, sube la versión, ejecuta todas las pruebas, empaqueta, hace commit y tag y publica la release en GitHub con `jarvis-ccode-0.2.0.dmg` (para descargar) y `jarvis-ccode-0.2.0.zip` con `.sha256` (lo que busca la actualización automática). Con un certificado Developer ID en el llavero, la app y la imagen de disco se firman para su distribución. Necesita `gh` autenticado. Si algo falla antes del commit, no se publica nada.

## Estructura

| Carpeta | Contenido |
| --- | --- |
| `crates/finestra` | La app: ventana, mosaico, superposiciones, ajustes, actualizaciones (GPUI) |
| `crates/custode` | El custodio: sesiones y terminales (alacritty_terminal), hooks, coordinador, revisiones, limpieza de Docker; el comando `regia` que usan las sesiones |
| `crates/protocollo` | Mensajes entre ventana y custodio (JSON sobre socket Unix), registro |
| `crates/mosaico` | Disposición de las teselas |
| `docs` | Guía, especificación, decisiones e informes de pruebas |

## Registro e informes de errores

Jarvis CCode escribe un registro en `~/Library/Logs/jarvis-ccode/`: tipo y número de los mensajes, nunca el texto, las teclas ni los secretos. Adjúntalo cuando informes de un problema.
