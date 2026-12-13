//! Textos de la interfaz. La clave es el texto en español.
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

const CODIGOS: [&str; 5] = ["es", "en", "pt", "fr", "it"];
const NOMBRES: [&str; 5] = ["Español", "English", "Português", "Français", "Italiano"];
static ACTUAL: AtomicUsize = AtomicUsize::new(0);

fn archivo() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config/termi-music/idioma")
}

/// Idioma guardado; si no hay, el del sistema; si no, español.
pub fn iniciar() {
    let codigo = fs::read_to_string(archivo())
        .ok()
        .or_else(|| std::env::var("LANG").ok())
        .unwrap_or_default();
    let i = CODIGOS
        .iter()
        .position(|c| codigo.starts_with(c))
        .unwrap_or(0);
    ACTUAL.store(i, Ordering::Relaxed);
}

pub fn codigo() -> &'static str {
    CODIGOS[ACTUAL.load(Ordering::Relaxed)]
}

/// Pasa al siguiente idioma, lo guarda y devuelve su nombre.
pub fn siguiente() -> &'static str {
    let i = (ACTUAL.load(Ordering::Relaxed) + 1) % CODIGOS.len();
    ACTUAL.store(i, Ordering::Relaxed);
    let a = archivo();
    if let Some(d) = a.parent() {
        let _ = fs::create_dir_all(d);
    }
    let _ = fs::write(a, CODIGOS[i]);
    NOMBRES[i]
}

pub fn t(es: &'static str) -> &'static str {
    match ACTUAL.load(Ordering::Relaxed) {
        0 => es,
        i => TEXTOS.iter().find(|f| f[0] == es).map_or(es, |f| f[i]),
    }
}

#[rustfmt::skip]
const TEXTOS: &[[&str; 5]] = &[
    ["No pude buscar. Revisa la conexión o ejecuta: brew upgrade yt-dlp", "Search failed. Check your connection or run: brew upgrade yt-dlp", "Falha na busca. Verifique a conexão ou execute: brew upgrade yt-dlp", "Échec de la recherche. Vérifiez la connexion ou lancez : brew upgrade yt-dlp", "Ricerca fallita. Controlla la connessione o esegui: brew upgrade yt-dlp"],
    ["♪ Buscando la letra…", "♪ Looking for lyrics…", "♪ Procurando a letra…", "♪ Recherche des paroles…", "♪ Ricerca del testo…"],
    ["La lista está vacía: pulsa / para buscar y añadir canciones", "Empty playlist: press / to search and add songs", "Lista vazia: pressione / para buscar e adicionar músicas", "Liste vide : appuyez sur / pour chercher et ajouter", "Lista vuota: premi / per cercare e aggiungere brani"],
    ["No se pudo reproducir esa canción", "Could not play that song", "Não foi possível tocar essa música", "Impossible de lire ce titre", "Impossibile riprodurre il brano"],
    ["Sin resultados", "No results", "Sem resultados", "Aucun résultat", "Nessun risultato"],
    ["No encontré letra para esta canción", "No lyrics found for this song", "Sem letra encontrada para esta música", "Aucune parole trouvée pour ce titre", "Nessun testo trovato per questo brano"],
    ["No pude guardar", "Could not save", "Não foi possível salvar", "Enregistrement impossible", "Impossibile salvare"],
    ["La lista está vacía", "The playlist is empty", "A lista está vazia", "La liste est vide", "La lista è vuota"],
    ["✓ Enlace copiado al portapapeles", "✓ Link copied to clipboard", "✓ Link copiado", "✓ Lien copié", "✓ Link copiato"],
    ["No pude copiar el enlace", "Could not copy the link", "Não foi possível copiar o link", "Impossible de copier le lien", "Impossibile copiare il link"],
    ["Nombre no válido", "Invalid name", "Nome inválido", "Nom non valide", "Nome non valido"],
    ["Ya existe una lista con ese nombre", "A playlist with that name exists", "Já existe uma lista com esse nome", "Une liste porte déjà ce nom", "Esiste già una lista con questo nome"],
    ["Primero crea una lista (esc y luego n)", "Create a playlist first (esc, then n)", "Crie uma lista primeiro (esc e n)", "Créez d'abord une liste (esc puis n)", "Crea prima una lista (esc poi n)"],
    ["✓ Añadidas a", "✓ Added to", "✓ Adicionadas a", "✓ Ajoutés à", "✓ Aggiunti a"],
    ["Quitada", "Removed", "Removida", "Retiré", "Rimosso"],
    ["Biblioteca", "Library", "Biblioteca", "Bibliothèque", "Libreria"],
    ["Favoritos", "Favorites", "Favoritos", "Favoris", "Preferiti"],
    ["Recientes", "Recent", "Recentes", "Récents", "Recenti"],
    ["Descargas", "Downloads", "Downloads", "Téléchargements", "Download"],
    ["Canciones", "Songs", "Músicas", "Titres", "Brani"],
    ["Álbumes", "Albums", "Álbuns", "Albums", "Album"],
    ["Artistas", "Artists", "Artistas", "Artistes", "Artisti"],
    ["Playlists", "Playlists", "Playlists", "Playlists", "Playlist"],
    ["Videos", "Videos", "Vídeos", "Vidéos", "Video"],
    ["Sonando", "Now playing", "Tocando", "En lecture", "In riproduzione"],
    ["Nada sonando · elige una canción y pulsa enter", "Nothing playing · pick a song and press enter", "Nada tocando · escolha uma música e pressione enter", "Aucune lecture · choisissez un titre et entrée", "Niente in riproduzione · scegli un brano e invio"],
    ["Cargando canción…", "Loading song…", "Carregando música…", "Chargement…", "Caricamento…"],
    ["❚❚ pausa", "❚❚ paused", "❚❚ pausado", "❚❚ en pause", "❚❚ in pausa"],
    ["Buscando…  (esc cancela)", "Searching…  (esc cancels)", "Buscando…  (esc cancela)", "Recherche…  (esc annule)", "Ricerca…  (esc annulla)"],
    ["tocar", "play", "tocar", "lire", "play"],
    ["buscar", "search", "buscar", "chercher", "cerca"],
    ["nueva", "new", "nova", "créer", "nuova"],
    ["cola", "queue", "fila", "file", "coda"],
    ["letra", "lyrics", "letra", "paroles", "testo"],
    ["ayuda", "help", "ajuda", "aide", "aiuto"],
    ["salir", "quit", "sair", "quitter", "esci"],
    ["Karaoke  ·  z/c desfase  ·  l cerrar", "Karaoke  ·  z/c offset  ·  l close", "Karaokê  ·  z/c atraso  ·  l fechar", "Karaoké  ·  z/c décalage  ·  l fermer", "Karaoke  ·  z/c ritardo  ·  l chiudi"],
    ["Letra  ·  ↑/↓ desplazar  ·  l cerrar", "Lyrics  ·  ↑/↓ scroll  ·  l close", "Letra  ·  ↑/↓ rolar  ·  l fechar", "Paroles  ·  ↑/↓ défiler  ·  l fermer", "Testo  ·  ↑/↓ scorri  ·  l chiudi"],
    ["Pon una canción para ver su letra", "Play a song to see its lyrics", "Toque uma música para ver a letra", "Lancez un titre pour voir les paroles", "Avvia un brano per vedere il testo"],
    ["Nombre de la nueva lista", "New playlist name", "Nome da nova lista", "Nom de la nouvelle liste", "Nome della nuova lista"],
    ["Renombrar lista", "Rename playlist", "Renomear lista", "Renommer la liste", "Rinomina lista"],
    ["Buscar música o pegar enlace de YouTube", "Search music or paste YouTube link", "Buscar música ou colar link do YouTube", "Chercher ou coller un lien YouTube", "Cerca musica o incolla link YouTube"],
    ["Filtrar canciones", "Filter songs", "Filtrar músicas", "Filtrer les titres", "Filtra brani"],
    ["Radio", "Radio", "Rádio", "Radio", "Radio"],
    ["Aleatorio", "Shuffle", "Aleatório", "Aléatoire", "Casuale"],
    ["Repetir", "Repeat", "Repetir", "Répéter", "Ripeti"],
    ["Autoplay", "Autoplay", "Autoplay", "Lecture auto", "Autoplay"],
    ["Normalizar", "Normalize", "Normalizar", "Normaliser", "Normalizza"],
    ["Temporizador", "Sleep timer", "Temporizador", "Minuteur", "Timer"],
    ["Desactivado", "Off", "Desativado", "Désactivé", "Disattivato"],
    ["Al acabar pista", "End of track", "Ao fim da faixa", "Fin du titre", "Fine brano"],
    ["Encolada", "Queued", "Na fila", "En file", "In coda"],
    ["Sonará siguiente", "Playing next", "Toca a seguir", "À suivre", "Prossimo brano"],
    ["Añadida a Favoritos", "Added to Favorites", "Adicionada aos Favoritos", "Ajouté aux Favoris", "Aggiunto ai Preferiti"],
    ["Quitada de Favoritos", "Removed from Favorites", "Removida dos Favoritos", "Retiré des Favoris", "Rimosso dai Preferiti"],
    ["¿Eliminar esta lista? (s/enter confirma · esc cancela)", "Delete this playlist? (y/enter confirms · esc cancels)", "Excluir esta lista? (s/enter confirma · esc cancela)", "Supprimer cette liste ? (o/entrée · esc)", "Eliminare questa lista? (s/invio · esc)"],
    ["Lista eliminada", "Playlist deleted", "Lista excluída", "Liste supprimée", "Lista eliminata"],
    ["Lista renombrada", "Playlist renamed", "Lista renomeada", "Liste renommée", "Lista rinominata"],
    ["Atajos de teclado y controles", "Keyboard shortcuts & controls", "Atalhos de teclado e controles", "Raccourcis clavier et contrôles", "Scorciatoie da tastiera e controlli"],
    ["Plano", "Flat", "Plano", "Plat", "Piatto"],
    ["Graves", "Bass Boost", "Graves", "Basses", "Bassi"],
    ["Vocal", "Vocal", "Vocal", "Vocal", "Vocale"],
    ["Acústico", "Acoustic", "Acústico", "Acoustique", "Acustico"],
    ["Electrónica", "Electronic", "Eletrônica", "Électronique", "Elettronica"],
    ["Noche", "Night", "Noite", "Nuit", "Notte"],
    ["Pulsa / para buscar música o pega un enlace", "Press / to search music or paste a link", "Pressione / para buscar ou cole um link", "Appuyez sur / pour chercher ou coller un lien", "Premi / per cercare o incolla un link"],
    ["Buscar canción, álbum, artista o URL", "Search song, album, artist or URL", "Buscar música, álbum, artista ou URL", "Chercher titre, album, artiste ou URL", "Cerca brano, album, artista o URL"],
    ["Buscar álbum", "Search album", "Buscar álbum", "Chercher un album", "Cerca album"],
    ["Cambiar tema", "Switch theme", "Trocar tema", "Changer le thème", "Cambia tema"],
    ["Ver todos los atajos", "Show all shortcuts", "Ver todos os atalhos", "Afficher les raccourcis", "Mostra scorciatoie"],
    ["Idioma", "Language", "Idioma", "Langue", "Lingua"],
    ["Reproducción", "Playback", "Reprodução", "Lecture", "Riproduzione"],
    ["Espacio / p", "Space / p", "Espaço / p", "Espace / p", "Spazio / p"],
    ["Play / Pausa", "Play / Pause", "Tocar / Pausar", "Lecture / Pause", "Play / Pausa"],
    ["Siguiente / Anterior pista (reinicia si >4s)", "Next / Previous track (restarts if >4s)", "Próxima / anterior (reinicia se >4s)", "Suivant / Précédent (redémarre si >4s)", "Brano dopo / prima (riavvia se >4s)"],
    ["Retroceder / Adelantar 5s  (Shift: ±15s)", "Seek back / forward 5s  (Shift: ±15s)", "Voltar / Avançar 5s  (Shift: ±15s)", "Reculer / Avancer 5s  (Shift : ±15s)", "Indietro / Avanti 5s  (Shift: ±15s)"],
    ["Volumen ±5%  ·  Silenciar (Mute)", "Volume ±5%  ·  Mute", "Volume ±5%  ·  Silenciar", "Volume ±5%  ·  Muet", "Volume ±5%  ·  Muto"],
    ["Aleatorio (Shuffle) · Repetir (∞/1) · Autoplay", "Shuffle · Repeat (∞/1) · Autoplay", "Aleatório · Repetir (∞/1) · Autoplay", "Aléatoire · Répéter (∞/1) · Lecture auto", "Casuale · Ripeti (∞/1) · Autoplay"],
    ["Ecualizador (6 presets) · Normalizar volumen", "Equalizer (6 presets) · Normalize volume", "Equalizador (6 presets) · Normalizar volume", "Égaliseur (6 préréglages) · Normaliser", "Equalizzatore (6 preset) · Normalizza"],
    ["Temporizador de apagado (15/30/45/60m / fin pista)", "Sleep timer (15/30/45/60m / end of track)", "Temporizador (15/30/45/60m / fim da faixa)", "Minuteur (15/30/45/60m / fin du titre)", "Timer (15/30/45/60m / fine brano)"],
    ["Descubrimiento y Búsqueda", "Discovery & Search", "Descoberta e Busca", "Découverte et recherche", "Scoperta e ricerca"],
    ["Buscar (Canciones/Álbumes/Artistas/Playlists/Videos) o pegar URL", "Search (Songs/Albums/Artists/Playlists/Videos) or paste URL", "Buscar (Músicas/Álbuns/Artistas/Playlists/Vídeos) ou colar URL", "Chercher (titres/albums/artistes/playlists/vidéos) ou URL", "Cerca (brani/album/artisti/playlist/video) o incolla URL"],
    ["Cambiar pestaña de búsqueda al instante", "Jump between search tabs", "Trocar de aba da busca", "Changer d'onglet de recherche", "Cambia scheda di ricerca"],
    ["Iniciar Radio de YouTube Music desde esta canción", "Start YouTube Music Radio from this song", "Iniciar Rádio do YouTube Music a partir desta música", "Lancer la radio YouTube Music depuis ce titre", "Avvia Radio di YouTube Music da questo brano"],
    ["Añadir a la cola / Reproducir siguiente (Play Next)", "Add to queue / Play next", "Pôr na fila / Tocar a seguir", "Ajouter à la file / Lire ensuite", "Aggiungi alla coda / Riproduci dopo"],
    ["Biblioteca y Cola", "Library & Queue", "Biblioteca e Fila", "Bibliothèque et file", "Libreria e coda"],
    ["Cambiar foco Biblioteca ↔ Contenido", "Switch focus Library ↔ Content", "Alternar foco Biblioteca ↔ Conteúdo", "Focus Bibliothèque ↔ Contenu", "Sposta focus Libreria ↔ Contenuto"],
    ["Añadir / Quitar de ♥ Favoritos", "Add / Remove from ♥ Favorites", "Adicionar / Remover dos ♥ Favoritos", "Ajouter / Retirer des ♥ Favoris", "Aggiungi / Rimuovi dai ♥ Preferiti"],
    ["Filtrar canciones en vivo dentro de la lista", "Live-filter songs in the list", "Filtrar músicas na lista", "Filtrer les titres de la liste", "Filtra i brani nella lista"],
    ["Nueva lista · Renombrar · Eliminar (en Biblioteca)", "New playlist · Rename · Delete (in Library)", "Nova lista · Renomear · Excluir (na Biblioteca)", "Nouvelle liste · Renommer · Supprimer", "Nuova lista · Rinomina · Elimina (Libreria)"],
    ["Subir / Bajar / Quitar canción (lista o cola)", "Move up / down / Remove (list or queue)", "Subir / Descer / Remover (lista ou fila)", "Monter / Descendre / Retirer (liste ou file)", "Su / Giù / Rimuovi (lista o coda)"],
    ["Ver cola · Guardar cola como lista · Limpiar cola", "View queue · Save queue as playlist · Clear", "Ver fila · Salvar fila como lista · Limpar", "Voir la file · Enregistrer en liste · Vider", "Vedi coda · Salva come lista · Svuota"],
    ["Descargar para modo offline · Copiar enlace compartible", "Download for offline · Copy share link", "Baixar para offline · Copiar link", "Télécharger hors ligne · Copier le lien", "Scarica per offline · Copia link"],
    ["Letras, Apariencia y Ratón", "Lyrics, Appearance & Mouse", "Letras, Aparência e Mouse", "Paroles, apparence et souris", "Testi, aspetto e mouse"],
    ["Karaoke & Letras + carátula · Ajustar desfase ±0.5s", "Karaoke & Lyrics + cover · Adjust offset ±0.5s", "Karaokê e letra + capa · Atraso ±0.5s", "Karaoké et paroles + pochette · Décalage ±0.5s", "Karaoke e testo + copertina · Ritardo ±0.5s"],
    ["Cambiar tema (8 paletas) · Carátula · Idioma (5)", "Theme (8 palettes) · Cover art · Language (5)", "Tema (8 paletas) · Capa · Idioma (5)", "Thème (8 palettes) · Pochette · Langue (5)", "Tema (8 palette) · Copertina · Lingua (5)"],
    ["Ratón", "Mouse", "Mouse", "Souris", "Mouse"],
    ["Clic en listas, pestañas, botones y barra de progreso/volumen", "Click lists, tabs, buttons, progress/volume bar", "Clique em listas, abas, botões e barras", "Clic sur listes, onglets, boutons et barres", "Clic su liste, schede, pulsanti e barre"],
    ["  Esc / ? para cerrar  ·  ↑/↓ desplazar", "  Esc / ? to close  ·  ↑/↓ scroll", "  Esc / ? para fechar  ·  ↑/↓ rolar", "  Esc / ? pour fermer  ·  ↑/↓ défiler", "  Esc / ? per chiudere  ·  ↑/↓ scorri"],
    ["⏎ saltar · J/K mover · x quitar · X limpiar · g guardar · v cerrar", "⏎ jump · J/K move · x remove · X clear · g save · v close", "⏎ pular · J/K mover · x remover · X limpar · g salvar · v fechar", "⏎ aller · J/K déplacer · x retirer · X vider · g sauver · v fermer", "⏎ vai · J/K sposta · x togli · X svuota · g salva · v chiudi"],
    ["⏎ tocar · e/E encolar · ␣ marcar · a añadir a «{destino}» · f ♥ · y radio · Tab pestaña", "⏎ play · e/E queue · ␣ mark · a add to «{destino}» · f ♥ · y radio · Tab tab", "⏎ tocar · e/E fila · ␣ marcar · a adicionar a «{destino}» · f ♥ · y rádio · Tab aba", "⏎ lire · e/E file · ␣ cocher · a ajouter à «{destino}» · f ♥ · y radio · Tab onglet", "⏎ play · e/E coda · ␣ segna · a aggiungi a «{destino}» · f ♥ · y radio · Tab scheda"],
    ["⏎ abrir pistas · a guardar como lista · Tab cambiar pestaña · esc volver", "⏎ open tracks · a save as playlist · Tab switch tab · esc back", "⏎ abrir faixas · a salvar como lista · Tab trocar aba · esc voltar", "⏎ ouvrir · a enregistrer en liste · Tab onglet · esc retour", "⏎ apri brani · a salva come lista · Tab scheda · esc indietro"],
    ["⏎ ver artista · Tab cambiar pestaña · esc volver", "⏎ view artist · Tab switch tab · esc back", "⏎ ver artista · Tab trocar aba · esc voltar", "⏎ voir l'artiste · Tab onglet · esc retour", "⏎ vedi artista · Tab scheda · esc indietro"],
    ["Tab canciones/álbumes · ⏎ abrir/tocar · e/E encolar · a guardar · esc volver", "Tab songs/albums · ⏎ open/play · e/E queue · a save · esc back", "Tab músicas/álbuns · ⏎ abrir/tocar · e/E fila · a salvar · esc voltar", "Tab titres/albums · ⏎ ouvrir/lire · e/E file · a sauver · esc retour", "Tab brani/album · ⏎ apri/play · e/E coda · a salva · esc indietro"],
    ["⏎ tocar desde aquí · e/E encolar · a guardar lista · d descargar · esc volver", "⏎ play from here · e/E queue · a save playlist · d download · esc back", "⏎ tocar daqui · e/E fila · a salvar lista · d baixar · esc voltar", "⏎ lire d'ici · e/E file · a sauver la liste · d télécharger · esc retour", "⏎ play da qui · e/E coda · a salva lista · d scarica · esc indietro"],
    ["↓ Ya hay una descarga en curso…", "↓ A download is already running…", "↓ Já há um download em andamento…", "↓ Un téléchargement est déjà en cours…", "↓ C'è già un download in corso…"],
    ["YouTube pidió verificación (configura cookies en ~/.config/yt-dlp/config)", "YouTube requires verification (set cookies in ~/.config/yt-dlp/config)", "O YouTube pediu verificação (configure cookies em ~/.config/yt-dlp/config)", "YouTube demande une vérification (configurez ~/.config/yt-dlp/config)", "YouTube richiede verifica (configura i cookie in ~/.config/yt-dlp/config)"],
    ["Enlace", "Link", "Link", "Lien", "Link"],
];
