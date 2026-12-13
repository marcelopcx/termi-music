use ratatui::prelude::Color;
use serde_json::Value;
use std::{
    path::PathBuf,
    process::{Command, Stdio},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cancion {
    pub id: String,
    pub titulo: String,
}

#[derive(Clone, Debug)]
pub struct Elemento {
    pub id: String,
    pub titulo: String,
    pub detalle: String,
}

#[derive(Clone, Debug)]
pub struct DetalleArtista {
    pub nombre: String,
    pub info: String,
    pub canciones: Vec<Cancion>,
    pub albumes: Vec<Elemento>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabBusqueda {
    Canciones,
    Albumes,
    Artistas,
    Playlists,
    Videos,
}

impl TabBusqueda {
    pub const TODAS: [Self; 5] = [
        Self::Canciones,
        Self::Albumes,
        Self::Artistas,
        Self::Playlists,
        Self::Videos,
    ];

    pub fn indice(self) -> usize {
        match self {
            Self::Canciones => 0,
            Self::Albumes => 1,
            Self::Artistas => 2,
            Self::Playlists => 3,
            Self::Videos => 4,
        }
    }

    pub fn siguiente(self) -> Self {
        Self::TODAS[(self.indice() + 1) % Self::TODAS.len()]
    }

    pub fn anterior(self) -> Self {
        Self::TODAS[(self.indice() + Self::TODAS.len() - 1) % Self::TODAS.len()]
    }

    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Canciones => "Canciones",
            Self::Albumes => "Álbumes",
            Self::Artistas => "Artistas",
            Self::Playlists => "Playlists",
            Self::Videos => "Videos",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoRepeticion {
    No,
    Cola,
    Una,
}

impl ModoRepeticion {
    pub fn siguiente(self) -> Self {
        match self {
            Self::No => Self::Cola,
            Self::Cola => Self::Una,
            Self::Una => Self::No,
        }
    }

    pub fn codigo(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Cola => "cola",
            Self::Una => "una",
        }
    }

    pub fn desde_codigo(s: &str) -> Self {
        match s {
            "cola" => Self::Cola,
            "una" => Self::Una,
            _ => Self::No,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetEq {
    Plano,
    Graves,
    Vocal,
    Acustico,
    Electronica,
    Noche,
}

impl PresetEq {
    pub fn siguiente(self) -> Self {
        match self {
            Self::Plano => Self::Graves,
            Self::Graves => Self::Vocal,
            Self::Vocal => Self::Acustico,
            Self::Acustico => Self::Electronica,
            Self::Electronica => Self::Noche,
            Self::Noche => Self::Plano,
        }
    }

    pub fn codigo(self) -> &'static str {
        match self {
            Self::Plano => "plano",
            Self::Graves => "graves",
            Self::Vocal => "vocal",
            Self::Acustico => "acustico",
            Self::Electronica => "electronica",
            Self::Noche => "noche",
        }
    }

    pub fn desde_codigo(s: &str) -> Self {
        match s {
            "graves" => Self::Graves,
            "vocal" => Self::Vocal,
            "acustico" => Self::Acustico,
            "electronica" => Self::Electronica,
            "noche" => Self::Noche,
            _ => Self::Plano,
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Plano => "Plano",
            Self::Graves => "Graves",
            Self::Vocal => "Vocal",
            Self::Acustico => "Acústico",
            Self::Electronica => "Electrónica",
            Self::Noche => "Noche",
        }
    }

    /// Cadena `af` de mpv combinando normalización dinámica y ecualizador.
    pub fn filtro_mpv(self, normalizar: bool) -> String {
        let mut partes: Vec<&str> = Vec::new();
        if normalizar {
            partes.push("dynaudnorm=f=150:g=15:p=0.92");
        }
        match self {
            Self::Plano => {}
            Self::Graves => {
                partes.push("equalizer=f=60:t=q:w=1.2:g=5");
                partes.push("equalizer=f=140:t=q:w=1.2:g=3");
                partes.push("equalizer=f=4000:t=q:w=1.5:g=1");
            }
            Self::Vocal => {
                partes.push("equalizer=f=120:t=q:w=1.2:g=-2");
                partes.push("equalizer=f=1200:t=q:w=1.0:g=3.5");
                partes.push("equalizer=f=3200:t=q:w=1.2:g=3");
            }
            Self::Acustico => {
                partes.push("equalizer=f=100:t=q:w=1.2:g=2");
                partes.push("equalizer=f=800:t=q:w=1.2:g=1.5");
                partes.push("equalizer=f=6000:t=q:w=1.5:g=3");
            }
            Self::Electronica => {
                partes.push("equalizer=f=60:t=q:w=1.2:g=4.5");
                partes.push("equalizer=f=500:t=q:w=1.2:g=-1.5");
                partes.push("equalizer=f=8000:t=q:w=1.5:g=4");
            }
            Self::Noche => {
                partes.push("acompressor=threshold=-20dB:ratio=4:attack=20:release=250");
                partes.push("equalizer=f=70:t=q:w=1.2:g=-3");
                partes.push("equalizer=f=2500:t=q:w=1.2:g=1.5");
            }
        }
        if partes.is_empty() {
            String::new()
        } else {
            format!("lavfi=[{}]", partes.join(","))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tema {
    Catppuccin,
    RosePine,
    Nord,
    TokyoNight,
    Gruvbox,
    Dracula,
    Matrix,
    Amber,
}

#[derive(Clone, Copy, Debug)]
pub struct Paleta {
    pub acento: Color,
    pub rosa: Color,
    pub cian: Color,
    pub verde: Color,
    pub amarillo: Color,
    pub rojo: Color,
    pub tenue: Color,
    pub fondo_sel: Color,
    pub texto: Color,
    pub texto_sec: Color,
    pub texto_brillante: Color,
    pub texto_sel: Color,
    pub texto_inv: Color,
}

impl Tema {
    pub fn siguiente(self) -> Self {
        match self {
            Self::Catppuccin => Self::RosePine,
            Self::RosePine => Self::Nord,
            Self::Nord => Self::TokyoNight,
            Self::TokyoNight => Self::Gruvbox,
            Self::Gruvbox => Self::Dracula,
            Self::Dracula => Self::Matrix,
            Self::Matrix => Self::Amber,
            Self::Amber => Self::Catppuccin,
        }
    }

    pub fn codigo(self) -> &'static str {
        match self {
            Self::Catppuccin => "catppuccin",
            Self::RosePine => "rosepine",
            Self::Nord => "nord",
            Self::TokyoNight => "tokyonight",
            Self::Gruvbox => "gruvbox",
            Self::Dracula => "dracula",
            Self::Matrix => "matrix",
            Self::Amber => "amber",
        }
    }

    pub fn desde_codigo(s: &str) -> Self {
        match s {
            "rosepine" => Self::RosePine,
            "nord" => Self::Nord,
            "tokyonight" => Self::TokyoNight,
            "gruvbox" => Self::Gruvbox,
            "dracula" => Self::Dracula,
            "matrix" => Self::Matrix,
            "amber" => Self::Amber,
            _ => Self::Catppuccin,
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Catppuccin => "Catppuccin",
            Self::RosePine => "Rosé Pine",
            Self::Nord => "Nord",
            Self::TokyoNight => "Tokyo Night",
            Self::Gruvbox => "Gruvbox",
            Self::Dracula => "Dracula",
            Self::Matrix => "Matrix",
            Self::Amber => "Amber Retro",
        }
    }

    pub fn paleta(self) -> Paleta {
        match self {
            Self::Catppuccin => Paleta {
                acento: Color::Rgb(203, 166, 247),
                rosa: Color::Rgb(245, 194, 231),
                cian: Color::Rgb(137, 220, 235),
                verde: Color::Rgb(166, 227, 161),
                amarillo: Color::Rgb(249, 226, 175),
                rojo: Color::Rgb(243, 139, 168),
                tenue: Color::Rgb(127, 132, 156),
                fondo_sel: Color::Rgb(49, 50, 68),
                texto: Color::Rgb(205, 214, 244),
                texto_sec: Color::Rgb(180, 190, 254),
                texto_brillante: Color::Rgb(245, 224, 220),
                texto_sel: Color::Rgb(245, 194, 231),
                texto_inv: Color::Rgb(17, 17, 27),
            },
            Self::RosePine => Paleta {
                acento: Color::Rgb(235, 111, 146),
                rosa: Color::Rgb(235, 188, 186),
                cian: Color::Rgb(156, 207, 216),
                verde: Color::Rgb(156, 207, 216),
                amarillo: Color::Rgb(246, 193, 119),
                rojo: Color::Rgb(235, 111, 146),
                tenue: Color::Rgb(144, 140, 170),
                fondo_sel: Color::Rgb(42, 39, 63),
                texto: Color::Rgb(242, 213, 207),
                texto_sec: Color::Rgb(246, 193, 119),
                texto_brillante: Color::Rgb(255, 235, 230),
                texto_sel: Color::Rgb(235, 188, 186),
                texto_inv: Color::Rgb(25, 23, 36),
            },
            Self::Nord => Paleta {
                acento: Color::Rgb(136, 192, 208),
                rosa: Color::Rgb(180, 142, 173),
                cian: Color::Rgb(143, 188, 187),
                verde: Color::Rgb(163, 190, 140),
                amarillo: Color::Rgb(235, 203, 139),
                rojo: Color::Rgb(191, 97, 106),
                tenue: Color::Rgb(129, 144, 166),
                fondo_sel: Color::Rgb(59, 66, 82),
                texto: Color::Rgb(216, 222, 233),
                texto_sec: Color::Rgb(136, 192, 208),
                texto_brillante: Color::Rgb(236, 239, 244),
                texto_sel: Color::Rgb(143, 188, 187),
                texto_inv: Color::Rgb(46, 52, 64),
            },
            Self::TokyoNight => Paleta {
                acento: Color::Rgb(122, 162, 247),
                rosa: Color::Rgb(187, 154, 247),
                cian: Color::Rgb(125, 207, 255),
                verde: Color::Rgb(158, 206, 106),
                amarillo: Color::Rgb(224, 175, 104),
                rojo: Color::Rgb(247, 118, 142),
                tenue: Color::Rgb(115, 122, 162),
                fondo_sel: Color::Rgb(41, 46, 66),
                texto: Color::Rgb(169, 177, 214),
                texto_sec: Color::Rgb(125, 207, 255),
                texto_brillante: Color::Rgb(192, 202, 245),
                texto_sel: Color::Rgb(187, 154, 247),
                texto_inv: Color::Rgb(26, 27, 38),
            },
            Self::Gruvbox => Paleta {
                acento: Color::Rgb(254, 128, 25),
                rosa: Color::Rgb(250, 189, 47),
                cian: Color::Rgb(142, 192, 124),
                verde: Color::Rgb(184, 187, 38),
                amarillo: Color::Rgb(250, 189, 47),
                rojo: Color::Rgb(251, 73, 52),
                tenue: Color::Rgb(168, 153, 132),
                fondo_sel: Color::Rgb(60, 56, 54),
                texto: Color::Rgb(235, 219, 178),
                texto_sec: Color::Rgb(250, 189, 47),
                texto_brillante: Color::Rgb(251, 241, 199),
                texto_sel: Color::Rgb(254, 128, 25),
                texto_inv: Color::Rgb(40, 40, 40),
            },
            Self::Dracula => Paleta {
                acento: Color::Rgb(189, 147, 249),
                rosa: Color::Rgb(255, 121, 198),
                cian: Color::Rgb(139, 233, 253),
                verde: Color::Rgb(80, 250, 123),
                amarillo: Color::Rgb(241, 250, 140),
                rojo: Color::Rgb(255, 85, 85),
                tenue: Color::Rgb(98, 114, 164),
                fondo_sel: Color::Rgb(68, 71, 90),
                texto: Color::Rgb(248, 248, 242),
                texto_sec: Color::Rgb(255, 121, 198),
                texto_brillante: Color::Rgb(255, 255, 255),
                texto_sel: Color::Rgb(80, 250, 123),
                texto_inv: Color::Rgb(40, 42, 54),
            },
            Self::Matrix => Paleta {
                acento: Color::Rgb(0, 255, 102),
                rosa: Color::Rgb(115, 255, 150),
                cian: Color::Rgb(57, 211, 83),
                verde: Color::Rgb(0, 255, 102),
                amarillo: Color::Rgb(180, 255, 130),
                rojo: Color::Rgb(255, 95, 95),
                tenue: Color::Rgb(46, 125, 65),
                fondo_sel: Color::Rgb(16, 48, 24),
                texto: Color::Rgb(124, 255, 143),
                texto_sec: Color::Rgb(57, 211, 83),
                texto_brillante: Color::Rgb(200, 255, 210),
                texto_sel: Color::Rgb(0, 255, 102),
                texto_inv: Color::Rgb(5, 18, 8),
            },
            Self::Amber => Paleta {
                acento: Color::Rgb(255, 159, 28),
                rosa: Color::Rgb(255, 209, 102),
                cian: Color::Rgb(244, 162, 97),
                verde: Color::Rgb(233, 196, 106),
                amarillo: Color::Rgb(255, 209, 102),
                rojo: Color::Rgb(231, 111, 81),
                tenue: Color::Rgb(158, 107, 52),
                fondo_sel: Color::Rgb(56, 36, 14),
                texto: Color::Rgb(255, 209, 102),
                texto_sec: Color::Rgb(244, 162, 97),
                texto_brillante: Color::Rgb(255, 236, 179),
                texto_sel: Color::Rgb(255, 159, 28),
                texto_inv: Color::Rgb(24, 14, 4),
            },
        }
    }
}

#[derive(Clone, Debug)]
pub enum Letra {
    Sincronizada(Vec<(f64, String)>),
    Plana(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct Caratula {
    pub id: String,
    pub ancho: usize,
    pub alto: usize,
    pub rgb: Vec<u8>,
}

pub enum Msg {
    Mpv(Value),
    MpvError(String),
    Busqueda {
        seq: u64,
        consulta: String,
        tab: TabBusqueda,
        res: Result<Vec<Elemento>, String>,
    },
    Coleccion {
        seq: u64,
        titulo: String,
        canciones: Vec<Cancion>,
        guardar_directo: bool,
    },
    Artista {
        seq: u64,
        res: Option<DetalleArtista>,
    },
    UrlResuelta {
        seq: u64,
        titulo: String,
        canciones: Vec<Cancion>,
    },
    Radio {
        id: String,
        para_autoplay: bool,
        canciones: Vec<Cancion>,
    },
    Letra(u64, Option<Letra>),
    Caratula(Caratula),
    StreamPrefetch {
        id: String,
        url: String,
    },
    DescargaProgreso {
        nombre: String,
        actual: usize,
        total: usize,
        cancion: String,
        id_ok: Option<(String, PathBuf)>,
    },
    DescargaFin {
        nombre: String,
        ok: usize,
        fallos: usize,
    },
    ImportProgreso {
        nombre: String,
        actual: usize,
        total: usize,
        cancion: String,
    },
    ImportFin {
        nombre: String,
        canciones: Vec<Cancion>,
        omitidas: usize,
    },
    ImportError(String),
}

pub fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

pub fn config_dir() -> PathBuf {
    home_dir().join(".config/termi-music")
}

pub fn cache_dir() -> PathBuf {
    home_dir().join(".cache/termi-music")
}

pub fn path_env() -> String {
    format!(
        "/opt/homebrew/bin:/usr/local/bin:{}",
        std::env::var("PATH").unwrap_or_default()
    )
}

pub fn cmd(bin: &str) -> Command {
    let mut c = Command::new(bin);
    c.env("PATH", path_env()).stdin(Stdio::null());
    c
}

/// Copia texto al portapapeles en macOS (`pbcopy`) o Linux (`wl-copy`, `xclip`, `xsel`).
pub fn copiar_portapapeles(texto: &str) -> bool {
    use std::io::Write;
    let candidatos: &[(&str, &[&str])] = &[
        ("pbcopy", &[]),
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];
    for (bin, args) in candidatos {
        let ok = Command::new(bin)
            .args(*args)
            .env("PATH", path_env())
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .and_then(|mut p| {
                if let Some(mut stdin) = p.stdin.take() {
                    stdin.write_all(texto.as_bytes())?;
                }
                p.wait()
            })
            .is_ok_and(|s| s.success());
        if ok {
            return true;
        }
    }
    false
}

pub fn url(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}")
}

pub fn limpio(t: &str) -> String {
    t.replace(|c: char| c.is_control(), " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn reloj(s: f64) -> String {
    let s = s.max(0.0) as u64;
    let h = s / 3600;
    if h > 0 {
        format!("{h}:{:02}:{:02}", (s % 3600) / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

pub fn es_url_youtube(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("http://") || s.starts_with("https://")
}

/// Extrae `(video_id, playlist_id)` de una URL de YouTube / YouTube Music.
pub fn parsear_url_youtube(s: &str) -> (Option<String>, Option<String>) {
    let s = s.trim();
    let mut vid = None;
    let mut list = None;
    if let Some((_, resto)) = s.split_once("youtu.be/") {
        let id = resto.split(['?', '&', '/', '#']).next().unwrap_or("");
        if id.len() == 11 {
            vid = Some(id.to_string());
        }
    }
    if let Some((_, query)) = s.split_once('?') {
        let query = query.split('#').next().unwrap_or(query);
        for par in query.split('&') {
            if let Some((k, v)) = par.split_once('=') {
                if k == "v" && !v.is_empty() {
                    vid = Some(v.to_string());
                } else if k == "list" && !v.is_empty() {
                    list = Some(v.to_string());
                }
            }
        }
    }
    (vid, list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsea_urls_youtube() {
        assert_eq!(
            parsear_url_youtube("https://www.youtube.com/watch?v=khnokW3Mw24"),
            (Some("khnokW3Mw24".into()), None)
        );
        assert_eq!(
            parsear_url_youtube("https://youtu.be/9buESJSPxk4?si=abc"),
            (Some("9buESJSPxk4".into()), None)
        );
        assert_eq!(
            parsear_url_youtube("https://music.youtube.com/playlist?list=PLqmMe-kkl4c3OAYDkBdoPPctCyRAsNe1f"),
            (None, Some("PLqmMe-kkl4c3OAYDkBdoPPctCyRAsNe1f".into()))
        );
        assert_eq!(
            parsear_url_youtube("https://music.youtube.com/watch?v=khnokW3Mw24&list=RDAMVMkhnokW3Mw24"),
            (Some("khnokW3Mw24".into()), Some("RDAMVMkhnokW3Mw24".into()))
        );
    }

    #[test]
    fn filtros_eq_y_norm() {
        assert_eq!(PresetEq::Plano.filtro_mpv(false), "");
        assert!(PresetEq::Plano.filtro_mpv(true).contains("dynaudnorm"));
        assert!(PresetEq::Graves.filtro_mpv(true).contains("equalizer"));
    }

    #[test]
    fn reloj_con_horas() {
        assert_eq!(reloj(65.0), "1:05");
        assert_eq!(reloj(3661.0), "1:01:01");
    }
}
