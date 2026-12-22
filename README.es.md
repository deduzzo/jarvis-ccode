<p align="center"><img src="crates/finestra/risorse/icona.svg" width="128" alt=""></p>

# Jarvis CCode (Jarvis Coordinated Code)

[Italiano](README.md) · [English](README.en.md) · **Español** · [Français](README.fr.md) · [Deutsch](README.de.md)

**Jarvis CCode** es una sala de control para agentes de programación (**Claude Code**, **Codex** y **Goose**): mantiene abiertas decenas de sesiones en una sola ventana, como un mosaico de terminales reales, y las confía a un **coordinador**. El coordinador es a su vez un agente, Claude Code o Codex a tu elección: las sigue todas, entiende cuál está parada y por qué, y la vuelve a poner en marcha. A ti te quedan solo las decisiones que importan.

Escrita íntegramente en **Rust** (GPUI para la ventana, alacritty_terminal para los terminales): ligera, rápida, sin Electron. Cada sesión puede ser Claude Code, Codex o Goose, con tu suscripción, un modelo en el Mac o un servidor de empresa: para el coordinador son todas iguales, con los mismos avisos y la misma mensajería entre instancias.

<p align="center"><img src="docs/immagini/mosaico.gif" width="900" alt="Doce sesiones de Claude Code en el mosaico de Jarvis CCode: trabajan, esperan un prompt, abren una vista previa del navegador y un mockup; el coordinador abre sesiones nuevas, propone prompts y manda a la pila las inactivas; una sesión pide un permiso"></p>

### El coordinador

- **Claude Code o Codex**, se cambia con un clic (⇄) en su barra. Usa tu suscripción, sin claves de API, y arranca con la voz nativa del programa elegido.
- **Sigue todas las sesiones**: para cada una lleva una ficha con la tarea, la actividad, un consejo y etiquetas, que se muestra en el mosaico.
- **Recibe avisos por sí solo** cuando una sesión hace una pregunta, se para con un error o termina un turno con problemas. Los finales de turno tranquilos llegan juntos en un resumen, para no interrumpirlo continuamente.
- **Vuelve a poner en marcha las sesiones paradas**: propone el prompt adecuado en la sesión, que arranca cuando pulsas «Invia».
- **Abre y cierra**: abre una sesión sobre otro proyecto cuando hace falta (si duda, te pregunta), manda a la pila y en espera las sesiones paradas y las reanuda desde la misma conversación.
- **Hace revisar el trabajo** por otros modelos: revisiones adversariales con Codex o GLM en los cambios delicados, revisiones de seguridad periódicas, control del uso de herramientas y skills. Los revisores trabajan en un sandbox sin acceso a las credenciales.
- **Nunca aprueba un permiso**: por diseño, ninguna sesión ni ningún coordinador puede hacerlo. Decides siempre tú.

### Agentes, modelos locales y servidores de empresa

Cada sesión arranca con el programa y el modelo que eliges en **Jarvis CCode → Nuova sessione con…** (la app está en italiano) (⇧⌘N). La ★ elige el de ⌘N.

- **Claude Code** con tu cuenta de Anthropic.
- **Codex** con tu cuenta de ChatGPT: los mismos hooks que Claude Code, así que los mismos avisos, permisos decididos por ti en el mosaico, preguntas entre sesiones y la conversación retomada tras la espera.
- **Goose** (Block, código abierto, en Rust): con el proveedor de su configuración o con tu suscripción de Claude. Es la opción para los modelos que Claude Code y Codex no usan: Ollama, servidores compatibles con OpenAI o Anthropic. Las acciones arriesgadas las confirma en su terminal.
- **IA local en el Mac** con [Unsloth Studio](https://unsloth.ai): el panel lista los modelos descargados, primero los cargados. Jarvis CCode carga el modelo optimizado (caché KV de 8 bits, un slot por sesión, visión apagada, prompt de sistema reducido: en las pruebas el primer prompt baja de 36.620 a 18.592 tokens y los turnos siguientes solo leen lo nuevo) y configura Claude Code solo para esa sesión, sin tocar la configuración global.
- **IA de empresa en un servidor**: das al coordinador la dirección, el modelo y la clave si la hay, y él guarda el perfil (para Claude Code o Goose) junto con un archivo de ajustes que también sirve fuera. Las claves quedan en archivos que solo tú puedes leer.

Con un modelo local o de empresa **el código lo escribe la sesión y el coordinador lo verifica**: propone la sesión con una primera tarea pequeña y verificable, que arranca solo con tu sí, recibe al momento cada final de turno, revisa el trabajo y da la siguiente directiva.

### El mosaico

- **Terminales reales**, hasta 30 sesiones a la vez: escribes directamente en ellos, y el que estás usando no se mueve.
- **Quien te necesita pasa al frente**: permisos y preguntas se elevan con los botones de respuesta; cada terminal muestra su estado (trabaja, espera un prompt, pide un permiso), los subagentes activos y los colgados.
- **Sesiones siempre vivas**: las mantiene un proceso aparte, el custodio, aunque cierres la ventana. Las paradas salen del mosaico, van a la pila y después a espera para liberar memoria.
- **Proyectos a mano**: ⌘K busca entre proyectos y sesiones; cada proyecto puede describirse en un archivo `REGIA.md`, y una sesión puede pedir abrir otro proyecto cuando el trabajo lo requiere.
- **Texto que se adapta** al número de terminales y a la ventana, con un factor ajustable.

### Sobre el mosaico

Con ⌘+clic sobre lo que aparece en un terminal:

- **archivo** → editor con números de línea, búsqueda y guardado;
- **imagen** → vista previa en grande;
- **enlace** → página dentro de Jarvis CCode, con un clic simple (en Linux y Windows: navegador, si lo pides);
- **comando** → terminal libre con el comando ya escrito, que solo arranca con tu Intro;
- **mockup** → una sesión te muestra las variantes de una página, tú apruebas, pides un cambio o lo aplazas, y la respuesta vuelve a la sesión.

### Y más

- **Recursos bajo control**: CPU y memoria del Mac y de cada sesión, procesos y subagentes olvidados (primero pregunta a la sesión, luego verifica), limpieza de los recursos Docker que quedan atrás.
- **Dictado** con transcripción en tiempo real, **temas** incluso por terminal, **efecto retro** fiel a cool-retro-term.
- **Actualización automática** desde GitHub, con verificación sha256 y vuelta a la versión anterior si la nueva no arranca. Firmada y notarizada por Apple.
- **Registro** de todo lo que hace, sin guardar nunca texto, teclas ni secretos.

La interfaz y la guía completa ([docs/guida.md](docs/guida.md), también en la app en **Aiuto → Guida di Jarvis CCode**, ⌘?) están en italiano.

## Instalación

1. Descarga `jarvis-ccode-X.Y.Z.dmg` de la [última release](https://github.com/deduzzo/jarvis-ccode/releases/latest).
2. Ábrelo, arrastra Jarvis CCode a la carpeta Aplicaciones y ábrela desde allí.

Necesita macOS 13 o posterior con [Claude Code](https://code.claude.com) instalado. Codex, GLM, Docker y SoX son opcionales.

Las versiones nuevas llegan solas: en la barra superior aparece «Jarvis CCode X disponibile · Aggiorna». La versión instalada está siempre en la barra: un clic abre las novedades ([CHANGELOG.md](CHANGELOG.md)).

## Desde el código fuente

Necesita Rust 1.100 o posterior (edición 2024): `rustup update stable`. Con un Rust más antiguo la compilación se detiene enseguida. En el Mac también necesita Xcode con el Metal Toolchain, que compila los shaders de la ventana: `xcodebuild -downloadComponent MetalToolchain`.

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

## Licencia

MIT: consulta [LICENSE](LICENSE).
