//! Motor tipográfico multi-escala y multi-alfabeto para karaoke en terminal.
//! - Alfabeto latino: glifos bitmap artesanales de 6px (3 filas) en escala Grande
//!   y 4px (2 filas) en escala Mediana para mantener proporción al reducir la ventana.
//! - Otros alfabetos (japonés, chino, coreano, cirílico, griego, árabe, etc.):
//!   rasterización dinámica con `fontdue` desde fuentes del sistema (con caché en RAM),
//!   renderizados con sub-bloques `▀ ▄ █` y el mismo efecto de barrido de luz.

use fontdue::{Font, FontSettings};
use std::collections::HashMap;
use std::fs;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Escala {
    Grande,
    Mediana,
}

#[derive(Clone)]
struct BitmapRaster {
    ancho: usize,
    filas: Vec<Vec<bool>>, // alto_px filas x ancho cols
}

static FUENTES_CACHE: OnceLock<Mutex<HashMap<&'static str, Option<Font>>>> = OnceLock::new();
static CACHE_RASTER: OnceLock<Mutex<HashMap<(char, u8), BitmapRaster>>> = OnceLock::new();

fn fuentes_cache() -> &'static Mutex<HashMap<&'static str, Option<Font>>> {
    FUENTES_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn rutas_para_char(ch: char) -> &'static [&'static str] {
    let cp = ch as u32;
    let es_hangul = matches!(cp, 0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF);
    if es_hangul {
        &[
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
        ]
    } else if es_cjk(ch) {
        &[
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/STHeiti Medium.ttc",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        ]
    } else {
        &[
            "/System/Library/Fonts/Helvetica.ttc",
            "/System/Library/Fonts/Menlo.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        ]
    }
}

fn con_fuente_para<T>(ch: char, f: impl FnOnce(&Font) -> T) -> Option<T> {
    let mut cache = fuentes_cache().lock().ok()?;
    for &ruta in rutas_para_char(ch) {
        let entry = cache.entry(ruta).or_insert_with(|| {
            let bytes = fs::read(ruta).ok()?;
            let settings = FontSettings {
                collection_index: 0,
                scale: 24.0,
                ..Default::default()
            };
            Font::from_bytes(bytes, settings).ok()
        });
        if let Some(font) = entry.as_ref() {
            if font.lookup_glyph_index(ch) != 0 {
                return Some(f(font));
            }
        }
    }
    None
}

fn cache_raster() -> &'static Mutex<HashMap<(char, u8), BitmapRaster>> {
    CACHE_RASTER.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Detecta si un carácter pertenece a scripts CJK (japonés, chino, coreano) que necesitan
/// mayor resolución vertical para ser legibles con nitidez.
pub fn es_cjk(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x1100..=0x11FF   // Hangul Jamo
        | 0x2E80..=0x2FFF // CJK Radicals
        | 0x3000..=0x303F // CJK Symbols & Punctuation
        | 0x3040..=0x309F // Hiragana
        | 0x30A0..=0x30FF // Katakana
        | 0x3130..=0x318F // Hangul Compatibility Jamo
        | 0x3400..=0x4DBF // CJK Extension A
        | 0x4E00..=0x9FFF // CJK Unified Ideographs
        | 0xAC00..=0xD7AF // Hangul Syllables
        | 0xF900..=0xFAFF // CJK Compatibility Ideographs
        | 0xFF00..=0xFFEF // Halfwidth/Fullwidth Forms
    )
}

pub fn tiene_cjk(texto: &str) -> bool {
    texto.chars().any(es_cjk)
}

/// Devuelve `(ancho_cols, [6 filas de bits en ASCII])` para un carácter latino en mayúscula.
/// Fila 0 reservada para acentos/tildes; filas 1..=5 para el cuerpo del glifo.
pub fn glifo(ch: char) -> Option<(usize, [&'static str; 6])> {
    let g: [&'static str; 6] = match ch {
        ' ' => return Some((2, ["  "; 6])),
        'A' => ["    ", " ██ ", "█  █", "████", "█  █", "█  █"],
        'B' => ["    ", "███ ", "█  █", "███ ", "█  █", "███ "],
        'C' => ["    ", " ███", "█   ", "█   ", "█   ", " ███"],
        'D' => ["    ", "███ ", "█  █", "█  █", "█  █", "███ "],
        'E' => ["    ", "████", "█   ", "███ ", "█   ", "████"],
        'F' => ["    ", "████", "█   ", "███ ", "█   ", "█   "],
        'G' => ["    ", " ███", "█   ", "█ ██", "█  █", " ███"],
        'H' => ["    ", "█  █", "█  █", "████", "█  █", "█  █"],
        'I' => ["   ", "███", " █ ", " █ ", " █ ", "███"],
        'J' => ["    ", "  ██", "   █", "   █", "█  █", " ██ "],
        'K' => ["    ", "█  █", "█ █ ", "██  ", "█ █ ", "█  █"],
        'L' => ["    ", "█   ", "█   ", "█   ", "█   ", "████"],
        'M' => ["     ", "█   █", "██ ██", "█ █ █", "█   █", "█   █"],
        'N' => ["     ", "█   █", "██  █", "█ █ █", "█  ██", "█   █"],
        'O' => ["    ", " ██ ", "█  █", "█  █", "█  █", " ██ "],
        'P' => ["    ", "███ ", "█  █", "███ ", "█   ", "█   "],
        'Q' => ["    ", " ██ ", "█  █", "█  █", "█ ██", " ███"],
        'R' => ["    ", "███ ", "█  █", "███ ", "█ █ ", "█  █"],
        'S' => ["    ", " ███", "█   ", " ██ ", "   █", "███ "],
        'T' => ["     ", "█████", "  █  ", "  █  ", "  █  ", "  █  "],
        'U' => ["    ", "█  █", "█  █", "█  █", "█  █", " ██ "],
        'V' => ["     ", "█   █", "█   █", "█   █", " █ █ ", "  █  "],
        'W' => ["     ", "█   █", "█   █", "█ █ █", "██ ██", "█   █"],
        'X' => ["     ", "█   █", " █ █ ", "  █  ", " █ █ ", "█   █"],
        'Y' => ["     ", "█   █", " █ █ ", "  █  ", "  █  ", "  █  "],
        'Z' => ["    ", "████", "  █ ", " █  ", "█   ", "████"],
        // Vocales acentuadas y letras latinas
        'Á' | 'À' | 'Â' | 'Ã' => ["  █ ", " ██ ", "█  █", "████", "█  █", "█  █"],
        'É' | 'È' | 'Ê' => ["  █ ", "████", "█   ", "███ ", "█   ", "████"],
        'Í' | 'Ì' | 'Î' => ["  █", "███", " █ ", " █ ", " █ ", "███"],
        'Ó' | 'Ò' | 'Ô' | 'Õ' => ["  █ ", " ██ ", "█  █", "█  █", "█  █", " ██ "],
        'Ú' | 'Ù' | 'Û' => ["  █ ", "█  █", "█  █", "█  █", "█  █", " ██ "],
        'Ü' => ["█  █", "█  █", "█  █", "█  █", "█  █", " ██ "],
        'Ñ' => [" ███ ", "█   █", "██  █", "█ █ █", "█  ██", "█   █"],
        'Ç' => ["    ", " ███", "█   ", "█   ", " ███", "  █ "],
        // Dígitos
        '0' => ["    ", " ██ ", "█  █", "█  █", "█  █", " ██ "],
        '1' => ["   ", " █ ", "██ ", " █ ", " █ ", "███"],
        '2' => ["    ", "███ ", "   █", " ██ ", "█   ", "████"],
        '3' => ["    ", "███ ", "   █", " ██ ", "   █", "███ "],
        '4' => ["    ", "█  █", "█  █", "████", "   █", "   █"],
        '5' => ["    ", "████", "█   ", "███ ", "   █", "███ "],
        '6' => ["    ", " ███", "█   ", "███ ", "█  █", " ██ "],
        '7' => ["    ", "████", "   █", "  █ ", " █  ", " █  "],
        '8' => ["    ", " ██ ", "█  █", " ██ ", "█  █", " ██ "],
        '9' => ["    ", " ██ ", "█  █", " ███", "   █", "███ "],
        // Puntuación común
        '\'' | '’' | '‘' | '`' | '´' => ["█", "█", " ", " ", " ", " "],
        '"' | '“' | '”' | '«' | '»' => ["█ █", "█ █", "   ", "   ", "   ", "   "],
        ',' => ["  ", "  ", "  ", "  ", " █", "█ "],
        '.' | '…' | '·' | '•' => [" ", " ", " ", " ", " ", "█"],
        '!' => ["█", "█", "█", "█", " ", "█"],
        '¡' => ["█", " ", "█", "█", "█", "█"],
        '?' => ["   ", "██ ", "  █", " █ ", "   ", " █ "],
        '¿' => [" █ ", "   ", " █ ", "█  ", " ██", "   "],
        ':' => [" ", " ", "█", " ", "█", " "],
        ';' => ["  ", "  ", " █", "  ", " █", "█ "],
        '-' | '–' | '—' | '_' | '~' => ["   ", "   ", "   ", "███", "   ", "   "],
        '(' | '[' => ["  ", " █", "█ ", "█ ", "█ ", " █"],
        ')' | ']' => ["  ", "█ ", " █", " █", " █", "█ "],
        '/' => ["   ", "  █", "  █", " █ ", "█  ", "█  "],
        '&' => ["    ", " ██ ", "█  █", " ██ ", "█ █ ", " ███"],
        '+' => ["   ", "   ", " █ ", "███", " █ ", "   "],
        '*' => ["   ", "█ █", " █ ", "█ █", "   ", "   "],
        '°' => ["██", "██", "  ", "  ", "  ", "  "],
        '#' => ["    ", "█ █ ", "████", "█ █ ", "████", "█ █ "],
        '$' => ["  █ ", " ███", "█   ", " ██ ", "   █", "███ "],
        '%' => ["    ", "█  █", "  █ ", " █  ", "█  █", "    "],
        _ => return None,
    };
    let ancho = g[0].chars().count();
    Some((ancho, g))
}

/// Glifos latinos compactos de 4 píxeles de alto (2 filas de terminal con `▀ ▄ █`)
/// para mantener proporción cuando la ventana es más pequeña o el verso es largo.
fn glifo_mediano(ch: char) -> Option<(usize, [&'static str; 4])> {
    let g: [&'static str; 4] = match ch {
        ' ' => return Some((2, ["  "; 4])),
        'A' | 'Á' | 'À' | 'Â' | 'Ã' => [" █ ", "█ █", "███", "█ █"],
        'B' => ["██ ", "███", "█ █", "██ "],
        'C' | 'Ç' => [" ██", "█  ", "█  ", " ██"],
        'D' => ["██ ", "█ █", "█ █", "██ "],
        'E' | 'É' | 'È' | 'Ê' => ["███", "██ ", "█  ", "███"],
        'F' => ["███", "██ ", "█  ", "█  "],
        'G' => [" ██", "█  ", "█ █", " ██"],
        'H' => ["█ █", "███", "█ █", "█ █"],
        'I' | 'Í' | 'Ì' | 'Î' => ["███", " █ ", " █ ", "███"],
        'J' => [" ██", "  █", "█ █", " █ "],
        'K' => ["█ █", "██ ", "█ █", "█ █"],
        'L' => ["█  ", "█  ", "█  ", "███"],
        'M' => ["█ █", "███", "█ █", "█ █"],
        'N' | 'Ñ' => ["██ ", "█ █", "█ █", "█ █"],
        'O' | 'Ó' | 'Ò' | 'Ô' | 'Õ' => [" █ ", "█ █", "█ █", " █ "],
        'P' => ["██ ", "█ █", "██ ", "█  "],
        'Q' => [" █ ", "█ █", "█ █", " ██"],
        'R' => ["██ ", "█ █", "██ ", "█ █"],
        'S' => [" ██", "█  ", "  █", "██ "],
        'T' => ["███", " █ ", " █ ", " █ "],
        'U' | 'Ú' | 'Ù' | 'Û' | 'Ü' => ["█ █", "█ █", "█ █", " ██"],
        'V' => ["█ █", "█ █", "█ █", " █ "],
        'W' => ["█ █", "█ █", "███", "█ █"],
        'X' => ["█ █", " █ ", " █ ", "█ █"],
        'Y' => ["█ █", " █ ", " █ ", " █ "],
        'Z' => ["███", "  █", "█  ", "███"],
        '0' => ["███", "█ █", "█ █", "███"],
        '1' => [" █ ", "██ ", " █ ", "███"],
        '2' => ["██ ", "  █", " █ ", "███"],
        '3' => ["██ ", "  █", " ██", "██ "],
        '4' => ["█ █", "███", "  █", "  █"],
        '5' => ["███", "██ ", "  █", "██ "],
        '6' => [" ██", "██ ", "█ █", "███"],
        '7' => ["███", "  █", " █ ", " █ "],
        '8' => ["███", "███", "█ █", "███"],
        '9' => ["███", "███", "  █", "██ "],
        '\'' | '’' | '‘' | '`' | '´' => ["█", " ", " ", " "],
        '"' | '“' | '”' | '«' | '»' => ["█ █", "   ", "   ", "   "],
        ',' => [" ", " ", "█", "█"],
        '.' | '…' | '·' | '•' => [" ", " ", " ", "█"],
        '!' | '¡' => ["█", "█", " ", "█"],
        '?' | '¿' => ["██ ", "  █", "   ", " █ "],
        ':' | ';' => [" ", "█", " ", "█"],
        '-' | '–' | '—' | '_' | '~' => ["  ", "██", "  ", "  "],
        '(' | '[' => [" █", "█ ", "█ ", " █"],
        ')' | ']' => ["█ ", " █", " █", "█ "],
        '/' => ["  █", " █ ", " █ ", "█  "],
        '&' => [" █ ", "█ █", " ██", "█ █"],
        '+' => ["   ", " █ ", "███", " █ "],
        '*' => ["█ █", " █ ", "█ █", "   "],
        _ => return None,
    };
    let ancho = g[0].chars().count();
    Some((ancho, g))
}

fn es_solo_latino(texto: &str) -> bool {
    let mut tiene_glifo = false;
    for c in texto.chars() {
        if c.is_whitespace() {
            continue;
        }
        if c.is_alphabetic() {
            if !c.to_uppercase().all(|u| glifo(u).is_some()) {
                return false;
            }
            tiene_glifo = true;
        } else if c.to_uppercase().all(|u| glifo(u).is_some()) {
            tiene_glifo = true;
        }
    }
    tiene_glifo
}

fn rasterizar_unicode(ch: char, alto_px: u8) -> Option<BitmapRaster> {
    if ch.is_whitespace() {
        let w = if alto_px >= 10 { 4 } else { 3 };
        return Some(BitmapRaster {
            ancho: w,
            filas: vec![vec![false; w]; alto_px as usize],
        });
    }

    if let Ok(guard) = cache_raster().lock() {
        if let Some(cached) = guard.get(&(ch, alto_px)) {
            return Some(cached.clone());
        }
    }

    // Calibración del tamaño de fuente para llenar alto_px con buena legibilidad
    let px_f = if es_cjk(ch) {
        (alto_px as f32) * 1.12
    } else {
        (alto_px as f32) * 1.18
    };
    let (metrics, bitmap) = con_fuente_para(ch, |fuente| fuente.rasterize(ch, px_f))?;
    let h_total = alto_px as usize;

    if metrics.width == 0 || metrics.height == 0 {
        let w = (metrics.advance_width.round() as usize).clamp(2, h_total);
        let res = BitmapRaster {
            ancho: w,
            filas: vec![vec![false; w]; h_total],
        };
        if let Ok(mut guard) = cache_raster().lock() {
            guard.insert((ch, alto_px), res.clone());
        }
        return Some(res);
    }

    // Umbral adaptativo: evita bloques sólidos en kanjis densos pero conserva trazos finos
    let max_cov = bitmap.iter().copied().max().unwrap_or(0);
    let umbral = if es_cjk(ch) {
        ((max_cov as f32) * 0.44).round().clamp(72.0, 125.0) as u8
    } else {
        ((max_cov as f32) * 0.40).round().clamp(64.0, 115.0) as u8
    };

    let mut ancho = metrics.width.max(1);
    let mut filas = vec![vec![false; ancho]; h_total];

    // Alinear por línea base (baseline ~ 84% de alto_px para CJK, ~82% para otros)
    let baseline = if es_cjk(ch) {
        (h_total as isize) - 1
    } else {
        ((h_total as f32) * 0.85).round() as isize
    };
    let y_origen = baseline - (metrics.height as isize) - (metrics.ymin as isize);

    for gy in 0..metrics.height {
        let dst_y = y_origen + gy as isize;
        if dst_y < 0 || dst_y >= h_total as isize {
            continue;
        }
        let dy = dst_y as usize;
        for gx in 0..metrics.width {
            if bitmap[gy * metrics.width + gx] >= umbral {
                filas[dy][gx] = true;
            }
        }
    }

    // Si el glifo se salió por arriba o abajo y quedó vacío, centrar verticalmente
    if !filas.iter().any(|r| r.iter().any(|&b| b)) {
        let off_y = (h_total as isize - metrics.height as isize) / 2;
        for gy in 0..metrics.height {
            let dst_y = off_y + gy as isize;
            if dst_y >= 0 && dst_y < h_total as isize {
                for gx in 0..metrics.width {
                    if bitmap[gy * metrics.width + gx] >= 48 {
                        filas[dst_y as usize][gx] = true;
                    }
                }
            }
        }
    }

    // Recortar columnas completamente vacías a derecha si exceden demasiado
    while ancho > 2 && filas.iter().all(|r| !r[ancho - 1]) {
        for r in &mut filas {
            r.pop();
        }
        ancho -= 1;
    }

    let res = BitmapRaster { ancho, filas };
    if let Ok(mut guard) = cache_raster().lock() {
        guard.insert((ch, alto_px), res.clone());
    }
    Some(res)
}

/// Altura en píxeles (siempre par, = 2 × filas de terminal) para un texto y escala dados.
fn alto_px_para(texto: &str, escala: Escala) -> u8 {
    if es_solo_latino(texto) {
        match escala {
            Escala::Grande => 6,
            Escala::Mediana => 4,
        }
    } else if tiene_cjk(texto) {
        match escala {
            Escala::Grande => 10, // 5 filas de terminal -> kanjis súper claros
            Escala::Mediana => 8, // 4 filas de terminal -> compacto pero legible
        }
    } else {
        match escala {
            Escala::Grande => 8,  // 4 filas (cirílico, griego, árabe, etc.)
            Escala::Mediana => 6, // 3 filas
        }
    }
}

/// Número de filas de terminal que ocupa un renglón de `texto` en `escala`.
pub fn filas_por_renglon(texto: &str, escala: Escala) -> usize {
    (alto_px_para(texto, escala) / 2) as usize
}

/// Comprueba si el texto puede renderizarse en tipografía grande/mediana
/// (latino artesanal o cualquier alfabeto Unicode con fuente del sistema).
pub fn soportado(texto: &str) -> bool {
    let limpio = texto.trim();
    if limpio.is_empty() {
        return false;
    }
    if es_solo_latino(limpio) {
        return true;
    }
    limpio
        .chars()
        .filter(|c| !c.is_whitespace())
        .any(|c| con_fuente_para(c, |_| ()).is_some())
}

fn ancho_char_en(ch: char, solo_latino: bool, escala: Escala, alto_px: u8) -> usize {
    if solo_latino {
        let mut total = 0;
        let mut primero = true;
        for u in ch.to_uppercase() {
            let w = match escala {
                Escala::Grande => glifo(u).map(|(w, _)| w),
                Escala::Mediana => glifo_mediano(u).map(|(w, _)| w),
            };
            if let Some(w) = w {
                if !primero {
                    total += 1;
                }
                total += w;
                primero = false;
            }
        }
        total
    } else {
        rasterizar_unicode(ch, alto_px).map_or(0, |b| b.ancho)
    }
}

/// Ancho en columnas de terminal que ocupará una cadena en `escala`.
pub fn ancho_en_escala(texto: &str, escala: Escala) -> usize {
    let solo_latino = es_solo_latino(texto);
    let alto_px = alto_px_para(texto, escala);
    let mut total = 0usize;
    let mut primero = true;
    for ch in texto.chars() {
        let w = ancho_char_en(ch, solo_latino, escala, alto_px);
        if w == 0 {
            continue;
        }
        if !primero {
            total += 1;
        }
        total += w;
        primero = false;
    }
    total
}

/// Parte un verso en renglones que caben en `ancho_cols` al renderizarse en `escala`.
/// Soporta tanto idiomas con espacios (latín/cirílico) como sin espacios (japonés/chino).
pub fn partir_en_escala(texto: &str, escala: Escala, ancho_cols: usize) -> Vec<String> {
    let ancho_cols = ancho_cols.max(8);
    let mut filas: Vec<String> = vec![String::new()];
    for palabra in texto.split_whitespace() {
        let ultima = filas.last().unwrap();
        let candidata = if ultima.is_empty() {
            palabra.to_string()
        } else {
            format!("{ultima} {palabra}")
        };
        if !ultima.is_empty() && ancho_en_escala(&candidata, escala) > ancho_cols {
            filas.push(palabra.to_string());
        } else {
            *filas.last_mut().unwrap() = candidata;
        }
        // Si una palabra suelta (o frase CJK sin espacios) excede ancho_cols, partir por caracteres
        while ancho_en_escala(filas.last().unwrap(), escala) > ancho_cols {
            let larga = filas.pop().unwrap();
            let mut izq = String::new();
            let mut der = String::new();
            for ch in larga.chars() {
                if der.is_empty() {
                    let mut cand = izq.clone();
                    cand.push(ch);
                    if !izq.is_empty() && ancho_en_escala(&cand, escala) > ancho_cols {
                        der.push(ch);
                    } else {
                        izq.push(ch);
                    }
                } else {
                    der.push(ch);
                }
            }
            if izq.is_empty() {
                // Un solo glifo supera ancho_cols: evitar bucle infinito
                filas.push(larga);
                break;
            }
            filas.push(izq);
            if der.is_empty() {
                break;
            }
            filas.push(der);
        }
    }
    filas.retain(|f| !f.trim().is_empty());
    if filas.is_empty() {
        filas.push(texto.trim().to_string());
    }
    filas
}

/// Renderiza una línea en `alto_px / 2` filas de caracteres (`▀`, `▄`, `█`, ` `).
/// Todas las filas devueltas tienen exactamente el mismo número de columnas.
pub fn render_filas(texto: &str, escala: Escala) -> Vec<Vec<char>> {
    let solo_latino = es_solo_latino(texto);
    let alto_px = alto_px_para(texto, escala) as usize;
    let mut pix: Vec<Vec<bool>> = vec![Vec::new(); alto_px];
    let mut primero = true;

    if solo_latino {
        for ch in texto.chars() {
            for u in ch.to_uppercase() {
                match escala {
                    Escala::Grande => {
                        let Some((w, g)) = glifo(u) else {
                            continue;
                        };
                        if !primero {
                            for fila in &mut pix {
                                fila.push(false);
                            }
                        }
                        for (r, linea) in g.iter().enumerate() {
                            for b in linea.chars().take(w) {
                                pix[r].push(b != ' ');
                            }
                        }
                        primero = false;
                    }
                    Escala::Mediana => {
                        let Some((w, g)) = glifo_mediano(u) else {
                            continue;
                        };
                        if !primero {
                            for fila in &mut pix {
                                fila.push(false);
                            }
                        }
                        for (r, linea) in g.iter().enumerate() {
                            for b in linea.chars().take(w) {
                                pix[r].push(b != ' ');
                            }
                        }
                        primero = false;
                    }
                }
            }
        }
    } else {
        for ch in texto.chars() {
            let Some(bmp) = rasterizar_unicode(ch, alto_px as u8) else {
                continue;
            };
            if !primero {
                for fila in &mut pix {
                    fila.push(false);
                }
            }
            for r in 0..alto_px {
                pix[r].extend_from_slice(&bmp.filas[r]);
            }
            primero = false;
        }
    }

    let cols = pix.first().map_or(0, |r| r.len());
    let bandas = alto_px / 2;
    let mut out: Vec<Vec<char>> = vec![Vec::with_capacity(cols); bandas];
    for band in 0..bandas {
        let r0 = band * 2;
        let r1 = r0 + 1;
        for c in 0..cols {
            let ch = match (pix[r0][c], pix[r1][c]) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            };
            out[band].push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glifos_consistentes() {
        let muestra = "ABCDEFGHIJKLMNOPQRSTUVWXYZÁÉÍÓÚÜÑÇ0123456789'\",.!¡?¿:;-()/&+ ";
        for ch in muestra.chars() {
            let (w, g) = glifo(ch).unwrap_or_else(|| panic!("Falta glifo {ch}"));
            for (i, fila) in g.iter().enumerate() {
                assert_eq!(fila.chars().count(), w, "Ancho inconsistente en {ch} fila {i}");
            }
            let (wm, gm) = glifo_mediano(ch).unwrap_or_else(|| panic!("Falta glifo mediano {ch}"));
            for (i, fila) in gm.iter().enumerate() {
                assert_eq!(fila.chars().count(), wm, "Ancho mediano inconsistente en {ch} fila {i}");
            }
        }
    }

    #[test]
    fn render_latino_grande_y_mediano() {
        let g = render_filas("Venite pa' Maracaibo", Escala::Grande);
        assert_eq!(g.len(), 3);
        assert!(g[0].len() > 50);
        let m = render_filas("Venite pa' Maracaibo", Escala::Mediana);
        assert_eq!(m.len(), 2);
        assert!(m[0].len() < g[0].len());
    }

    #[test]
    fn render_japones_y_mixto() {
        let jp = "解脱を 試みた夜です";
        assert!(soportado(jp));
        let filas = render_filas(jp, Escala::Grande);
        assert_eq!(filas.len(), 5);
        assert!(filas[0].len() > 20);
        assert!(filas.iter().all(|f| f.len() == filas[0].len()));

        let mix = "BUTTERFLY さなぎはみんなかえる";
        assert!(soportado(mix));
        let renglones = partir_en_escala(mix, Escala::Mediana, 80);
        assert!(!renglones.is_empty());
        assert!(renglones.iter().all(|r| ancho_en_escala(r, Escala::Mediana) <= 80));
    }

    #[test]
    fn render_coreano_y_cirilico() {
        for muestra in ["사랑해요", "Привет мир"] {
            assert!(soportado(muestra));
            let filas = render_filas(muestra, Escala::Grande);
            assert!(filas.len() >= 4);
            assert!(filas[0].len() > 10);
        }
    }
}
