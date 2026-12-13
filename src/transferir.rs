use crate::{
    tipos::{cmd, copiar_portapapeles, home_dir, limpio, parsear_url_youtube, url, Cancion, Msg},
    youtube,
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::Sender,
        Arc, Mutex,
    },
    thread,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatoExport {
    Csv,
    M3u8,
    Txt,
    Json,
    EnlaceYoutube,
}

impl FormatoExport {
    pub const TODOS: [Self; 5] = [
        Self::Csv,
        Self::M3u8,
        Self::Txt,
        Self::Json,
        Self::EnlaceYoutube,
    ];

    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Csv => "CSV  (Spotify / Apple Music / TuneMyMusic / Soundiiz)",
            Self::M3u8 => "M3U8 (VLC / Apple Music / Plex / Jellyfin / Navidrome)",
            Self::Txt => "TXT  (Artista - Título + copiado al portapapeles)",
            Self::Json => "JSON (respaldo estructurado completo)",
            Self::EnlaceYoutube => "Enlace de YouTube (copiado al portapapeles)",
        }
    }
}

/// Divide `"Título · Artista · 3:45"` en `(titulo, artista, duracion_str, duracion_segs)`.
pub fn separar_metadatos(s: &str) -> (String, String, String, i64) {
    let partes: Vec<&str> = s.split(" · ").map(str::trim).collect();
    match partes.as_slice() {
        [] => (String::new(), String::new(), String::new(), -1),
        [t] => ((*t).to_string(), String::new(), String::new(), -1),
        [t, a] => {
            if let Some(segs) = parsear_duracion(a) {
                ((*t).to_string(), String::new(), (*a).to_string(), segs)
            } else {
                ((*t).to_string(), (*a).to_string(), String::new(), -1)
            }
        }
        varios => {
            let ult = *varios.last().unwrap();
            if let Some(segs) = parsear_duracion(ult) {
                let art = varios[1..varios.len() - 1].join(" · ");
                (varios[0].to_string(), art, ult.to_string(), segs)
            } else {
                let art = varios[1..].join(" · ");
                (varios[0].to_string(), art, String::new(), -1)
            }
        }
    }
}

fn parsear_duracion(s: &str) -> Option<i64> {
    let p: Vec<&str> = s.trim().split(':').collect();
    match p.as_slice() {
        [m, s] => Some(m.parse::<i64>().ok()? * 60 + s.parse::<i64>().ok()?),
        [h, m, s] => {
            Some(h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60 + s.parse::<i64>().ok()?)
        }
        _ => None,
    }
}

fn escapar_csv(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn nombre_archivo_seguro(nombre: &str) -> String {
    let limpio_n: String = nombre
        .trim()
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c })
        .collect();
    let limpio_n = limpio_n.trim_start_matches('.').trim().to_string();
    if limpio_n.is_empty() {
        "lista".to_string()
    } else {
        limpio_n
    }
}

pub fn exportar_lista(
    nombre: &str,
    canciones: &[Cancion],
    offline: &HashMap<String, PathBuf>,
    formato: FormatoExport,
) -> Result<String, String> {
    if canciones.is_empty() {
        return Err("La lista está vacía".into());
    }
    let dir = home_dir().join("Music/exportadas");
    let base = nombre_archivo_seguro(nombre);

    match formato {
        FormatoExport::EnlaceYoutube => {
            let ids: Vec<&str> = canciones.iter().take(50).map(|c| c.id.as_str()).collect();
            let link = format!(
                "https://www.youtube.com/watch_videos?video_ids={}",
                ids.join(",")
            );
            if copiar_portapapeles(&link) {
                Ok(format!("✔ Enlace de YouTube copiado ({} pistas)", ids.len()))
            } else {
                Err("No pude copiar al portapapeles".into())
            }
        }
        FormatoExport::Csv => {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let ruta = dir.join(format!("{base}.csv"));
            let mut out = String::from("Track Name,Artist Name(s),Duration,YouTube URL\n");
            for c in canciones {
                let (tit, art, dur, _) = separar_metadatos(&c.titulo);
                out.push_str(&format!(
                    "{},{},{},{}\n",
                    escapar_csv(&tit),
                    escapar_csv(&art),
                    escapar_csv(&dur),
                    escapar_csv(&url(&c.id))
                ));
            }
            fs::write(&ruta, out).map_err(|e| e.to_string())?;
            Ok(format!("✔ Exportada en ~/Music/exportadas/{base}.csv"))
        }
        FormatoExport::M3u8 => {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let ruta = dir.join(format!("{base}.m3u8"));
            let mut out = format!("#EXTM3U\n#PLAYLIST:{nombre}\n");
            for c in canciones {
                let (tit, art, _, segs) = separar_metadatos(&c.titulo);
                let etiqueta = if art.is_empty() {
                    tit
                } else {
                    format!("{art} - {tit}")
                };
                let destino = offline
                    .get(&c.id)
                    .filter(|p| p.is_file())
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| url(&c.id));
                out.push_str(&format!("#EXTINF:{segs},{etiqueta}\n{destino}\n"));
            }
            fs::write(&ruta, out).map_err(|e| e.to_string())?;
            Ok(format!("✔ Exportada en ~/Music/exportadas/{base}.m3u8"))
        }
        FormatoExport::Txt => {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let ruta = dir.join(format!("{base}.txt"));
            let mut out = String::new();
            for c in canciones {
                let (tit, art, _, _) = separar_metadatos(&c.titulo);
                if art.is_empty() {
                    out.push_str(&format!("{tit}\n"));
                } else {
                    out.push_str(&format!("{art} - {tit}\n"));
                }
            }
            fs::write(&ruta, &out).map_err(|e| e.to_string())?;
            let copiado = copiar_portapapeles(&out);
            if copiado {
                Ok(format!(
                    "✔ ~/Music/exportadas/{base}.txt (y copiado al portapapeles)"
                ))
            } else {
                Ok(format!("✔ Exportada en ~/Music/exportadas/{base}.txt"))
            }
        }
        FormatoExport::Json => {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let ruta = dir.join(format!("{base}.json"));
            let pistas: Vec<Value> = canciones
                .iter()
                .map(|c| {
                    let (tit, art, dur, _) = separar_metadatos(&c.titulo);
                    json!({
                        "id": c.id,
                        "title": tit,
                        "artist": art,
                        "duration": dur,
                        "url": url(&c.id),
                    })
                })
                .collect();
            let doc = json!({
                "name": nombre,
                "tracks": pistas,
            });
            let txt = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
            fs::write(&ruta, txt).map_err(|e| e.to_string())?;
            Ok(format!("✔ Exportada en ~/Music/exportadas/{base}.json"))
        }
    }
}

// ───────────────────────── Importación desde plataformas y archivos ─────────────────────────

pub fn es_url_plataforma_importable(s: &str) -> bool {
    let s = s.trim().to_lowercase();
    s.contains("open.spotify.com/")
        || s.contains("music.apple.com/")
        || s.contains("deezer.com/")
        || s.contains("soundcloud.com/")
        || s.contains("tidal.com/")
}

fn fetch_html(u: &str) -> Option<String> {
    let o = cmd("curl")
        .args([
            "-s",
            "-L",
            "--max-time",
            "20",
            "-A",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36",
            u,
        ])
        .output()
        .ok()?;
    if !o.status.success() || o.stdout.is_empty() {
        return None;
    }
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn extraer_entre<'a>(src: &'a str, inicio: &str, fin: &str) -> Option<&'a str> {
    let i = src.find(inicio)? + inicio.len();
    let resto = &src[i..];
    let j = resto.find(fin)?;
    Some(&resto[..j])
}

/// Extrae `(nombre, Vec<(titulo, artista)>)` desde una URL pública de Spotify usando el embed.
fn extraer_spotify(enlace: &str) -> Result<(String, Vec<(String, String)>), String> {
    let sin_query = enlace.split(['?', '#']).next().unwrap_or(enlace);
    let (tipo, id) = if let Some((_, r)) = sin_query.split_once("/playlist/") {
        ("playlist", r.trim_end_matches('/'))
    } else if let Some((_, r)) = sin_query.split_once("/album/") {
        ("album", r.trim_end_matches('/'))
    } else if let Some((_, r)) = sin_query.split_once("/track/") {
        ("track", r.trim_end_matches('/'))
    } else {
        return Err("Enlace de Spotify no reconocido (usa playlist, álbum o canción)".into());
    };
    let embed_url = format!("https://open.spotify.com/embed/{tipo}/{id}");
    let html = fetch_html(&embed_url).ok_or("No pude conectar con Spotify")?;
    let json_txt = extraer_entre(
        &html,
        "<script id=\"__NEXT_DATA__\" type=\"application/json\">",
        "</script>",
    )
    .ok_or("No pude leer la playlist de Spotify (¿es privada?)")?;
    parsear_spotify_next_data(json_txt)
}

fn parsear_spotify_next_data(json_txt: &str) -> Result<(String, Vec<(String, String)>), String> {
    let v: Value = serde_json::from_str(json_txt).map_err(|_| "JSON de Spotify inválido")?;
    let ent = &v["props"]["pageProps"]["state"]["data"]["entity"];
    let nombre = limpio(ent["name"].as_str().unwrap_or("Spotify"));
    let mut pistas = Vec::new();
    if let Some(arr) = ent["trackList"].as_array() {
        for item in arr {
            let tit = limpio(item["title"].as_str().unwrap_or(""));
            let art = limpio(item["subtitle"].as_str().unwrap_or(""));
            if !tit.is_empty() {
                pistas.push((tit, art));
            }
        }
    } else if let Some(tit) = ent["name"].as_str() {
        // Track individual
        let art = ent["artists"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        pistas.push((limpio(tit), limpio(&art)));
    }
    if pistas.is_empty() {
        return Err("La playlist de Spotify está vacía o es privada".into());
    }
    Ok((nombre, pistas))
}

/// Extrae `(nombre, Vec<(titulo, artista)>)` desde una URL pública de Apple Music.
fn extraer_apple_music(enlace: &str) -> Result<(String, Vec<(String, String)>), String> {
    let html = fetch_html(enlace).ok_or("No pude conectar con Apple Music")?;
    let mut nombre = String::new();
    let mut pistas: Vec<(String, String)> = Vec::new();

    // 1) Obtener nombre desde ld+json
    if let Some(ld) = extraer_entre(&html, "type=\"application/ld+json\">", "</script>") {
        if let Ok(v) = serde_json::from_str::<Value>(ld) {
            if let Some(n) = v["name"].as_str() {
                nombre = limpio(n);
            }
        }
    }

    // 2) Extraer pares (title, artistName) desde serialized-server-data
    if let Some(sd) = extraer_entre(
        &html,
        "<script type=\"application/json\" id=\"serialized-server-data\">",
        "</script>",
    ) {
        if let Ok(v) = serde_json::from_str::<Value>(sd) {
            pistas = parsear_apple_server_data(&v);
        }
    }

    // 3) Fallback a ld+json si serialized-server-data no trajo pistas
    if pistas.is_empty() {
        if let Some(ld) = extraer_entre(&html, "type=\"application/ld+json\">", "</script>") {
            if let Ok(v) = serde_json::from_str::<Value>(ld) {
                let arr = v["track"].as_array().or_else(|| v["tracks"].as_array());
                if let Some(arr) = arr {
                    for item in arr {
                        if let Some(t) = item["name"].as_str() {
                            let art = item["byArtist"]["name"].as_str().unwrap_or("");
                            pistas.push((limpio(t), limpio(art)));
                        }
                    }
                }
            }
        }
    }

    if pistas.is_empty() {
        return Err("No pude leer canciones de ese enlace de Apple Music".into());
    }
    if nombre.is_empty() {
        nombre = "Apple Music".into();
    }
    Ok((nombre, pistas))
}

fn parsear_apple_server_data(v: &Value) -> Vec<(String, String)> {
    fn rec(v: &Value, out: &mut Vec<(String, String)>, vistos: &mut HashSet<String>) {
        match v {
            Value::Object(o) => {
                if let (Some(t), Some(a)) = (
                    o.get("title").and_then(Value::as_str),
                    o.get("artistName").and_then(Value::as_str),
                ) {
                    let tl = limpio(t);
                    let al = limpio(a);
                    let clave = format!("{}|{}", tl.to_lowercase(), al.to_lowercase());
                    if !tl.is_empty() && !al.is_empty() && vistos.insert(clave) {
                        out.push((tl, al));
                    }
                }
                for val in o.values() {
                    rec(val, out, vistos);
                }
            }
            Value::Array(arr) => {
                for x in arr {
                    rec(x, out, vistos);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    rec(v, &mut out, &mut vistos);
    out
}

/// Extrae canciones desde un archivo local (`.csv`, `.m3u`, `.m3u8`, `.json`, `.tsv`, `.txt`).
enum ContenidoArchivo {
    YaConIds(String, Vec<Cancion>),
    PorBuscar(String, Vec<(String, String)>),
}

fn expandir_ruta(s: &str) -> PathBuf {
    let s = s.trim().trim_matches(['"', '\'']);
    if let Some(resto) = s.strip_prefix("~/") {
        home_dir().join(resto)
    } else {
        PathBuf::from(s)
    }
}

fn parsear_linea_csv(linea: &str) -> Vec<String> {
    let mut campos = Vec::new();
    let mut actual = String::new();
    let mut en_comillas = false;
    let mut chars = linea.chars().peekable();
    while let Some(c) = chars.next() {
        if en_comillas {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    actual.push('"');
                } else {
                    en_comillas = false;
                }
            } else {
                actual.push(c);
            }
        } else if c == '"' {
            en_comillas = true;
        } else if c == ',' {
            campos.push(actual.trim().to_string());
            actual.clear();
        } else {
            actual.push(c);
        }
    }
    campos.push(actual.trim().to_string());
    campos
}

fn leer_archivo_import(ruta: &Path) -> Result<ContenidoArchivo, String> {
    let txt = fs::read_to_string(ruta).map_err(|e| format!("No pude leer el archivo: {e}"))?;
    let nombre = ruta
        .file_stem()
        .and_then(|s| s.to_str())
        .map(limpio)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Importada".into());
    let ext = ruta
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "tsv" => {
            let cs: Vec<Cancion> = txt
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(i, t)| Cancion {
                    id: i.trim().into(),
                    titulo: limpio(t),
                })
                .collect();
            if cs.is_empty() {
                Err("Archivo TSV vacío".into())
            } else {
                Ok(ContenidoArchivo::YaConIds(nombre, cs))
            }
        }
        "json" => parsear_json_import(&nombre, &txt),
        "csv" => parsear_csv_import(&nombre, &txt),
        "m3u" | "m3u8" => parsear_m3u_import(&nombre, &txt),
        _ => parsear_txt_import(&nombre, &txt),
    }
}

fn parsear_json_import(nombre_def: &str, txt: &str) -> Result<ContenidoArchivo, String> {
    let v: Value = serde_json::from_str(txt).map_err(|_| "JSON inválido")?;
    let nombre = v["name"]
        .as_str()
        .map(limpio)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| nombre_def.to_string());
    let arr = v["tracks"]
        .as_array()
        .or_else(|| v.as_array())
        .ok_or("JSON sin lista de canciones")?;

    let mut con_id = Vec::new();
    let mut por_buscar = Vec::new();
    for item in arr {
        let tit = limpio(item["title"].as_str().or_else(|| item["name"].as_str()).unwrap_or(""));
        let art = limpio(item["artist"].as_str().unwrap_or(""));
        let dur = limpio(item["duration"].as_str().unwrap_or(""));
        if let Some(id) = item["id"].as_str().filter(|s| s.len() == 11) {
            let completo = match (art.is_empty(), dur.is_empty()) {
                (false, false) => format!("{tit} · {art} · {dur}"),
                (false, true) => format!("{tit} · {art}"),
                (true, false) => format!("{tit} · {dur}"),
                (true, true) => tit,
            };
            con_id.push(Cancion {
                id: id.into(),
                titulo: completo,
            });
        } else if !tit.is_empty() {
            por_buscar.push((tit, art));
        }
    }
    if !con_id.is_empty() {
        Ok(ContenidoArchivo::YaConIds(nombre, con_id))
    } else if !por_buscar.is_empty() {
        Ok(ContenidoArchivo::PorBuscar(nombre, por_buscar))
    } else {
        Err("No encontré canciones en el JSON".into())
    }
}

fn parsear_csv_import(nombre: &str, txt: &str) -> Result<ContenidoArchivo, String> {
    let mut lineas = txt.lines().filter(|l| !l.trim().is_empty());
    let Some(primera) = lineas.next() else {
        return Err("CSV vacío".into());
    };
    let cab: Vec<String> = parsear_linea_csv(primera)
        .into_iter()
        .map(|s| s.trim_start_matches('\u{feff}').to_lowercase())
        .collect();

    let col_tit = cab
        .iter()
        .position(|h| h.contains("track") || h.contains("title") || h.contains("título") || h == "name" || h == "song");
    let col_art = cab
        .iter()
        .position(|h| h.contains("artist") || h.contains("artista") || h.contains("author"));
    let col_url = cab.iter().position(|h| h.contains("url") || h.contains("youtube"));

    let mut con_id = Vec::new();
    let mut por_buscar = Vec::new();
    let tiene_cabecera = col_tit.is_some() || col_art.is_some();
    let it_tit = col_tit.unwrap_or(0);
    let it_art = col_art.unwrap_or(1);

    let mut procesar = |linea: &str| {
        let cols = parsear_linea_csv(linea);
        let tit = cols.get(it_tit).map(|s| limpio(s)).unwrap_or_default();
        let art = cols.get(it_art).map(|s| limpio(s)).unwrap_or_default();
        if let Some(u_idx) = col_url {
            if let Some(u) = cols.get(u_idx) {
                if let (Some(vid), _) = parsear_url_youtube(u) {
                    let armado = if art.is_empty() {
                        tit.clone()
                    } else {
                        format!("{tit} · {art}")
                    };
                    con_id.push(Cancion {
                        id: vid,
                        titulo: armado,
                    });
                    return;
                }
            }
        }
        if !tit.is_empty() {
            por_buscar.push((tit, art));
        }
    };

    if !tiene_cabecera {
        procesar(primera);
    }
    for l in lineas {
        procesar(l);
    }

    if !con_id.is_empty() && por_buscar.is_empty() {
        Ok(ContenidoArchivo::YaConIds(nombre.into(), con_id))
    } else if !por_buscar.is_empty() {
        Ok(ContenidoArchivo::PorBuscar(nombre.into(), por_buscar))
    } else if !con_id.is_empty() {
        Ok(ContenidoArchivo::YaConIds(nombre.into(), con_id))
    } else {
        Err("No encontré canciones en el CSV".into())
    }
}

fn parsear_m3u_import(nombre_def: &str, txt: &str) -> Result<ContenidoArchivo, String> {
    let mut nombre = nombre_def.to_string();
    let mut con_id = Vec::new();
    let mut por_buscar = Vec::new();
    let mut ultimo_extinf: Option<String> = None;

    for linea in txt.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(pl) = linea.strip_prefix("#PLAYLIST:") {
            let p = limpio(pl);
            if !p.is_empty() {
                nombre = p;
            }
        } else if let Some(info) = linea.strip_prefix("#EXTINF:") {
            if let Some((_, etiqueta)) = info.split_once(',') {
                ultimo_extinf = Some(limpio(etiqueta));
            }
        } else if linea.starts_with('#') {
            continue;
        } else {
            let etiqueta = ultimo_extinf.take();
            if let (Some(vid), _) = parsear_url_youtube(linea) {
                let tit = etiqueta.unwrap_or_else(|| vid.clone());
                con_id.push(Cancion { id: vid, titulo: tit });
            } else if let Some(et) = etiqueta {
                let (a, t) = dividir_artista_titulo(&et);
                por_buscar.push((t, a));
            } else {
                let base = Path::new(linea)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .map(limpio)
                    .unwrap_or_default();
                if !base.is_empty() {
                    let (a, t) = dividir_artista_titulo(&base);
                    por_buscar.push((t, a));
                }
            }
        }
    }

    if !con_id.is_empty() && por_buscar.is_empty() {
        Ok(ContenidoArchivo::YaConIds(nombre, con_id))
    } else if !por_buscar.is_empty() {
        Ok(ContenidoArchivo::PorBuscar(nombre, por_buscar))
    } else if !con_id.is_empty() {
        Ok(ContenidoArchivo::YaConIds(nombre, con_id))
    } else {
        Err("Archivo M3U vacío".into())
    }
}

fn parsear_txt_import(nombre: &str, txt: &str) -> Result<ContenidoArchivo, String> {
    let mut pistas = Vec::new();
    for l in txt.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (a, t) = dividir_artista_titulo(l);
        if !t.is_empty() {
            pistas.push((t, a));
        }
    }
    if pistas.is_empty() {
        Err("No encontré canciones en el archivo".into())
    } else {
        Ok(ContenidoArchivo::PorBuscar(nombre.into(), pistas))
    }
}

fn dividir_artista_titulo(s: &str) -> (String, String) {
    if let Some((izq, der)) = s.split_once(" - ") {
        (limpio(izq), limpio(der))
    } else if let Some((izq, der)) = s.split_once(" · ") {
        (limpio(der), limpio(izq))
    } else {
        (String::new(), limpio(s))
    }
}

/// Flujo completo de importación en segundo plano con progreso y resolución paralela en YTMusic.
pub fn importar_en_segundo_plano(fuente: String, tx: Sender<Msg>) {
    thread::spawn(move || {
        let f = fuente.trim();
        if f.is_empty() {
            let _ = tx.send(Msg::ImportError("Escribe un enlace o ruta de archivo".into()));
            return;
        }

        // 1) Archivo local
        let ruta = expandir_ruta(f);
        if ruta.is_file() {
            match leer_archivo_import(&ruta) {
                Ok(ContenidoArchivo::YaConIds(nombre, canciones)) => {
                    let _ = tx.send(Msg::ImportFin {
                        nombre: nombre_archivo_seguro(&nombre),
                        canciones,
                        omitidas: 0,
                    });
                }
                Ok(ContenidoArchivo::PorBuscar(nombre, pistas)) => {
                    resolver_pistas_paralelo(nombre, pistas, tx);
                }
                Err(e) => {
                    let _ = tx.send(Msg::ImportError(e));
                }
            }
            return;
        }

        // 2) YouTube / YouTube Music playlist directa
        let lower = f.to_lowercase();
        if lower.contains("youtube.com/") || lower.contains("youtu.be/") {
            let _ = tx.send(Msg::ImportProgreso {
                nombre: "YouTube".into(),
                actual: 0,
                total: 0,
                cancion: "Leyendo playlist…".into(),
            });
            let (titulo, cs) = youtube::resolver_url(f);
            if cs.is_empty() {
                let _ = tx.send(Msg::ImportError("No pude leer ese enlace de YouTube".into()));
            } else {
                let _ = tx.send(Msg::ImportFin {
                    nombre: nombre_archivo_seguro(&titulo),
                    canciones: cs,
                    omitidas: 0,
                });
            }
            return;
        }

        // 3) Spotify
        if lower.contains("open.spotify.com/") {
            let _ = tx.send(Msg::ImportProgreso {
                nombre: "Spotify".into(),
                actual: 0,
                total: 0,
                cancion: "Leyendo Spotify…".into(),
            });
            match extraer_spotify(f) {
                Ok((nombre, pistas)) => resolver_pistas_paralelo(nombre, pistas, tx),
                Err(e) => {
                    let _ = tx.send(Msg::ImportError(e));
                }
            }
            return;
        }

        // 4) Apple Music
        if lower.contains("music.apple.com/") {
            let _ = tx.send(Msg::ImportProgreso {
                nombre: "Apple Music".into(),
                actual: 0,
                total: 0,
                cancion: "Leyendo Apple Music…".into(),
            });
            match extraer_apple_music(f) {
                Ok((nombre, pistas)) => resolver_pistas_paralelo(nombre, pistas, tx),
                Err(e) => {
                    let _ = tx.send(Msg::ImportError(e));
                }
            }
            return;
        }

        // 5) Otros enlaces soportados por yt-dlp (SoundCloud, Bandcamp, Deezer, etc.)
        if lower.starts_with("http://") || lower.starts_with("https://") {
            let _ = tx.send(Msg::ImportProgreso {
                nombre: "Enlace".into(),
                actual: 0,
                total: 0,
                cancion: "Leyendo plataforma…".into(),
            });
            let o = cmd("yt-dlp")
                .args([
                    "--flat-playlist",
                    "--no-warnings",
                    "--print",
                    "%(playlist_title)s\t%(title)s\t%(uploader)s",
                ])
                .arg(f)
                .output();
            match o {
                Ok(out) if out.status.success() => {
                    let mut nombre = String::new();
                    let mut pistas = Vec::new();
                    for l in String::from_utf8_lossy(&out.stdout).lines() {
                        let p: Vec<&str> = l.split('\t').collect();
                        if p.len() >= 2 {
                            if nombre.is_empty() && p[0] != "NA" && !p[0].trim().is_empty() {
                                nombre = limpio(p[0]);
                            }
                            let tit = limpio(p[1]);
                            let art = p
                                .get(2)
                                .copied()
                                .filter(|a| *a != "NA")
                                .map(limpio)
                                .unwrap_or_default();
                            if !tit.is_empty() {
                                pistas.push((tit, art));
                            }
                        }
                    }
                    if pistas.is_empty() {
                        let _ = tx.send(Msg::ImportError(
                            "No encontré pistas en ese enlace (prueba exportar a CSV/M3U8)".into(),
                        ));
                    } else {
                        if nombre.is_empty() {
                            nombre = "Importada".into();
                        }
                        resolver_pistas_paralelo(nombre, pistas, tx);
                    }
                }
                _ => {
                    let _ = tx.send(Msg::ImportError(
                        "No pude importar ese enlace (usa Spotify, Apple Music, YouTube o CSV/M3U8)".into(),
                    ));
                }
            }
            return;
        }

        let _ = tx.send(Msg::ImportError(
            "No encontré ese archivo ni es un enlace válido".into(),
        ));
    });
}

/// Resuelve `(titulo, artista)` en YouTube Music usando 4 hilos paralelos manteniendo el orden original.
fn resolver_pistas_paralelo(nombre: String, pistas: Vec<(String, String)>, tx: Sender<Msg>) {
    let total = pistas.len();
    let nombre_seguro = nombre_archivo_seguro(&nombre);
    let _ = tx.send(Msg::ImportProgreso {
        nombre: nombre_seguro.clone(),
        actual: 0,
        total,
        cancion: String::new(),
    });

    let tareas = Arc::new(pistas);
    let siguiente = Arc::new(AtomicUsize::new(0));
    let completadas = Arc::new(AtomicUsize::new(0));
    let resultados: Arc<Mutex<Vec<Option<Cancion>>>> = Arc::new(Mutex::new(vec![None; total]));

    let n_workers = 4.min(total).max(1);
    let mut handles = Vec::with_capacity(n_workers);
    for _ in 0..n_workers {
        let tareas = Arc::clone(&tareas);
        let siguiente = Arc::clone(&siguiente);
        let completadas = Arc::clone(&completadas);
        let resultados = Arc::clone(&resultados);
        let tx_w = tx.clone();
        let nom_w = nombre_seguro.clone();
        handles.push(thread::spawn(move || loop {
            let idx = siguiente.fetch_add(1, Ordering::Relaxed);
            if idx >= tareas.len() {
                break;
            }
            let (ref tit, ref art) = tareas[idx];
            let consulta = if art.is_empty() {
                tit.clone()
            } else {
                // Primer artista principal para mejorar coincidencia en YouTube Music
                let art_primero = art.split(',').next().unwrap_or(art).trim();
                format!("{tit} {art_primero}")
            };
            let encontrada = youtube::buscar_canciones(&consulta).into_iter().next();
            if let Some(c) = encontrada {
                if let Ok(mut guard) = resultados.lock() {
                    guard[idx] = Some(c);
                }
            }
            let done = completadas.fetch_add(1, Ordering::Relaxed) + 1;
            let _ = tx_w.send(Msg::ImportProgreso {
                nombre: nom_w.clone(),
                actual: done,
                total,
                cancion: tit.clone(),
            });
        }));
    }

    for h in handles {
        let _ = h.join();
    }

    let mut canciones = Vec::new();
    let mut vistos = HashSet::new();
    let mut omitidas = 0usize;
    if let Ok(guard) = resultados.lock() {
        for slot in guard.iter() {
            if let Some(c) = slot {
                if vistos.insert(c.id.clone()) {
                    canciones.push(c.clone());
                }
            } else {
                omitidas += 1;
            }
        }
    }

    if canciones.is_empty() {
        let _ = tx.send(Msg::ImportError("No pude emparejar ninguna canción en YouTube Music".into()));
    } else {
        let _ = tx.send(Msg::ImportFin {
            nombre: nombre_seguro,
            canciones,
            omitidas,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separa_metadatos_correctamente() {
        assert_eq!(
            separar_metadatos("Amparito · Maracaibo 15 · 3:13"),
            ("Amparito".into(), "Maracaibo 15".into(), "3:13".into(), 193)
        );
    }

    #[test]
    fn parsea_csv_con_comillas() {
        let csv = "Track Name,Artist Name(s),Album\n\"Hello, World\",\"Daft Punk, Pharrell\",RAM\nOne More Time,Daft Punk,Discovery\n";
        let res = parsear_csv_import("Test", csv).unwrap();
        match res {
            ContenidoArchivo::PorBuscar(_, p) => {
                assert_eq!(p.len(), 2);
                assert_eq!(p[0], ("Hello, World".into(), "Daft Punk, Pharrell".into()));
                assert_eq!(p[1], ("One More Time".into(), "Daft Punk".into()));
            }
            _ => panic!("Esperaba PorBuscar"),
        }
    }

    #[test]
    fn parsea_m3u8_y_txt() {
        let m3u = "#EXTM3U\n#PLAYLIST:Mis Gaitas\n#EXTINF:178,Alitasia - Háblame de Maracaibo\nhttps://www.youtube.com/watch?v=9buESJSPxk4\n";
        match parsear_m3u_import("def", m3u).unwrap() {
            ContenidoArchivo::YaConIds(n, cs) => {
                assert_eq!(n, "Mis Gaitas");
                assert_eq!(cs[0].id, "9buESJSPxk4");
            }
            _ => panic!("Esperaba YaConIds"),
        }
        let txt = "Daft Punk - Digital Love\nGuaco - Venite Pa Maracaibo\n";
        match parsear_txt_import("Mix", txt).unwrap() {
            ContenidoArchivo::PorBuscar(_, p) => {
                assert_eq!(p.len(), 2);
                assert_eq!(p[0], ("Digital Love".into(), "Daft Punk".into()));
            }
            _ => panic!("Esperaba PorBuscar"),
        }
    }

    #[test]
    fn parsea_spotify_y_apple_json() {
        let sp = r#"{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Top 50","trackList":[{"title":"One More Time","subtitle":"Daft Punk"}]}}}}}}"#;
        let (n, p) = parsear_spotify_next_data(sp).unwrap();
        assert_eq!(n, "Top 50");
        assert_eq!(p, vec![("One More Time".into(), "Daft Punk".into())]);

        let am: Value = serde_json::from_str(r#"[{"items":[{"title":"VOGUE","artistName":"Don Toliver"}]}]"#).unwrap();
        let ap = parsear_apple_server_data(&am);
        assert_eq!(ap, vec![("VOGUE".into(), "Don Toliver".into())]);
    }
}
