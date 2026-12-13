use crate::{
    idiomas,
    tipos::{
        cmd, home_dir, limpio, parsear_url_youtube, url, Cancion, DetalleArtista, Elemento, Msg,
        TabBusqueda,
    },
};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::mpsc::Sender};

fn recorrer<'a>(v: &'a Value, clave: &str, salida: &mut Vec<&'a Value>) {
    match v {
        Value::Object(o) => {
            if let Some(r) = o.get(clave) {
                salida.push(r);
            }
            o.values().for_each(|v| recorrer(v, clave, salida));
        }
        Value::Array(a) => a.iter().for_each(|v| recorrer(v, clave, salida)),
        _ => {}
    }
}

fn api(ruta: &str, mut cuerpo: Value) -> Value {
    cuerpo["context"] = json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20261201.01.00",
            "hl": idiomas::codigo()
        }
    });
    cmd("curl")
        .args([
            "-s",
            "--max-time",
            "15",
            "-H",
            "Content-Type: application/json",
            "--data-raw",
        ])
        .arg(cuerpo.to_string())
        .arg(format!(
            "https://music.youtube.com/youtubei/v1/{ruta}?prettyPrint=false"
        ))
        .output()
        .ok()
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or(Value::Null)
}

fn runs_texto(v: &Value) -> String {
    v["runs"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x["text"].as_str()).collect())
        .unwrap_or_default()
}

fn columna(r: &Value, tipo: &str, i: usize) -> String {
    let key = format!(
        "musicResponsiveListItem{}ColumnRenderer",
        if tipo == "flex" { "Flex" } else { "Fixed" }
    );
    runs_texto(&r[format!("{tipo}Columns")][i][key]["text"])
}

/// Solo canciones del catálogo de YouTube Music.
pub fn buscar_canciones(q: &str) -> Vec<Cancion> {
    let v = api(
        "search",
        json!({"query": q, "params": "EgWKAQIIAWoKEAkQBRAKEAMQBA=="}),
    );
    let mut filas = vec![];
    recorrer(&v, "musicResponsiveListItemRenderer", &mut filas);
    filas
        .iter()
        .filter_map(|r| {
            let id = r["playlistItemData"]["videoId"].as_str()?;
            let titulo = columna(r, "flex", 0);
            let detalle = columna(r, "flex", 1);
            let partes: Vec<&str> = detalle.split(" • ").collect();
            if titulo.is_empty() || partes.is_empty() {
                return None;
            }
            let armado = if partes.len() >= 2 {
                format!("{titulo} · {} · {}", partes[0], partes[partes.len() - 1])
            } else {
                format!("{titulo} · {}", partes[0])
            };
            Some(Cancion {
                id: id.into(),
                titulo: limpio(&armado),
            })
        })
        .take(25)
        .collect()
}

/// Búsqueda de videos vía yt-dlp (útil para remixes, conciertos, covers).
pub fn buscar_videos(q: &str) -> Result<Vec<Cancion>, String> {
    let r = cmd("yt-dlp")
        .args([
            "--flat-playlist",
            "--no-warnings",
            "--print",
            "%(id)s\t%(title)s · %(uploader)s · %(duration_string)s",
        ])
        .arg(format!("ytsearch20:{q}"))
        .output();
    match r {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(i, t)| Cancion {
                id: i.into(),
                titulo: limpio(t),
            })
            .collect()),
        _ => Err(idiomas::t("No pude buscar. Revisa la conexión o ejecuta: brew upgrade yt-dlp")
            .to_string()),
    }
}

/// Compatible con CLI `--buscar`: canciones primero, videos si no hay canciones.
pub fn resultados_cli(q: &str) -> Result<Vec<Cancion>, String> {
    let canciones = buscar_canciones(q);
    if !canciones.is_empty() {
        return Ok(canciones);
    }
    buscar_videos(q).map(|vs| {
        vs.into_iter()
            .map(|c| Cancion {
                id: c.id,
                titulo: format!("[video] {}", c.titulo),
            })
            .collect()
    })
}

pub fn buscar_albumes(q: &str) -> Vec<Elemento> {
    let v = api(
        "search",
        json!({"query": q, "params": "EgWKAQIYAWoKEAkQBRAKEAMQBA=="}),
    );
    let mut filas = vec![];
    recorrer(&v, "musicResponsiveListItemRenderer", &mut filas);
    filas
        .iter()
        .filter_map(|r| {
            let id = r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str()?;
            let nombre = columna(r, "flex", 0);
            let detalle = columna(r, "flex", 1);
            let resto: Vec<&str> = detalle.split(" • ").skip(1).collect();
            let det = if resto.is_empty() {
                detalle.replace(" • ", " · ")
            } else {
                resto.join(" · ")
            };
            Some(Elemento {
                id: id.into(),
                titulo: limpio(&nombre),
                detalle: limpio(&det),
            })
        })
        .take(20)
        .collect()
}

pub fn buscar_artistas(q: &str) -> Vec<Elemento> {
    let v = api(
        "search",
        json!({"query": q, "params": "EgWKAQIgAWoKEAkQBRAKEAMQBA=="}),
    );
    let mut filas = vec![];
    recorrer(&v, "musicResponsiveListItemRenderer", &mut filas);
    filas
        .iter()
        .filter_map(|r| {
            let id = r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str()?;
            let nombre = columna(r, "flex", 0);
            let detalle = columna(r, "flex", 1).replace(" • ", " · ");
            if nombre.is_empty() {
                return None;
            }
            Some(Elemento {
                id: id.into(),
                titulo: limpio(&nombre),
                detalle: limpio(&detalle),
            })
        })
        .take(20)
        .collect()
}

pub fn buscar_playlists(q: &str) -> Vec<Elemento> {
    let v = api(
        "search",
        json!({"query": q, "params": "EgWKAQIoAWoKEAkQBRAKEAMQBA=="}),
    );
    let mut filas = vec![];
    recorrer(&v, "musicResponsiveListItemRenderer", &mut filas);
    filas
        .iter()
        .filter_map(|r| {
            let id = r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str()?;
            let nombre = columna(r, "flex", 0);
            let detalle = columna(r, "flex", 1).replace(" • ", " · ");
            if nombre.is_empty() {
                return None;
            }
            Some(Elemento {
                id: id.into(),
                titulo: limpio(&nombre),
                detalle: limpio(&detalle),
            })
        })
        .take(20)
        .collect()
}

pub fn buscar_por_tab(q: &str, tab: TabBusqueda) -> Result<Vec<Elemento>, String> {
    match tab {
        TabBusqueda::Canciones => {
            let cs = buscar_canciones(q);
            if !cs.is_empty() {
                return Ok(cs
                    .into_iter()
                    .map(|c| Elemento {
                        id: c.id,
                        titulo: c.titulo,
                        detalle: String::new(),
                    })
                    .collect());
            }
            // Fallback automático a videos si no hubo canciones en YTMusic
            buscar_videos(q).map(|vs| {
                vs.into_iter()
                    .map(|c| Elemento {
                        id: c.id,
                        titulo: format!("[video] {}", c.titulo),
                        detalle: String::new(),
                    })
                    .collect()
            })
        }
        TabBusqueda::Albumes => Ok(buscar_albumes(q)),
        TabBusqueda::Artistas => Ok(buscar_artistas(q)),
        TabBusqueda::Playlists => Ok(buscar_playlists(q)),
        TabBusqueda::Videos => buscar_videos(q).map(|vs| {
            vs.into_iter()
                .map(|c| Elemento {
                    id: c.id,
                    titulo: c.titulo,
                    detalle: String::new(),
                })
                .collect()
        }),
    }
}

pub fn canciones_de_album(browse_id: &str, artista_fallback: &str) -> Vec<Cancion> {
    let v = api("browse", json!({"browseId": browse_id}));
    let mut filas = vec![];
    recorrer(&v, "musicResponsiveListItemRenderer", &mut filas);
    filas
        .iter()
        .filter_map(|r| {
            let id = r["playlistItemData"]["videoId"].as_str()?;
            let nombre = columna(r, "flex", 0);
            if nombre.is_empty() {
                return None;
            }
            let art_col = columna(r, "flex", 1);
            let artista = if !art_col.is_empty() && !art_col.contains("reproducciones") && !art_col.contains("plays") {
                art_col.split(" • ").next().unwrap_or(artista_fallback)
            } else {
                artista_fallback
            };
            let dur = columna(r, "fixed", 0);
            let titulo = match (artista.is_empty(), dur.is_empty()) {
                (false, false) => format!("{nombre} · {artista} · {dur}"),
                (false, true) => format!("{nombre} · {artista}"),
                (true, false) => format!("{nombre} · {dur}"),
                (true, true) => nombre,
            };
            Some(Cancion {
                id: id.into(),
                titulo: limpio(&titulo),
            })
        })
        .collect()
}

pub fn canciones_de_playlist(browse_id: &str) -> Vec<Cancion> {
    let bid = if browse_id.starts_with("VL") {
        browse_id.to_string()
    } else {
        format!("VL{browse_id}")
    };
    let v = api("browse", json!({"browseId": bid}));
    let mut filas = vec![];
    recorrer(&v, "musicResponsiveListItemRenderer", &mut filas);
    let mut out: Vec<Cancion> = filas
        .iter()
        .filter_map(|r| {
            let id = r["playlistItemData"]["videoId"].as_str()?;
            let nombre = columna(r, "flex", 0);
            let artista = columna(r, "flex", 1);
            let dur = columna(r, "fixed", 0);
            if nombre.is_empty() {
                return None;
            }
            let titulo = match (artista.is_empty(), dur.is_empty()) {
                (false, false) => format!("{nombre} · {artista} · {dur}"),
                (false, true) => format!("{nombre} · {artista}"),
                (true, false) => format!("{nombre} · {dur}"),
                (true, true) => nombre,
            };
            Some(Cancion {
                id: id.into(),
                titulo: limpio(&titulo),
            })
        })
        .collect();

    if out.is_empty() {
        // Fallback con yt-dlp por si es una playlist privada/no-music de YouTube
        let list_id = browse_id.strip_prefix("VL").unwrap_or(browse_id);
        if let Ok(o) = cmd("yt-dlp")
            .args([
                "--flat-playlist",
                "--no-warnings",
                "--print",
                "%(id)s\t%(title)s · %(uploader)s · %(duration_string)s",
            ])
            .arg(format!("https://www.youtube.com/playlist?list={list_id}"))
            .output()
        {
            if o.status.success() {
                out = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .filter_map(|l| l.split_once('\t'))
                    .map(|(i, t)| Cancion {
                        id: i.into(),
                        titulo: limpio(t),
                    })
                    .collect();
            }
        }
    }
    out
}

pub fn detalle_artista(browse_id: &str, nombre_inicial: &str, info_inicial: &str) -> Option<DetalleArtista> {
    let v = api("browse", json!({"browseId": browse_id}));
    if v.is_null() {
        return None;
    }
    let nombre_api = runs_texto(&v["header"]["musicImmersiveHeaderRenderer"]["title"]);
    let nombre = if nombre_api.is_empty() {
        nombre_inicial.to_string()
    } else {
        limpio(&nombre_api)
    };

    let mut filas = vec![];
    recorrer(&v, "musicResponsiveListItemRenderer", &mut filas);
    let mut canciones: Vec<Cancion> = Vec::new();
    for r in filas {
        let Some(id) = r["playlistItemData"]["videoId"].as_str() else {
            continue;
        };
        let t = columna(r, "flex", 0);
        if t.is_empty() || canciones.iter().any(|c| c.id == id) {
            continue;
        }
        let art = columna(r, "flex", 1);
        let dur = columna(r, "fixed", 0);
        let armado = if !dur.is_empty() {
            format!("{t} · {art} · {dur}")
        } else if !art.is_empty() {
            format!("{t} · {art}")
        } else {
            format!("{t} · {nombre}")
        };
        canciones.push(Cancion {
            id: id.into(),
            titulo: limpio(&armado),
        });
    }

    let mut cards = vec![];
    recorrer(&v, "musicTwoRowItemRenderer", &mut cards);
    let mut albumes: Vec<Elemento> = Vec::new();
    for c in cards {
        let Some(bid) = c["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str() else {
            continue;
        };
        if !bid.starts_with("MPREb_") || albumes.iter().any(|a| a.id == bid) {
            continue;
        }
        let titulo = limpio(&runs_texto(&c["title"]));
        let sub = limpio(&runs_texto(&c["subtitle"]).replace(" • ", " · "));
        if titulo.is_empty() {
            continue;
        }
        let detalle = if sub.is_empty() {
            nombre.clone()
        } else {
            format!("{nombre} · {sub}")
        };
        albumes.push(Elemento {
            id: bid.into(),
            titulo,
            detalle,
        });
    }

    Some(DetalleArtista {
        nombre,
        info: info_inicial.to_string(),
        canciones,
        albumes,
    })
}

/// Canciones parecidas a `id` (radio de YouTube Music), sin la propia.
pub fn radio(id: &str) -> Vec<Cancion> {
    let v = api(
        "next",
        json!({"videoId": id, "playlistId": format!("RDAMVM{id}")}),
    );
    let mut r = vec![];
    recorrer(&v, "playlistPanelVideoRenderer", &mut r);
    r.iter()
        .filter_map(|r| {
            let otro = r["videoId"].as_str().filter(|o| *o != id)?;
            let texto = |c: &str| r[c]["runs"][0]["text"].as_str().unwrap_or("");
            let titulo = format!(
                "{} · {} · {}",
                texto("title"),
                texto("shortBylineText"),
                texto("lengthText")
            );
            Some(Cancion {
                id: otro.into(),
                titulo: limpio(&titulo),
            })
        })
        .collect()
}

/// Resuelve una URL de YouTube / YouTube Music (canción o playlist).
pub fn resolver_url(enlace: &str) -> (String, Vec<Cancion>) {
    let (vid, list) = parsear_url_youtube(enlace);
    if let Some(lid) = list {
        if !lid.starts_with("RD") {
            let cs = canciones_de_playlist(&lid);
            if !cs.is_empty() {
                return (format!("Playlist {lid}"), cs);
            }
        }
    }
    if let Some(id) = vid {
        // Obtener título rápido con yt-dlp --print
        let titulo = cmd("yt-dlp")
            .args([
                "--no-playlist",
                "--no-warnings",
                "--print",
                "%(title)s · %(uploader)s · %(duration_string)s",
            ])
            .arg(url(&id))
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| limpio(String::from_utf8_lossy(&o.stdout).trim()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| id.clone());
        return (titulo.clone(), vec![Cancion { id, titulo }]);
    }
    // Último intento genérico con yt-dlp
    if let Ok(o) = cmd("yt-dlp")
        .args([
            "--flat-playlist",
            "--no-warnings",
            "--print",
            "%(id)s\t%(title)s · %(uploader)s · %(duration_string)s",
        ])
        .arg(enlace.trim())
        .output()
    {
        if o.status.success() {
            let cs: Vec<Cancion> = String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(i, t)| Cancion {
                    id: i.into(),
                    titulo: limpio(t),
                })
                .collect();
            if !cs.is_empty() {
                return (crate::idiomas::t("Enlace").into(), cs);
            }
        }
    }
    (String::new(), vec![])
}

/// Pre-resuelve la URL directa de audio para acelerar el cambio de pista.
pub fn prefetch_stream(id: &str) -> Option<String> {
    let o = cmd("yt-dlp")
        .args(["-f", "bestaudio/best", "-g", "--no-playlist", "--no-warnings"])
        .arg(url(id))
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&o.stdout);
    let linea = s.lines().next()?.trim();
    if linea.starts_with("http") {
        Some(linea.to_string())
    } else {
        None
    }
}

/// Descarga una lista de canciones una a una reportando progreso y guardando rutas locales.
pub fn descargar_lista(nombre: String, canciones: Vec<Cancion>, tx: Sender<Msg>) {
    let destino = home_dir().join("Music/descargas").join(&nombre);
    let _ = fs::create_dir_all(&destino);
    let total = canciones.len();
    let mut ok = 0usize;
    let mut fallos = 0usize;

    for (idx, c) in canciones.iter().enumerate() {
        let _ = tx.send(Msg::DescargaProgreso {
            nombre: nombre.clone(),
            actual: idx + 1,
            total,
            cancion: c.titulo.clone(),
            id_ok: None,
        });

        let plantilla = destino.join(format!("%(title)s [{}].%(ext)s", c.id));
        let salida = cmd("yt-dlp")
            .args([
                "-f",
                "bestaudio[ext=m4a]/bestaudio",
                "-x",
                "--audio-format",
                "m4a",
                "--embed-metadata",
                "--embed-thumbnail",
                "--no-playlist",
                "--no-warnings",
                "--print",
                "after_move:filepath",
            ])
            .arg("--download-archive")
            .arg(destino.join(".descargadas"))
            .arg("-o")
            .arg(&plantilla)
            .arg(url(&c.id))
            .output();

        match salida {
            Ok(o) if o.status.success() => {
                ok += 1;
                let ruta_str = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .last()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let ruta = if !ruta_str.is_empty() && PathBuf::from(&ruta_str).exists() {
                    Some(PathBuf::from(ruta_str))
                } else {
                    buscar_archivo_por_id(&destino, &c.id)
                };
                if let Some(p) = ruta {
                    let _ = tx.send(Msg::DescargaProgreso {
                        nombre: nombre.clone(),
                        actual: idx + 1,
                        total,
                        cancion: c.titulo.clone(),
                        id_ok: Some((c.id.clone(), p)),
                    });
                }
            }
            _ => {
                fallos += 1;
            }
        }
    }

    let _ = tx.send(Msg::DescargaFin { nombre, ok, fallos });
}

fn buscar_archivo_por_id(dir: &PathBuf, id: &str) -> Option<PathBuf> {
    let marca = format!("[{id}]");
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_file() {
            if let Some(n) = p.file_name().and_then(|s| s.to_str()) {
                if n.contains(&marca) {
                    return Some(p);
                }
            }
        }
    }
    None
}
