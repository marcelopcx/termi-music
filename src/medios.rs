use crate::tipos::{cache_dir, cmd, Caratula, Letra, Msg};
use serde_json::{json, Value};
use std::{fs, sync::mpsc::Sender, thread};

const COVER_DIM: usize = 48;

pub fn limpiar_titulo(t: &str) -> String {
    let mut nivel: usize = 0;
    let mut s = String::new();
    let partes: Vec<&str> = t
        .split(['|', '·'])
        .take(2)
        .filter(|p| !p.trim().chars().all(|c| c.is_ascii_digit() || c == ':'))
        .collect();
    for c in partes.join(" ").chars() {
        match c {
            '(' | '[' => nivel += 1,
            ')' | ']' => nivel = nivel.saturating_sub(1),
            'ᴴ' | 'ᴰ' | '-' => s.push(' '),
            _ if nivel == 0 => s.push(c),
            _ => {}
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn parse_lrc(t: &str) -> Vec<(f64, String)> {
    let mut out: Vec<(f64, String)> = t
        .lines()
        .filter_map(|l| {
            let (marca, texto) = l.strip_prefix('[')?.split_once(']')?;
            let (m, s) = marca.split_once(':')?;
            let min = m.parse::<f64>().ok()?;
            let seg = s.parse::<f64>().ok()?;
            Some((min * 60.0 + seg, texto.trim().to_string()))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn buscar_letra_cache(id: &str) -> Option<Letra> {
    let ruta = cache_dir().join("letras").join(format!("{id}.json"));
    let txt = fs::read_to_string(ruta).ok()?;
    let v: Value = serde_json::from_str(&txt).ok()?;
    if let Some(s) = v["synced"].as_str() {
        let l = parse_lrc(s);
        if !l.is_empty() {
            return Some(Letra::Sincronizada(l));
        }
    }
    if let Some(p) = v["plain"].as_str() {
        let lineas: Vec<String> = p.lines().map(|l| l.trim().to_string()).collect();
        if !lineas.is_empty() {
            return Some(Letra::Plana(lineas));
        }
    }
    None
}

fn guardar_letra_cache(id: &str, synced: Option<&str>, plain: Option<&str>) {
    if id.is_empty() {
        return;
    }
    let dir = cache_dir().join("letras");
    let _ = fs::create_dir_all(&dir);
    let v = json!({
        "synced": synced,
        "plain": plain,
    });
    if let Ok(s) = serde_json::to_string(&v) {
        let _ = fs::write(dir.join(format!("{id}.json")), s);
    }
}

pub fn pedir_letra(n: u64, id: String, titulo: String, dur: f64, tx: Sender<Msg>) {
    thread::spawn(move || {
        if !id.is_empty() {
            if let Some(cached) = buscar_letra_cache(&id) {
                let _ = tx.send(Msg::Letra(n, Some(cached)));
                return;
            }
        }
        let q = limpiar_titulo(&titulo);
        let datos = cmd("curl")
            .args([
                "-s",
                "-G",
                "--max-time",
                "15",
                "https://lrclib.net/api/search",
                "--data-urlencode",
            ])
            .arg(format!("q={q}"))
            .output()
            .ok()
            .and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok());

        let letra = datos.and_then(|v| {
            let arr = v.as_array()?;
            // 1) Priorizar letra sincronizada más cercana en duración
            if let Some((sync_str, _)) = arr
                .iter()
                .filter_map(|d| {
                    let s = d["syncedLyrics"].as_str().filter(|s| !s.trim().is_empty())?;
                    let dif = if dur > 1.0 {
                        (d["duration"].as_f64().unwrap_or(dur) - dur).abs()
                    } else {
                        0.0
                    };
                    Some((s, dif))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                let parsed = parse_lrc(sync_str);
                if !parsed.is_empty() {
                    guardar_letra_cache(&id, Some(sync_str), None);
                    return Some(Letra::Sincronizada(parsed));
                }
            }
            // 2) Fallback: letra plana
            if let Some((plain_str, _)) = arr
                .iter()
                .filter_map(|d| {
                    let s = d["plainLyrics"].as_str().filter(|s| !s.trim().is_empty())?;
                    let dif = if dur > 1.0 {
                        (d["duration"].as_f64().unwrap_or(dur) - dur).abs()
                    } else {
                        0.0
                    };
                    Some((s, dif))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                let lineas: Vec<String> = plain_str.lines().map(|l| l.trim().to_string()).collect();
                if !lineas.is_empty() {
                    guardar_letra_cache(&id, None, Some(plain_str));
                    return Some(Letra::Plana(lineas));
                }
            }
            None
        });
        let _ = tx.send(Msg::Letra(n, letra));
    });
}

/// Descarga y cachea la carátula en 48x48 RGB24 usando curl + ffmpeg.
pub fn pedir_caratula(id: String, tx: Sender<Msg>) {
    if id.is_empty() {
        return;
    }
    thread::spawn(move || {
        let dir = cache_dir().join("covers");
        let _ = fs::create_dir_all(&dir);
        let ruta_rgb = dir.join(format!("{id}.rgb"));
        let esperado = COVER_DIM * COVER_DIM * 3;

        if let Ok(bytes) = fs::read(&ruta_rgb) {
            if bytes.len() == esperado {
                let _ = tx.send(Msg::Caratula(Caratula {
                    id,
                    ancho: COVER_DIM,
                    alto: COVER_DIM,
                    rgb: bytes,
                }));
                return;
            }
        }

        let ruta_jpg = dir.join(format!("{id}.jpg"));
        // Intentar hqdefault (480x360) y si falla mqdefault
        let urls = [
            format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"),
            format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"),
        ];
        let mut descargada = false;
        for u in &urls {
            let ok = cmd("curl")
                .args(["-s", "-f", "-L", "--max-time", "10", "-o"])
                .arg(&ruta_jpg)
                .arg(u)
                .status()
                .is_ok_and(|s| s.success());
            if ok && fs::metadata(&ruta_jpg).is_ok_and(|m| m.len() > 1500) {
                descargada = true;
                break;
            }
        }
        if !descargada {
            return;
        }

        // Primero decodificamos un recorte cuadrado centrado a 64x64 para recortar bandas negras
        let out = cmd("ffmpeg")
            .args(["-v", "error", "-y", "-i"])
            .arg(&ruta_jpg)
            .args([
                "-vf",
                "crop=min(iw\\,ih):min(iw\\,ih),scale=64:64:flags=lanczos",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-",
            ])
            .output();
        let _ = fs::remove_file(&ruta_jpg);

        let Ok(o) = out else { return };
        if !o.status.success() || o.stdout.len() != 64 * 64 * 3 {
            return;
        }

        let rgb = recortar_barras_y_escalar(&o.stdout, 64, COVER_DIM);
        if rgb.len() == esperado {
            let _ = fs::write(&ruta_rgb, &rgb);
            let _ = tx.send(Msg::Caratula(Caratula {
                id,
                ancho: COVER_DIM,
                alto: COVER_DIM,
                rgb,
            }));
        }
    });
}

/// Si la imagen tiene barras negras arriba/abajo (típico en hqdefault 480x360 de videos 16:9),
/// recorta un cuadrado interno limpio y lo reescala a `dst_dim x dst_dim`.
fn recortar_barras_y_escalar(src: &[u8], src_dim: usize, dst_dim: usize) -> Vec<u8> {
    let fila_negra = |y: usize| -> bool {
        let mut suma: u64 = 0;
        for x in 0..src_dim {
            let i = (y * src_dim + x) * 3;
            suma += src[i] as u64 + src[i + 1] as u64 + src[i + 2] as u64;
        }
        (suma / (src_dim as u64 * 3)) < 14
    };
    let mut top = 0usize;
    while top < src_dim / 4 && fila_negra(top) {
        top += 1;
    }
    let mut bot = src_dim;
    while bot > src_dim - src_dim / 4 && fila_negra(bot - 1) {
        bot -= 1;
    }
    let margen = top.max(src_dim - bot);
    let lado = src_dim.saturating_sub(margen * 2).max(16);
    let ox = (src_dim - lado) / 2;
    let oy = (src_dim - lado) / 2;

    let mut dst = vec![0u8; dst_dim * dst_dim * 3];
    for y in 0..dst_dim {
        let sy = oy + (y * lado) / dst_dim;
        for x in 0..dst_dim {
            let sx = ox + (x * lado) / dst_dim;
            let si = (sy * src_dim + sx) * 3;
            let di = (y * dst_dim + x) * 3;
            dst[di] = src[si];
            dst[di + 1] = src[si + 1];
            dst[di + 2] = src[si + 2];
        }
    }
    dst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limpiar_titulo_parentesis_desbalanceados() {
        assert_eq!(
            limpiar_titulo("Canción ) rara (Official Video) · Artista · 3:45"),
            "Canción rara Artista"
        );
    }

    #[test]
    fn parse_lrc_ordenado() {
        let l = parse_lrc("[00:10.50]Segundo\n[00:02.00]Primero\n");
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].1, "Primero");
        assert_eq!(l[1].1, "Segundo");
    }
}
