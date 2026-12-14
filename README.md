# Termi-Music

Reproductor de música y karaoke para la terminal, con listas propias, letras sincronizadas en grande y descargas para escuchar sin conexión.

En lugar de abrir una aplicación de escritorio de cientos de megas de RAM solo para poner música de fondo, Termi-Music resuelve todo en un binario de Rust (~1 MB) con `ratatui`, `mpv` para sonar, YouTube Music como catálogo y archivos `.tsv` como biblioteca local. Funciona en macOS y Linux, con teclado y ratón.

| Biblioteca y reproductor | Karaoke |
|---|---|
| ![Biblioteca, listas y reproductor con carátula](docs/img/biblioteca.png) | ![Modo karaoke a pantalla completa con letras grandes](docs/img/karaoke.png) |
| **Búsqueda** | **Temas y exportación** |
| ![Búsqueda en cinco pestañas](docs/img/busqueda.png) | ![Tema Gruvbox con el menú de exportación](docs/img/exportar.png) |

## Instalación

### 1. Requisitos

- **Obligatorios**: Rust (`cargo`), `mpv`, `yt-dlp` y `curl`.
- **Opcional recomendado**: `ffmpeg` (necesario para carátulas en terminal y descargas en `.m4a`).

En **macOS**:

```bash
brew install mpv yt-dlp ffmpeg
```

En **Linux** (Debian / Ubuntu):

```bash
sudo apt install mpv ffmpeg curl
pipx install yt-dlp
```

### 2. Compilar e instalar

```bash
git clone https://github.com/marcelopcx/termi-music.git
cd termi-music
sh install.sh
```

Esto instala el binario en `~/.local/bin/termi-music`.

### 3. Abrir

```bash
termi-music
```

### Si YouTube pide verificación

De vez en cuando YouTube bloquea peticiones anónimas de `yt-dlp` pidiendo confirmar que no eres un bot. Para resolverlo, crea o edita `~/.config/yt-dlp/config` indicando tu navegador (tanto `mpv` como las descargas lo leen automáticamente):

```text
--cookies-from-browser firefox
```

También sirve `chrome`, `brave`, `safari` o la ruta de un perfil concreto (por ejemplo, navegadores basados en Firefox como Zen).

## Qué incluye

- **Catálogo completo**: busca canciones, álbumes, artistas (con top canciones y discografía), playlists y videos en cinco pestañas, o pega un enlace directo.
- **Cola real y radio**: encola canciones al final o para que suenen a continuación, reordena la cola, activa aleatorio sin perder el orden, repite pista o cola y deja la radio automática al terminar.
- **Karaoke en grande**: pantalla completa con tipografía grande de tres filas, barrido progresivo suave y letras de `lrclib.net` en caché local (con ajuste manual de desfase si hace falta).
- **Audio cuidado**: normalización de volumen entre canciones (`dynaudnorm`), 6 presets de ecualizador en caliente desde `mpv`, silencio y temporizador de apagado.
- **Carátulas en terminal**: miniaturas en bloques Unicode truecolor (`▀`), compatibles con `tmux` y cualquier terminal moderna.
- **Modo sin conexión**: descarga listas enteras en `.m4a` con progreso visible; si una canción ya está descargada suena al instante sin consultar YouTube. También puedes borrar descargas individuales o limpiar todo desde la app.
- **Importar y exportar listas**: importa playlists públicas de Spotify, Apple Music, YouTube y SoundCloud o archivos `.csv`, `.m3u8`, `.json` y `.txt`, y exporta cualquier lista a CSV, M3U8, TXT, JSON o enlace de YouTube.
- **A tu gusto**: 8 temas que cambian bordes y colores de fuente, 5 idiomas (`es`, `en`, `pt`, `fr`, `it`) y guardado automático de tu estado.

## Atajos

Todo se puede controlar también con el ratón (listas, pestañas, botones y barras de progreso y volumen). Pulsa **`?`** dentro de la app para ver todos los atajos en cualquier momento.

### Reproducción y cola

| Tecla | Acción |
|---|---|
| `Enter` | Reproducir la canción seleccionada |
| `Espacio` | Pausar o reanudar |
| `<` / `>` | Pista anterior / siguiente |
| `←` / `→` | Retroceder o avanzar 5 segundos |
| `e` / `E` | Añadir a la cola / Reproducir a continuación |
| `v` | Abrir la vista de cola |
| `y` | Iniciar radio automática desde la canción actual |

### Biblioteca, búsqueda y listas

| Tecla | Acción |
|---|---|
| `/` | Buscar música o pegar un enlace (`1`–`5` o `Tab` cambian de pestaña) |
| `f` | Marcar o quitar de favoritos |
| `n` / `r` / `D` | Nueva lista / Renombrar lista / Eliminar |
| `F` | Filtrar canciones dentro de la lista actual |
| `I` | Importar lista desde otra plataforma o archivo |
| `o` | Exportar lista (CSV, M3U8, TXT, JSON o enlace) |

### Karaoke y descargas

| Tecla | Acción |
|---|---|
| `l` | Abrir o cerrar modo karaoke |
| `z` / `c` | Ajustar desfase de la letra (±0.5 s) |
| `d` | Descargar lista para escuchar sin conexión |
| `x` / `X` | Borrar descarga seleccionada / Borrar todas (en *Descargas*) |

### Audio, temas y generales

| Tecla | Acción |
|---|---|
| `=` | Cambiar preset de ecualizador (6 presets) |
| `N` | Activar o desactivar normalización de volumen |
| `t` | Configurar temporizador de apagado |
| `T` | Cambiar tema (8 temas) |
| `i` | Cambiar idioma (`es`, `en`, `pt`, `fr`, `it`) |
| `?` / `q` | Ayuda / Salir |

## Cómo funciona

![Arquitectura de Termi-Music](docs/diagramas/arquitectura.svg)

La interfaz está escrita en Rust con `ratatui` y delega el audio a `mpv` mediante un socket IPC Unix en segundo plano. Mientras escuchas una canción, `yt-dlp` pre-resuelve en paralelo el enlace de la siguiente para reducir la espera al cambiar de pista, y `ffmpeg` recorta las carátulas y empaqueta las descargas `.m4a`.

- **Listas de reproducción**: `~/Music/listas/` (archivos `.tsv`)
- **Descargas sin conexión**: `~/Music/descargas/`
- **Preferencias y estado**: `~/.config/termi-music/`

## Estructura del código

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
