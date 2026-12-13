# Termi-Music

Escucha música desde la terminal, con listas propias, letras sincronizadas en grande y descargas para escuchar sin conexión.

Los reproductores de escritorio suelen ser navegadores envueltos en cientos de megas de RAM solo para poner una lista de fondo. Termi-Music resuelve eso en un binario de Rust de ~1 MB que usa `mpv` para sonar, YouTube Music como catálogo y tus archivos `.tsv` como biblioteca local. Corre en macOS y Linux, tanto con teclado como con ratón.

| Biblioteca y reproductor | Karaoke |
|---|---|
| ![Biblioteca, listas y reproductor con carátula](docs/img/biblioteca.png) | ![Modo karaoke a pantalla completa con letras grandes](docs/img/karaoke.png) |
| **Búsqueda** | **Temas y exportación** |
| ![Búsqueda en cinco pestañas](docs/img/busqueda.png) | ![Tema Gruvbox con el menú de exportación](docs/img/exportar.png) |

## Qué hace

- **Catálogo completo**: busca canciones, álbumes, artistas (con top canciones y discografía), playlists y videos desde cinco pestañas, o pega un enlace directo.
- **Cola real y radio**: encola canciones al final o para que suenen a continuación, reordena la cola, activa aleatorio sin perder el orden original, repite una pista o la cola entera y deja la radio automática cuando termina lo que estabas oyendo.
- **Audio cuidado**: normalización de volumen entre canciones (`dynaudnorm`), 6 presets de ecualizador aplicables en caliente desde `mpv`, silencio y temporizador de apagado.
- **Karaoke legible**: pantalla completa dedicada a la letra, con tipografía grande de tres filas, barrido progresivo suave y letras de `lrclib.net` guardadas en caché local. Si una canción no tiene tiempos sincronizados, estima el avance y te deja ajustarlo.
- **Carátulas en terminal**: miniaturas en bloques Unicode truecolor (`▀`), compatibles con `tmux` y cualquier terminal moderna.
- **Sin conexión**: descarga listas enteras en `.m4a` con progreso visible. Cuando una canción ya está en disco, se reproduce al instante sin volver a consultar YouTube. También puedes borrar descargas individuales o limpiar todo desde la app.
- **Trae y lleva tus listas**: importa playlists públicas de Spotify, Apple Music, YouTube y SoundCloud, o archivos `.csv`, `.m3u8`, `.json` y `.txt`. Exporta cualquier lista a CSV, M3U8, TXT, JSON o enlace de YouTube.
- **A tu gusto**: 8 temas que cambian bordes y colores de fuente, 5 idiomas (`es`, `en`, `pt`, `fr`, `it`) y guardado automático de tu configuración.

## Cómo funciona

![Arquitectura de Termi-Music](docs/diagramas/arquitectura.svg)

La interfaz está escrita con `ratatui` y nunca toca el audio directamente: arranca `mpv` en segundo plano y le habla por un socket IPC Unix. Mientras escuchas una canción, `yt-dlp` pre-resuelve en segundo plano el enlace de la siguiente para reducir la espera al cambiar de pista, y `ffmpeg` recorta las carátulas y empaqueta las descargas `.m4a`.

Tus listas viven como archivos de texto plano en `~/Music/listas/`, tus descargas en `~/Music/descargas/` y las preferencias en `~/.config/termi-music/`.

## Instalar

Necesitas Rust (`cargo`), `mpv`, `yt-dlp` y `curl`. `ffmpeg` es opcional, pero hace falta para ver carátulas y descargar en `.m4a`.

En **macOS**:

```bash
brew install mpv yt-dlp ffmpeg
```

En **Linux** (Debian / Ubuntu):

```bash
sudo apt install mpv ffmpeg curl
pipx install yt-dlp
```

Clona el proyecto y ejecuta el instalador:

```bash
git clone https://github.com/marcelopcx/termi-music.git
cd termi-music
sh install.sh
```

Queda instalado en `~/.local/bin/termi-music`. Ejecútalo con:

```bash
termi-music
```

### Si YouTube pide verificación

De vez en cuando YouTube bloquea peticiones anónimas de `yt-dlp` pidiendo confirmar que no eres un bot. Para resolverlo, indica tu navegador en `~/.config/yt-dlp/config` (tanto `mpv` como las descargas leen ese archivo solos):

```text
--cookies-from-browser firefox
```

Sirve también `chrome`, `brave`, `safari` o una ruta concreta de perfil (por ejemplo, para navegadores basados en Firefox como Zen).

## Uso

Todo se puede controlar con el ratón (listas, pestañas, botones y barras de progreso y volumen) o con el teclado. Dentro de la app, pulsa `?` en cualquier momento para ver todos los atajos.

Los más usados:

- `/` buscar música o pegar un enlace (`1`–`5` o `Tab` cambian de pestaña)
- `Enter` reproducir · `Espacio` pausar · `<` / `>` cambiar de pista · `←` / `→` avanzar o retroceder 5 s
- `e` añadir a la cola · `E` reproducir a continuación · `v` abrir la cola
- `f` marcar como favorita · `y` iniciar radio desde esa canción
- `l` abrir o cerrar karaoke (`z` / `c` ajustan el desfase ±0.5 s)
- `n` nueva lista · `r` renombrar · `D` eliminar · `F` filtrar canciones
- `d` descargar lista · `x` / `X` borrar descargas en la sección *Descargas*
- `I` importar lista de otra plataforma o archivo · `o` exportar lista
- `=` cambiar ecualizador · `N` normalizar volumen · `t` temporizador · `T` cambiar tema · `i` idioma

## Código

```text
src/
  main.rs        arranque, opciones CLI (--buscar, --version) y bucle principal
  app.rs         estado, cola de reproducción, atajos de teclado y ratón
  ui.rs          paneles, 8 temas, modales y vista de karaoke
  fuente.rs      tipografía grande de 3 filas para las letras
  mpv.rs         proceso mpv, comunicación IPC Unix y filtros de audio
  youtube.rs     búsqueda, artistas, álbumes, radio, prefetch y descargas
  medios.rs      letras (lrclib.net) y carátulas (ffmpeg) con caché local
  transferir.rs  importación y exportación de listas
  estado.rs      listas .tsv, favoritos, historial, offline y estado guardado
  idiomas.rs     textos en español, inglés, portugués, francés e italiano
docs/            diagrama de arquitectura y capturas
install.sh       compila en release e instala en ~/.local/bin/termi-music
```

## Licencia

[GNU AGPL v3](LICENSE). Puedes usarlo, modificarlo y compartirlo libremente; si distribuyes una versión modificada o la ofreces como servicio en red, debes publicar también tus cambios bajo la misma licencia.

---

<p align="center"><em>Dedicated to Javier Pérez (<a href="https://github.com/kaucrow">@kaucrow</a>)</em></p>
