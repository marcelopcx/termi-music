#!/usr/bin/env sh
# Compila e instala termi-music en ~/.local/bin/termi-music (macOS y Linux)
set -eu

DEST="${TERMI_MUSIC_BIN:-$HOME/.local/bin/termi-music}"

comprobar() {
  if ! command -v "$1" >/dev/null 2>&1; then
    printf '  ! Falta %s%s\n' "$1" "${2:+ ($2)}"
    return 1
  fi
  return 0
}

printf 'Comprobando dependencias...\n'
faltan=0
comprobar cargo "instala Rust desde https://rustup.rs" || faltan=1
comprobar mpv "brew install mpv  /  sudo apt install mpv" || faltan=1
comprobar yt-dlp "brew install yt-dlp  /  pipx install yt-dlp" || faltan=1
comprobar curl || faltan=1
comprobar ffmpeg "opcional, necesario para carátulas y descargas m4a" || true

if [ "$faltan" -ne 0 ]; then
  printf '\nInstala las dependencias obligatorias y vuelve a ejecutar este script.\n' >&2
  exit 1
fi

printf '\nCompilando termi-music (release)...\n'
cargo build --release

mkdir -p "$(dirname "$DEST")"
# Eliminar antes de copiar evita SIGKILL por caché de firma en Apple Silicon
rm -f "$DEST"
cp target/release/termi-music "$DEST"
chmod +x "$DEST"

printf '\n✔ Instalado en %s\n' "$DEST"

case ":$PATH:" in
  *":$(dirname "$DEST"):"*) ;;
  *)
    printf '\nAñade %s a tu PATH para ejecutar `termi-music` desde cualquier carpeta:\n' "$(dirname "$DEST")"
    printf '  export PATH="%s:$PATH"\n' "$(dirname "$DEST")"
    ;;
esac
