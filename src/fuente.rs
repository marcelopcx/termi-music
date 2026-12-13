//! Fuente bitmap compacta de 6 píxeles de alto (3 filas de terminal con `▀ ▄ █`)
//! para mostrar el verso activo en tamaño grande y muy legible.

/// Devuelve `(ancho_cols, [6 filas de bits en ASCII])` para un carácter en mayúscula.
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

/// Comprueba si el texto usa alfabeto latino compatible con la fuente grande
/// (permite símbolos/puntuación desconocidos sin desactivar el tamaño grande).
pub fn soportado(texto: &str) -> bool {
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

/// Ancho en columnas de terminal que ocupará una cadena en fuente grande.
pub fn ancho_grande(texto: &str) -> usize {
    let mut total = 0usize;
    let mut primero = true;
    for ch in texto.chars() {
        for u in ch.to_uppercase() {
            let Some((w, _)) = glifo(u) else {
                continue;
            };
            if !primero {
                total += 1;
            }
            total += w;
            primero = false;
        }
    }
    total
}

/// Parte un verso en renglones que caben en `ancho_cols` al renderizarse en fuente grande.
pub fn partir_grande(texto: &str, ancho_cols: usize) -> Vec<String> {
    let mut filas: Vec<String> = vec![String::new()];
    for palabra in texto.split_whitespace() {
        let ultima = filas.last().unwrap();
        let candidata = if ultima.is_empty() {
            palabra.to_string()
        } else {
            format!("{ultima} {palabra}")
        };
        if !ultima.is_empty() && ancho_grande(&candidata) > ancho_cols {
            filas.push(palabra.to_string());
        } else {
            *filas.last_mut().unwrap() = candidata;
        }
        // Si una palabra suelta excede ancho_cols, partirla por caracteres
        while ancho_grande(filas.last().unwrap()) > ancho_cols {
            let larga = filas.pop().unwrap();
            let mut izq = String::new();
            let mut der = String::new();
            for ch in larga.chars() {
                if der.is_empty() {
                    let mut cand = izq.clone();
                    cand.push(ch);
                    if !izq.is_empty() && ancho_grande(&cand) > ancho_cols {
                        der.push(ch);
                    } else {
                        izq.push(ch);
                    }
                } else {
                    der.push(ch);
                }
            }
            filas.push(izq);
            if der.is_empty() {
                break;
            }
            filas.push(der);
        }
    }
    filas
}

/// Renderiza una línea en 3 filas de caracteres (`▀`, `▄`, `█`, ` `).
/// Todas las filas tienen el mismo número de columnas.
pub fn render_tres_filas(texto: &str) -> [Vec<char>; 3] {
    let mut pix: [Vec<bool>; 6] = Default::default();
    let mut primero = true;
    for ch in texto.chars() {
        for u in ch.to_uppercase() {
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
    }

    let cols = pix[0].len();
    let mut out: [Vec<char>; 3] = [
        Vec::with_capacity(cols),
        Vec::with_capacity(cols),
        Vec::with_capacity(cols),
    ];
    for band in 0..3 {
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
        }
    }

    #[test]
    fn render_mismo_ancho() {
        let filas = render_tres_filas("Venite pa' Maracaibo");
        assert!(filas[0].len() > 50);
        assert_eq!(filas[0].len(), filas[1].len());
        assert_eq!(filas[1].len(), filas[2].len());
    }

    #[test]
    fn verso_largo_en_tres_renglones() {
        let v = "Momento robados en un camerino, te cuesta creer que no soy un cretino";
        assert!(soportado(v));
        let renglones = partir_grande(v, 130);
        assert!(renglones.len() <= 3);
        assert!(renglones.iter().all(|r| ancho_grande(r) <= 130));
    }
}
