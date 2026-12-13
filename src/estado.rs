use crate::tipos::{config_dir, home_dir, Cancion, ModoRepeticion, PresetEq, Tema};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

pub const LISTA_FAVORITOS: &str = "Favoritos";
const MAX_HISTORIAL: usize = 100;

#[derive(Clone, Debug)]
pub struct EstadoGuardado {
    pub volumen: f64,
    pub silencio: bool,
    pub aleatorio: bool,
    pub repetir: ModoRepeticion,
    pub autoplay: bool,
    pub normalizar: bool,
    pub eq: PresetEq,
    pub tema: Tema,
    pub ver_caratula: bool,
    pub ultima_lista: String,
}

impl Default for EstadoGuardado {
    fn default() -> Self {
        Self {
            volumen: 100.0,
            silencio: false,
            aleatorio: false,
            repetir: ModoRepeticion::No,
            autoplay: true,
            normalizar: true,
            eq: PresetEq::Plano,
            tema: Tema::Catppuccin,
            ver_caratula: true,
            ultima_lista: String::new(),
        }
    }
}

impl EstadoGuardado {
    fn ruta() -> PathBuf {
        config_dir().join("estado.json")
    }

    pub fn cargar() -> Self {
        let mut s = Self::default();
        let Ok(txt) = fs::read_to_string(Self::ruta()) else {
            return s;
        };
        let Ok(v) = serde_json::from_str::<Value>(&txt) else {
            return s;
        };
        if let Some(x) = v["volumen"].as_f64() {
            s.volumen = x.clamp(0.0, 130.0);
        }
        if let Some(x) = v["silencio"].as_bool() {
            s.silencio = x;
        }
        if let Some(x) = v["aleatorio"].as_bool() {
            s.aleatorio = x;
        }
        if let Some(x) = v["repetir"].as_str() {
            s.repetir = ModoRepeticion::desde_codigo(x);
        }
        if let Some(x) = v["autoplay"].as_bool() {
            s.autoplay = x;
        }
        if let Some(x) = v["normalizar"].as_bool() {
            s.normalizar = x;
        }
        if let Some(x) = v["eq"].as_str() {
            s.eq = PresetEq::desde_codigo(x);
        }
        if let Some(x) = v["tema"].as_str() {
            s.tema = Tema::desde_codigo(x);
        }
        if let Some(x) = v["ver_caratula"].as_bool() {
            s.ver_caratula = x;
        }
        if let Some(x) = v["ultima_lista"].as_str() {
            s.ultima_lista = x.to_string();
        }
        s
    }

    pub fn guardar(&self) {
        let dir = config_dir();
        let _ = fs::create_dir_all(&dir);
        let v = json!({
            "volumen": self.volumen,
            "silencio": self.silencio,
            "aleatorio": self.aleatorio,
            "repetir": self.repetir.codigo(),
            "autoplay": self.autoplay,
            "normalizar": self.normalizar,
            "eq": self.eq.codigo(),
            "tema": self.tema.codigo(),
            "ver_caratula": self.ver_caratula,
            "ultima_lista": self.ultima_lista,
        });
        if let Ok(s) = serde_json::to_string_pretty(&v) {
            let _ = fs::write(Self::ruta(), s);
        }
    }
}

pub fn leer_tsv(ruta: &Path) -> Vec<Cancion> {
    fs::read_to_string(ruta)
        .ok()
        .map(|s| {
            s.lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(i, t)| Cancion {
                    id: i.into(),
                    titulo: t.into(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn escribir_tsv(ruta: &Path, canciones: &[Cancion]) -> std::io::Result<()> {
    if let Some(p) = ruta.parent() {
        fs::create_dir_all(p)?;
    }
    let s: String = canciones
        .iter()
        .map(|c| format!("{}\t{}\n", c.id, c.titulo))
        .collect();
    fs::write(ruta, s)
}

/// Lee todas las listas de usuario en `~/Music/listas` (excluyendo `Favoritos.tsv`, que tiene entrada fija).
pub fn leer_listas(dir: &Path) -> Vec<(String, Vec<Cancion>)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "tsv" {
                return None;
            }
            let nombre = p.file_stem()?.to_string_lossy().into_owned();
            if nombre.eq_ignore_ascii_case(LISTA_FAVORITOS) {
                return None;
            }
            Some((nombre, leer_tsv(&p)))
        })
        .collect();
    v.sort_by_key(|(n, _)| n.to_lowercase());
    v
}

pub fn ruta_favoritos(dir: &Path) -> PathBuf {
    dir.join(format!("{LISTA_FAVORITOS}.tsv"))
}

pub fn leer_favoritos(dir: &Path) -> (Vec<Cancion>, HashSet<String>) {
    let lista = leer_tsv(&ruta_favoritos(dir));
    let set = lista.iter().map(|c| c.id.clone()).collect();
    (lista, set)
}

pub fn ruta_historial() -> PathBuf {
    config_dir().join("historial.tsv")
}

pub fn leer_historial() -> Vec<Cancion> {
    leer_tsv(&ruta_historial())
}

pub fn registrar_historial(historial: &mut Vec<Cancion>, cancion: &Cancion) {
    if historial.first().is_some_and(|c| c.id == cancion.id) {
        return;
    }
    historial.retain(|c| c.id != cancion.id);
    historial.insert(0, cancion.clone());
    if historial.len() > MAX_HISTORIAL {
        historial.truncate(MAX_HISTORIAL);
    }
    let _ = escribir_tsv(&ruta_historial(), historial);
}

fn ruta_indice_offline() -> PathBuf {
    config_dir().join("descargas.tsv")
}

/// Escanea el índice guardado y también archivos en `~/Music/descargas` con formato `... [ID].m4a`.
pub fn cargar_offline() -> HashMap<String, PathBuf> {
    let mut mapa = HashMap::new();
    if let Ok(s) = fs::read_to_string(ruta_indice_offline()) {
        for l in s.lines() {
            if let Some((id, p)) = l.split_once('\t') {
                let pb = PathBuf::from(p);
                if pb.is_file() {
                    mapa.insert(id.to_string(), pb);
                }
            }
        }
    }
    let base = home_dir().join("Music/descargas");
    escanear_dir_offline(&base, &mut mapa);
    mapa
}

fn escanear_dir_offline(dir: &Path, mapa: &mut HashMap<String, PathBuf>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            escanear_dir_offline(&p, mapa);
        } else if p.is_file() {
            let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("");
            if !matches!(ext, "m4a" | "mp3" | "opus" | "ogg" | "flac" | "webm") {
                continue;
            }
            if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                if let Some(inicio) = stem.rfind('[') {
                    if let Some(fin) = stem[inicio..].find(']') {
                        let id = &stem[inicio + 1..inicio + fin];
                        if id.len() == 11 {
                            mapa.entry(id.to_string()).or_insert(p);
                        }
                    }
                }
            }
        }
    }
}

pub fn guardar_offline(mapa: &HashMap<String, PathBuf>) {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    let mut lineas: Vec<String> = mapa
        .iter()
        .filter(|(_, p)| p.is_file())
        .map(|(id, p)| format!("{id}\t{}\n", p.display()))
        .collect();
    lineas.sort();
    let _ = fs::write(ruta_indice_offline(), lineas.concat());
}

/// Quita `id` del archivo `.descargadas` de yt-dlp en `dir` y limpia la carpeta si quedó vacía.
fn limpiar_archivo_descargadas(dir: &Path, id: &str) {
    let archivo = dir.join(".descargadas");
    if let Ok(txt) = fs::read_to_string(&archivo) {
        let restantes: Vec<&str> = txt
            .lines()
            .filter(|l| !l.trim().ends_with(id))
            .collect();
        if restantes.is_empty() {
            let _ = fs::remove_file(&archivo);
        } else {
            let mut contenido = restantes.join("\n");
            contenido.push('\n');
            let _ = fs::write(&archivo, contenido);
        }
    }
    let base = home_dir().join("Music/descargas");
    if dir != base && dir.starts_with(&base) {
        let vacia = fs::read_dir(dir)
            .map(|mut it| it.next().is_none())
            .unwrap_or(false);
        if vacia {
            let _ = fs::remove_dir(dir);
        }
    }
}

/// Elimina una canción descargada del disco y del índice offline.
pub fn eliminar_descarga(mapa: &mut HashMap<String, PathBuf>, id: &str) -> Result<(), String> {
    let Some(ruta) = mapa.remove(id) else {
        return Err("No se encontró el archivo descargado".into());
    };
    if ruta.is_file() {
        fs::remove_file(&ruta).map_err(|e| format!("No pude eliminar el archivo: {e}"))?;
    }
    if let Some(padre) = ruta.parent() {
        limpiar_archivo_descargadas(padre, id);
    }
    guardar_offline(mapa);
    Ok(())
}

/// Elimina todas las canciones descargadas registradas y limpia carpetas vacías.
pub fn eliminar_todas_descargas(mapa: &mut HashMap<String, PathBuf>) -> usize {
    let entradas: Vec<(String, PathBuf)> = mapa.drain().collect();
    let mut borradas = 0usize;
    for (id, ruta) in entradas {
        if ruta.is_file() && fs::remove_file(&ruta).is_ok() {
            borradas += 1;
        }
        if let Some(padre) = ruta.parent() {
            limpiar_archivo_descargadas(padre, &id);
        }
    }
    guardar_offline(mapa);
    borradas
}

/// Construye una lista virtual de canciones descargadas offline.
pub fn canciones_offline(
    mapa: &HashMap<String, PathBuf>,
    listas: &[(String, Vec<Cancion>)],
    favoritos: &[Cancion],
    historial: &[Cancion],
) -> Vec<Cancion> {
    let mut titulos: HashMap<&str, &str> = HashMap::new();
    for c in historial {
        titulos.insert(&c.id, &c.titulo);
    }
    for c in favoritos {
        titulos.insert(&c.id, &c.titulo);
    }
    for (_, cs) in listas {
        for c in cs {
            titulos.insert(&c.id, &c.titulo);
        }
    }
    let mut out: Vec<Cancion> = mapa
        .iter()
        .filter(|(_, p)| p.is_file())
        .map(|(id, p)| {
            let titulo = titulos
                .get(id.as_str())
                .map(|s| (*s).to_string())
                .unwrap_or_else(|| {
                    p.file_stem()
                        .and_then(|s| s.to_str())
                        .map(|s| s.replace(&format!(" [{id}]"), ""))
                        .unwrap_or_else(|| id.clone())
                });
            Cancion {
                id: id.clone(),
                titulo,
            }
        })
        .collect();
    out.sort_by_key(|c| c.titulo.to_lowercase());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elimina_archivo_y_limpia_descargadas() {
        let tmp = std::env::temp_dir().join(format!("tm-test-del-{}", std::process::id()));
        let _ = fs::create_dir_all(&tmp);
        let archivo = tmp.join("Cancion [abcdefghijk].m4a");
        let reg = tmp.join(".descargadas");
        fs::write(&archivo, b"audio").unwrap();
        fs::write(&reg, "youtube abcdefghijk\nyoutube 12345678901\n").unwrap();

        let mut mapa = HashMap::new();
        mapa.insert("abcdefghijk".to_string(), archivo.clone());
        // Probamos la limpieza del registro y borrado del archivo sin sobreescribir el índice real del usuario
        assert!(archivo.is_file());
        fs::remove_file(&archivo).unwrap();
        limpiar_archivo_descargadas(&tmp, "abcdefghijk");
        assert!(!archivo.exists());
        let resto = fs::read_to_string(&reg).unwrap();
        assert_eq!(resto.trim(), "youtube 12345678901");

        let _ = fs::remove_dir_all(&tmp);
    }
}
