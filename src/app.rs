use crate::{
    estado::{self, EstadoGuardado, LISTA_FAVORITOS},
    idiomas::{self, t},
    medios,
    mpv::Reproductor,
    tipos::{
        copiar_portapapeles, es_url_youtube, home_dir, url, Cancion, Caratula, DetalleArtista,
        Elemento, Letra, ModoRepeticion, Msg, Paleta, PresetEq, TabBusqueda, Tema,
    },
    transferir::{self, FormatoExport},
    youtube,
};
use ratatui::{
    crossterm::event::{
        KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    },
    layout::Rect,
    widgets::ListState,
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::PathBuf,
    sync::mpsc::Sender,
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default)]
pub struct InputTexto {
    pub texto: String,
    pub cursor: usize, // índice en chars
}

impl InputTexto {
    pub fn nuevo(inicial: impl Into<String>) -> Self {
        let texto = inicial.into();
        let cursor = texto.chars().count();
        Self { texto, cursor }
    }

    fn byte_idx(&self, char_idx: usize) -> usize {
        self.texto
            .char_indices()
            .nth(char_idx)
            .map_or(self.texto.len(), |(b, _)| b)
    }

    pub fn insertar(&mut self, c: char) {
        let b = self.byte_idx(self.cursor);
        self.texto.insert(b, c);
        self.cursor += 1;
    }

    pub fn borrar_atras(&mut self) {
        if self.cursor > 0 {
            let b0 = self.byte_idx(self.cursor - 1);
            let b1 = self.byte_idx(self.cursor);
            self.texto.replace_range(b0..b1, "");
            self.cursor -= 1;
        }
    }

    pub fn borrar_delante(&mut self) {
        let len = self.texto.chars().count();
        if self.cursor < len {
            let b0 = self.byte_idx(self.cursor);
            let b1 = self.byte_idx(self.cursor + 1);
            self.texto.replace_range(b0..b1, "");
        }
    }

    pub fn borrar_palabra(&mut self) {
        while self.cursor > 0 {
            let prev = self.texto.chars().nth(self.cursor - 1).unwrap_or(' ');
            self.borrar_atras();
            if prev.is_whitespace() {
                break;
            }
        }
    }

    pub fn limpiar(&mut self) {
        self.texto.clear();
        self.cursor = 0;
    }

    pub fn izq(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn der(&mut self) {
        self.cursor = (self.cursor + 1).min(self.texto.chars().count());
    }

    pub fn inicio(&mut self) {
        self.cursor = 0;
    }

    pub fn fin(&mut self) {
        self.cursor = self.texto.chars().count();
    }

    pub fn partes_cursor(&self) -> (&str, &str) {
        let b = self.byte_idx(self.cursor);
        (&self.texto[..b], &self.texto[b..])
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Foco {
    Biblioteca,
    Contenido,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EntradaBiblioteca {
    Favoritos,
    Recientes,
    Descargas,
    Lista(usize),
}

#[derive(Clone)]
pub enum VistaDerecha {
    Biblioteca,
    Cola,
    Letras,
    Busqueda {
        consulta: String,
        tab: TabBusqueda,
        items: Vec<Elemento>,
        marcas: Vec<bool>,
        sel: ListState,
    },
    Artista {
        detalle: DetalleArtista,
        en_albumes: bool,
        sel_cancion: ListState,
        sel_album: ListState,
        previa: Box<VistaDerecha>,
    },
    Coleccion {
        titulo: String,
        canciones: Vec<Cancion>,
        sel: ListState,
        previa: Box<VistaDerecha>,
    },
}

pub enum Modal {
    Ninguno,
    Buscar { input: InputTexto, tab: TabBusqueda },
    NuevaLista { input: InputTexto },
    RenombrarLista { original: String, input: InputTexto },
    ConfirmarBorrar { nombre: String },
    ConfirmarBorrarDescarga { id: String, titulo: String },
    ConfirmarBorrarTodasDescargas { total: usize },
    Filtrar { input: InputTexto },
    Importar { input: InputTexto },
    Exportar {
        nombre: String,
        canciones: Vec<Cancion>,
        sel: usize,
    },
    Ayuda { scroll: u16 },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SleepTimer {
    Apagado,
    Hasta(Instant),
    AlAcabarPista,
}

#[derive(Clone, Default)]
pub struct ProgresoDescarga {
    pub nombre: String,
    pub actual: usize,
    pub total: usize,
    pub cancion: String,
}

/// Rectángulos clicables registrados por `ui::dibujar` en cada frame.
#[derive(Default, Clone)]
pub struct Zonas {
    pub biblioteca: Rect,
    pub contenido: Rect,
    pub tabs: [Rect; 5],
    pub barra_progreso: Rect,
    pub btn_prev: Rect,
    pub btn_play: Rect,
    pub btn_next: Rect,
    pub btn_shuffle: Rect,
    pub btn_repeat: Rect,
    pub btn_auto: Rect,
    pub btn_fav: Rect,
    pub btn_letra: Rect,
    pub btn_mute: Rect,
    pub barra_vol: Rect,
}

pub struct App {
    pub dir: PathBuf,
    // Biblioteca
    pub favoritos: Vec<Cancion>,
    pub fav_ids: HashSet<String>,
    pub historial: Vec<Cancion>,
    pub offline: HashMap<String, PathBuf>,
    pub listas: Vec<(String, Vec<Cancion>)>,
    pub sel_bib: ListState,
    pub sel_cancion: ListState,
    pub filtro: String,
    pub foco: Foco,
    pub vista: VistaDerecha,
    pub modal: Modal,
    // Reproductor y cola
    pub mpv: Reproductor,
    pub cola: Vec<Cancion>,
    pub orden_original: Vec<Cancion>,
    pub pos: usize,
    pub nombre_cola: String,
    pub sel_cola: ListState,
    pub tiempo: f64,
    pub duracion: f64,
    pub pausa: bool,
    pub volumen: f64,
    pub silencio: bool,
    pub cargando: bool,
    pub sonando: bool,
    pub sonando_local: bool,
    pub titulo_mpv: String,
    pub aleatorio: bool,
    pub repetir: ModoRepeticion,
    pub autoplay: bool,
    pub normalizar: bool,
    pub eq: PresetEq,
    pub sleep_timer: SleepTimer,
    pub ultimo_error_mpv: String,
    fallos_consecutivos: usize,
    // Prefetch de stream URL para transiciones rápidas
    pub prefetch_cache: HashMap<String, (String, Instant)>,
    prefetch_en_curso: Option<String>,
    usando_prefetch_actual: bool,
    autoplay_solicitado_para: Option<String>,
    // Letras y carátula
    pub letra: Option<Letra>,
    pub letra_aviso: &'static str,
    pub letra_scroll: isize,
    pub pedido_letra: u64,
    pub desfase: f64,
    pub ultimo_time_pos_en: Instant,
    pub ultimo_verso_karaoke: isize,
    pub cambio_verso_en: Instant,
    pub iniciado_en: Instant,
    pub caratula: Option<Caratula>,
    pub ver_caratula: bool,
    // Búsqueda, descargas, temas y varios
    pub seq_busqueda: u64,
    pub cache_busqueda: HashMap<(String, usize), Vec<Elemento>>,
    pub buscando: bool,
    pub descarga: Option<ProgresoDescarga>,
    pub importacion: Option<ProgresoDescarga>,
    pub tema: Tema,
    pub aviso: (String, Instant),
    pub tick: u64,
    pub tx: Sender<Msg>,
    pub salir: bool,
    // Ratón
    pub zonas: Zonas,
    ultimo_clic: Option<(Instant, u16, u16)>,
    ultimo_titulo_ventana: String,
}

impl App {
    pub fn nueva(tx: Sender<Msg>) -> Result<Self, Box<dyn std::error::Error>> {
        let dir = home_dir().join("Music/listas");
        fs::create_dir_all(&dir)?;
        let guardado = EstadoGuardado::cargar();
        let af = guardado.eq.filtro_mpv(guardado.normalizar);
        let mut mpv = Reproductor::nuevo(tx.clone(), guardado.volumen, &af)?;
        if guardado.silencio {
            mpv.poner_silencio(true);
        }

        let (favoritos, fav_ids) = estado::leer_favoritos(&dir);
        let historial = estado::leer_historial();
        let offline = estado::cargar_offline();
        let listas = estado::leer_listas(&dir);

        let idx_inicial = if !guardado.ultima_lista.is_empty() {
            listas
                .iter()
                .position(|(n, _)| n == &guardado.ultima_lista)
                .map(|i| i + 3)
                .unwrap_or(0)
        } else if !listas.is_empty() {
            3
        } else {
            0
        };

        Ok(Self {
            dir,
            favoritos,
            fav_ids,
            historial,
            offline,
            listas,
            sel_bib: ListState::default().with_selected(Some(idx_inicial)),
            sel_cancion: ListState::default().with_selected(Some(0)),
            filtro: String::new(),
            foco: Foco::Biblioteca,
            vista: VistaDerecha::Biblioteca,
            modal: Modal::Ninguno,
            mpv,
            cola: vec![],
            orden_original: vec![],
            pos: 0,
            nombre_cola: String::new(),
            sel_cola: ListState::default(),
            tiempo: 0.0,
            duracion: 0.0,
            pausa: false,
            volumen: guardado.volumen,
            silencio: guardado.silencio,
            cargando: false,
            sonando: false,
            sonando_local: false,
            titulo_mpv: String::new(),
            aleatorio: guardado.aleatorio,
            repetir: guardado.repetir,
            autoplay: guardado.autoplay,
            normalizar: guardado.normalizar,
            eq: guardado.eq,
            sleep_timer: SleepTimer::Apagado,
            ultimo_error_mpv: String::new(),
            fallos_consecutivos: 0,
            prefetch_cache: HashMap::new(),
            prefetch_en_curso: None,
            usando_prefetch_actual: false,
            autoplay_solicitado_para: None,
            letra: None,
            letra_aviso: "",
            letra_scroll: 0,
            pedido_letra: 0,
            desfase: 0.0,
            ultimo_time_pos_en: Instant::now(),
            ultimo_verso_karaoke: -99,
            cambio_verso_en: Instant::now(),
            iniciado_en: Instant::now(),
            caratula: None,
            ver_caratula: guardado.ver_caratula,
            seq_busqueda: 0,
            cache_busqueda: HashMap::new(),
            buscando: false,
            descarga: None,
            importacion: None,
            tema: guardado.tema,
            aviso: (String::new(), Instant::now()),
            tick: 0,
            tx,
            salir: false,
            zonas: Zonas::default(),
            ultimo_clic: None,
            ultimo_titulo_ventana: String::new(),
        })
    }

    pub fn paleta(&self) -> Paleta {
        self.tema.paleta()
    }

    /// Tiempo de reproducción interpolado a ~30fps entre reportes de `mpv`.
    pub fn tiempo_suave(&self) -> f64 {
        if self.sonando && !self.pausa && !self.cargando {
            self.tiempo + self.ultimo_time_pos_en.elapsed().as_secs_f64().min(0.45)
        } else {
            self.tiempo
        }
    }

    pub fn guardar_estado(&self) {
        let ultima_lista = match self.entrada_biblioteca() {
            EntradaBiblioteca::Lista(i) => self
                .listas
                .get(i)
                .map(|(n, _)| n.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        EstadoGuardado {
            volumen: self.volumen,
            silencio: self.silencio,
            aleatorio: self.aleatorio,
            repetir: self.repetir,
            autoplay: self.autoplay,
            normalizar: self.normalizar,
            eq: self.eq,
            tema: self.tema,
            ver_caratula: self.ver_caratula,
            ultima_lista,
        }
        .guardar();
    }

    pub fn avisar(&mut self, s: impl Into<String>) {
        self.aviso = (s.into(), Instant::now());
    }

    pub fn total_entradas_bib(&self) -> usize {
        3 + self.listas.len()
    }

    pub fn entrada_biblioteca(&self) -> EntradaBiblioteca {
        match self.sel_bib.selected().unwrap_or(0) {
            0 => EntradaBiblioteca::Favoritos,
            1 => EntradaBiblioteca::Recientes,
            2 => EntradaBiblioteca::Descargas,
            i => {
                let idx = i - 3;
                if idx < self.listas.len() {
                    EntradaBiblioteca::Lista(idx)
                } else {
                    EntradaBiblioteca::Favoritos
                }
            }
        }
    }

    pub fn lista_usuario_actual(&self) -> Option<(usize, String, Vec<Cancion>)> {
        match self.entrada_biblioteca() {
            EntradaBiblioteca::Lista(i) => self
                .listas
                .get(i)
                .map(|(n, c)| (i, n.clone(), c.clone())),
            _ => self
                .listas
                .first()
                .map(|(n, c)| (0, n.clone(), c.clone())),
        }
    }

    pub fn nombre_y_canciones_actuales(&self) -> (String, Vec<Cancion>) {
        match self.entrada_biblioteca() {
            EntradaBiblioteca::Favoritos => (t("Favoritos").into(), self.favoritos.clone()),
            EntradaBiblioteca::Recientes => (t("Recientes").into(), self.historial.clone()),
            EntradaBiblioteca::Descargas => (
                t("Descargas").into(),
                estado::canciones_offline(&self.offline, &self.listas, &self.favoritos, &self.historial),
            ),
            EntradaBiblioteca::Lista(i) => self
                .listas
                .get(i)
                .cloned()
                .unwrap_or_else(|| (t("Canciones").into(), vec![])),
        }
    }

    /// Devuelve `(nombre, vec_con_indice_original)` aplicando el filtro activo.
    pub fn canciones_visibles_biblioteca(&self) -> (String, Vec<(usize, Cancion)>) {
        let (nombre, cs) = self.nombre_y_canciones_actuales();
        let f = self.filtro.trim().to_lowercase();
        let filtradas = cs
            .into_iter()
            .enumerate()
            .filter(|(_, c)| f.is_empty() || c.titulo.to_lowercase().contains(&f))
            .collect();
        (nombre, filtradas)
    }

    pub fn cancion_actual(&self) -> Option<&Cancion> {
        self.cola.get(self.pos)
    }

    pub fn es_favorita(&self, id: &str) -> bool {
        self.fav_ids.contains(id)
    }

    pub fn es_offline(&self, id: &str) -> bool {
        self.offline.get(id).is_some_and(|p| p.is_file())
    }

    pub fn actualizar_titulo_terminal(&mut self) {
        let nuevo = if self.sonando {
            let estado = if self.pausa { "❚❚" } else { "▶" };
            let tit = self
                .cancion_actual()
                .map(|c| c.titulo.as_str())
                .unwrap_or(&self.titulo_mpv);
            format!("{estado} {tit} — Termi-Music")
        } else {
            "♫ Termi-Music".to_string()
        };
        if nuevo != self.ultimo_titulo_ventana {
            self.ultimo_titulo_ventana = nuevo.clone();
            let mut out = std::io::stdout();
            let _ = write!(out, "\x1b]0;{nuevo}\x07");
            let _ = out.flush();
        }
    }

    // ───────────────────────── Reproducción y cola ─────────────────────────

    pub fn iniciar_cola(
        &mut self,
        nombre: String,
        canciones: Vec<Cancion>,
        desde: usize,
        pedir_radio_de: Option<String>,
    ) {
        if canciones.is_empty() {
            return self.avisar(t("La lista está vacía: pulsa / para buscar y añadir canciones"));
        }
        let desde = desde.min(canciones.len() - 1);
        self.nombre_cola = nombre;
        self.orden_original = canciones.clone();
        if self.aleatorio && canciones.len() > 1 {
            let elegida = canciones[desde].clone();
            let mut resto: Vec<Cancion> = canciones
                .into_iter()
                .enumerate()
                .filter(|(i, _)| *i != desde)
                .map(|(_, c)| c)
                .collect();
            self.mezclar_vec(&mut resto);
            let mut nueva_cola = Vec::with_capacity(resto.len() + 1);
            nueva_cola.push(elegida);
            nueva_cola.extend(resto);
            self.cola = nueva_cola;
            self.pos = 0;
        } else {
            self.cola = canciones;
            self.pos = desde;
        }
        self.sel_cola.select(Some(self.pos));
        self.fallos_consecutivos = 0;
        self.autoplay_solicitado_para = None;

        if let Some(id) = pedir_radio_de {
            let tx = self.tx.clone();
            thread::spawn(move || {
                let resto = youtube::radio(&id);
                let _ = tx.send(Msg::Radio {
                    id,
                    para_autoplay: false,
                    canciones: resto,
                });
            });
        }

        self.reproducir_posicion_actual();
    }

    fn reproducir_posicion_actual(&mut self) {
        let Some(c) = self.cola.get(self.pos).cloned() else {
            self.sonando = false;
            self.cargando = false;
            return;
        };
        self.mpv.asegurar_vivo(self.volumen);
        self.sel_cola.select(Some(self.pos));
        self.tiempo = 0.0;
        self.duracion = 0.0;
        self.desfase = 0.0;
        self.letra = None;
        self.letra_scroll = 0;
        self.pedido_letra += 1;
        self.cargando = true;
        self.sonando = true;
        self.pausa = false;
        self.ultimo_error_mpv.clear();

        // Elegir fuente: 1) archivo local offline (0ms), 2) stream URL prefetched (<25m), 3) URL YouTube
        let fuente = if let Some(ruta) = self.offline.get(&c.id).filter(|p| p.is_file()) {
            self.sonando_local = true;
            self.usando_prefetch_actual = false;
            ruta.to_string_lossy().into_owned()
        } else if let Some((u, ts)) = self.prefetch_cache.get(&c.id) {
            if ts.elapsed() < Duration::from_secs(25 * 60) {
                self.sonando_local = false;
                self.usando_prefetch_actual = true;
                u.clone()
            } else {
                self.sonando_local = false;
                self.usando_prefetch_actual = false;
                url(&c.id)
            }
        } else {
            self.sonando_local = false;
            self.usando_prefetch_actual = false;
            url(&c.id)
        };

        self.mpv.cargar(&fuente);
        estado::registrar_historial(&mut self.historial, &c);

        // Solicitar carátula si cambió
        if self.caratula.as_ref().map(|k| k.id.as_str()) != Some(c.id.as_str()) {
            medios::pedir_caratula(c.id.clone(), self.tx.clone());
        }

        // Si estamos en vista letras, pedir letra de inmediato (si es local ya casi tiene duración, o en playback-restart)
        if matches!(self.vista, VistaDerecha::Letras) {
            self.cargar_letra();
        }
        self.actualizar_titulo_terminal();
    }

    fn siguiente_pista(&mut self, manual: bool) {
        if self.cola.is_empty() {
            return;
        }
        if !manual && self.repetir == ModoRepeticion::Una {
            self.reproducir_posicion_actual();
            return;
        }
        if self.pos + 1 < self.cola.len() {
            self.pos += 1;
            self.reproducir_posicion_actual();
        } else if self.repetir == ModoRepeticion::Cola {
            self.pos = 0;
            self.reproducir_posicion_actual();
        } else if self.autoplay {
            // Pedir más canciones de radio a partir de la última
            if let Some(ultima) = self.cola.last().cloned() {
                if self.autoplay_solicitado_para.as_deref() != Some(ultima.id.as_str()) {
                    self.autoplay_solicitado_para = Some(ultima.id.clone());
                    self.avisar(format!("∞ {}…", t("Autoplay")));
                    let tx = self.tx.clone();
                    let id = ultima.id;
                    thread::spawn(move || {
                        let nuevas = youtube::radio(&id);
                        let _ = tx.send(Msg::Radio {
                            id,
                            para_autoplay: true,
                            canciones: nuevas,
                        });
                    });
                }
            }
        } else {
            self.sonando = false;
            self.cargando = false;
            self.mpv.detener();
        }
    }

    fn anterior_pista(&mut self) {
        if self.cola.is_empty() {
            return;
        }
        if self.tiempo > 4.0 {
            self.mpv.buscar_abs(0.0);
            return;
        }
        if self.pos > 0 {
            self.pos -= 1;
            self.reproducir_posicion_actual();
        } else if self.repetir == ModoRepeticion::Cola {
            self.pos = self.cola.len() - 1;
            self.reproducir_posicion_actual();
        } else {
            self.mpv.buscar_abs(0.0);
        }
    }

    fn encolar(&mut self, c: Cancion, siguiente: bool) {
        if self.cola.is_empty() {
            self.iniciar_cola(t("Sonando").into(), vec![c], 0, None);
            return;
        }
        if siguiente {
            let idx = (self.pos + 1).min(self.cola.len());
            self.cola.insert(idx, c.clone());
            self.orden_original.push(c.clone());
            self.avisar(format!("▸▸ {}: {}", t("Sonará siguiente"), c.titulo));
        } else {
            self.cola.push(c.clone());
            self.orden_original.push(c.clone());
            self.avisar(format!("＋ {}: {}", t("Encolada"), c.titulo));
        }
    }

    fn alternar_aleatorio(&mut self) {
        self.aleatorio = !self.aleatorio;
        if self.cola.len() > 1 {
            let actual = self.cola.get(self.pos).cloned();
            if self.aleatorio {
                if let Some(act) = actual {
                    let mut resto: Vec<Cancion> = self
                        .cola
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != self.pos)
                        .map(|(_, c)| c.clone())
                        .collect();
                    self.mezclar_vec(&mut resto);
                    let mut nueva = Vec::with_capacity(self.cola.len());
                    nueva.push(act);
                    nueva.extend(resto);
                    self.cola = nueva;
                    self.pos = 0;
                    self.sel_cola.select(Some(0));
                }
            } else if !self.orden_original.is_empty() {
                self.cola = self.orden_original.clone();
                if let Some(act) = actual {
                    self.pos = self.cola.iter().position(|c| c.id == act.id).unwrap_or(0);
                    self.sel_cola.select(Some(self.pos));
                }
            }
        }
        self.guardar_estado();
        self.avisar(format!(
            "⇄ {}: {}",
            t("Aleatorio"),
            if self.aleatorio { "ON" } else { "OFF" }
        ));
    }

    fn mezclar_vec<T>(&self, v: &mut [T]) {
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0x9e37_79b9_7f4a_7c15, |d| d.as_nanos() as u64)
            ^ (self.tick.wrapping_mul(0x517c_c1b7_2722_0a95));
        for i in (1..v.len()).rev() {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = ((seed >> 33) as usize) % (i + 1);
            v.swap(i, j);
        }
    }

    fn ciclar_repetir(&mut self) {
        self.repetir = self.repetir.siguiente();
        self.guardar_estado();
        let et = match self.repetir {
            ModoRepeticion::No => t("Desactivado"),
            ModoRepeticion::Cola => "∞",
            ModoRepeticion::Una => "1",
        };
        self.avisar(format!("↻ {}: {et}", t("Repetir")));
    }

    fn alternar_autoplay(&mut self) {
        self.autoplay = !self.autoplay;
        self.guardar_estado();
        self.avisar(format!(
            "∞ {}: {}",
            t("Autoplay"),
            if self.autoplay { "ON" } else { "OFF" }
        ));
    }

    fn ciclar_eq(&mut self) {
        self.eq = self.eq.siguiente();
        let af = self.eq.filtro_mpv(self.normalizar);
        self.mpv.aplicar_af(&af);
        self.guardar_estado();
        self.avisar(format!("≋ EQ: {}", t(self.eq.nombre())));
    }

    fn alternar_normalizar(&mut self) {
        self.normalizar = !self.normalizar;
        let af = self.eq.filtro_mpv(self.normalizar);
        self.mpv.aplicar_af(&af);
        self.guardar_estado();
        self.avisar(format!(
            "≈ {}: {}",
            t("Normalizar"),
            if self.normalizar { "ON" } else { "OFF" }
        ));
    }

    fn ciclar_sleep_timer(&mut self) {
        let ahora = Instant::now();
        self.sleep_timer = match self.sleep_timer {
            SleepTimer::Apagado => SleepTimer::Hasta(ahora + Duration::from_secs(15 * 60)),
            SleepTimer::Hasta(t_fin) => {
                let mins = t_fin.saturating_duration_since(ahora).as_secs() / 60;
                if mins <= 16 {
                    SleepTimer::Hasta(ahora + Duration::from_secs(30 * 60))
                } else if mins <= 31 {
                    SleepTimer::Hasta(ahora + Duration::from_secs(45 * 60))
                } else if mins <= 46 {
                    SleepTimer::Hasta(ahora + Duration::from_secs(60 * 60))
                } else {
                    SleepTimer::AlAcabarPista
                }
            }
            SleepTimer::AlAcabarPista => SleepTimer::Apagado,
        };
        let msg = match self.sleep_timer {
            SleepTimer::Apagado => format!("◔ {}: {}", t("Temporizador"), t("Desactivado")),
            SleepTimer::AlAcabarPista => format!("◔ {}: {}", t("Temporizador"), t("Al acabar pista")),
            SleepTimer::Hasta(t_fin) => {
                let m = (t_fin.saturating_duration_since(ahora).as_secs() + 59) / 60;
                format!("◔ {}: {m} min", t("Temporizador"))
            }
        };
        self.avisar(msg);
    }

    pub fn revisar_timers_y_prefetch(&mut self) {
        // Sleep timer por tiempo
        if let SleepTimer::Hasta(fin) = self.sleep_timer {
            if Instant::now() >= fin {
                self.sleep_timer = SleepTimer::Apagado;
                self.mpv.pausar(true);
                self.avisar(format!("◔ {}", t("Temporizador")));
            }
        }
        // Prefetch de la siguiente canción si la actual ya lleva >=4s sonando
        if self.sonando && !self.cargando && !self.pausa && self.tiempo >= 4.0 {
            let siguiente = self.cola.get(self.pos + 1).or_else(|| {
                if self.repetir == ModoRepeticion::Cola {
                    self.cola.first()
                } else {
                    None
                }
            });
            if let Some(sig) = siguiente {
                let ya_local = self.es_offline(&sig.id);
                let ya_cache = self
                    .prefetch_cache
                    .get(&sig.id)
                    .is_some_and(|(_, ts)| ts.elapsed() < Duration::from_secs(20 * 60));
                if !ya_local
                    && !ya_cache
                    && self.prefetch_en_curso.as_deref() != Some(sig.id.as_str())
                {
                    self.prefetch_en_curso = Some(sig.id.clone());
                    let id = sig.id.clone();
                    let tx = self.tx.clone();
                    thread::spawn(move || {
                        if let Some(u) = youtube::prefetch_stream(&id) {
                            let _ = tx.send(Msg::StreamPrefetch { id, url: u });
                        }
                    });
                }
            }
        }
    }

    // ───────────────────────── Biblioteca y favoritos ─────────────────────────

    pub fn guardar_lista(&mut self, nombre: &str, canciones: &[Cancion]) {
        if let Err(e) = estado::escribir_tsv(&self.dir.join(format!("{nombre}.tsv")), canciones) {
            self.avisar(format!("{}: {e}", t("No pude guardar")));
            return;
        }
        self.listas = estado::leer_listas(&self.dir);
        if let Some(i) = self.listas.iter().position(|(n, _)| n == nombre) {
            self.sel_bib.select(Some(i + 3));
        }
        self.guardar_estado();
    }

    fn alternar_favorito(&mut self, c: Cancion) {
        if self.fav_ids.contains(&c.id) {
            self.fav_ids.remove(&c.id);
            self.favoritos.retain(|x| x.id != c.id);
            let _ = estado::escribir_tsv(&estado::ruta_favoritos(&self.dir), &self.favoritos);
            self.avisar(format!("♡ {}: {}", t("Quitada de Favoritos"), c.titulo));
        } else {
            self.fav_ids.insert(c.id.clone());
            self.favoritos.insert(0, c.clone());
            let _ = estado::escribir_tsv(&estado::ruta_favoritos(&self.dir), &self.favoritos);
            self.avisar(format!("♥ {}: {}", t("Añadida a Favoritos"), c.titulo));
        }
    }

    fn cancion_seleccionada_o_sonando(&self) -> Option<Cancion> {
        match &self.vista {
            VistaDerecha::Biblioteca if self.foco == Foco::Contenido => {
                let (_, cs) = self.canciones_visibles_biblioteca();
                self.sel_cancion
                    .selected()
                    .and_then(|i| cs.get(i))
                    .map(|(_, c)| c.clone())
            }
            VistaDerecha::Cola => self
                .sel_cola
                .selected()
                .and_then(|i| self.cola.get(i))
                .cloned(),
            VistaDerecha::Busqueda { tab, items, sel, .. }
                if matches!(tab, TabBusqueda::Canciones | TabBusqueda::Videos) =>
            {
                sel.selected().and_then(|i| items.get(i)).map(|e| Cancion {
                    id: e.id.clone(),
                    titulo: e.titulo.clone(),
                })
            }
            VistaDerecha::Artista {
                detalle,
                en_albumes,
                sel_cancion,
                ..
            } if !*en_albumes => sel_cancion
                .selected()
                .and_then(|i| detalle.canciones.get(i))
                .cloned(),
            VistaDerecha::Coleccion { canciones, sel, .. } => {
                sel.selected().and_then(|i| canciones.get(i)).cloned()
            }
            _ => self.cancion_actual().cloned(),
        }
        .or_else(|| self.cancion_actual().cloned())
    }

    fn compartir(&mut self) {
        let (nombre, cs) = match &self.vista {
            VistaDerecha::Cola => (self.nombre_cola.clone(), self.cola.clone()),
            VistaDerecha::Coleccion { titulo, canciones, .. } => (titulo.clone(), canciones.clone()),
            _ => self.nombre_y_canciones_actuales(),
        };
        if cs.is_empty() {
            return self.avisar(t("La lista está vacía"));
        }
        let ids: Vec<_> = cs.iter().take(50).map(|c| c.id.as_str()).collect();
        let link = format!(
            "https://www.youtube.com/watch_videos?video_ids={}",
            ids.join(",")
        );
        let ok = copiar_portapapeles(&link);
        self.avisar(if ok {
            format!("{} ({nombre})", t("✓ Enlace copiado al portapapeles"))
        } else {
            t("No pude copiar el enlace").into()
        });
    }

    fn iniciar_descarga(&mut self) {
        if self.descarga.is_some() {
            return self.avisar(t("↓ Ya hay una descarga en curso…"));
        }
        let (nombre, cs) = match &self.vista {
            VistaDerecha::Cola if self.foco == Foco::Contenido => {
                (self.nombre_cola.clone(), self.cola.clone())
            }
            VistaDerecha::Coleccion { titulo, canciones, .. } => (titulo.clone(), canciones.clone()),
            _ => self.nombre_y_canciones_actuales(),
        };
        if cs.is_empty() {
            return self.avisar(t("La lista está vacía"));
        }
        let nombre_seguro = nombre.replace('/', "-").trim_start_matches('.').to_string();
        let total = cs.len();
        self.descarga = Some(ProgresoDescarga {
            nombre: nombre_seguro.clone(),
            actual: 0,
            total,
            cancion: String::new(),
        });
        let tx = self.tx.clone();
        thread::spawn(move || youtube::descargar_lista(nombre_seguro, cs, tx));
    }

    fn iniciar_importacion(&mut self, fuente: String) {
        if self.importacion.is_some() {
            return self.avisar("↑ Ya hay una importación en curso…");
        }
        self.importacion = Some(ProgresoDescarga {
            nombre: "Importando".into(),
            actual: 0,
            total: 0,
            cancion: "Analizando enlace o archivo…".into(),
        });
        transferir::importar_en_segundo_plano(fuente, self.tx.clone());
    }

    fn abrir_exportar(&mut self) {
        let (nombre, cs) = match &self.vista {
            VistaDerecha::Cola => (
                if self.nombre_cola.is_empty() {
                    t("Sonando").into()
                } else {
                    self.nombre_cola.clone()
                },
                self.cola.clone(),
            ),
            VistaDerecha::Coleccion { titulo, canciones, .. } => (titulo.clone(), canciones.clone()),
            _ => self.nombre_y_canciones_actuales(),
        };
        if cs.is_empty() {
            return self.avisar(t("La lista está vacía"));
        }
        self.modal = Modal::Exportar {
            nombre,
            canciones: cs,
            sel: 0,
        };
    }

    fn nombre_unico_lista(&self, base: &str) -> String {
        let base = if base.trim().is_empty() || base.eq_ignore_ascii_case(LISTA_FAVORITOS) {
            "Importada"
        } else {
            base.trim()
        };
        if !self.listas.iter().any(|(n, _)| n.eq_ignore_ascii_case(base)) {
            return base.to_string();
        }
        for k in 2..=99 {
            let cand = format!("{base} ({k})");
            if !self.listas.iter().any(|(n, _)| n.eq_ignore_ascii_case(&cand)) {
                return cand;
            }
        }
        format!("{base}-{}", self.tick)
    }

    // ───────────────────────── Búsquedas y letras ─────────────────────────

    fn lanzar_busqueda(&mut self, consulta: String, tab: TabBusqueda) {
        let q = consulta.trim().to_string();
        if q.is_empty() {
            return;
        }
        if transferir::es_url_plataforma_importable(&q) {
            self.iniciar_importacion(q);
            return;
        }
        self.seq_busqueda += 1;
        let seq = self.seq_busqueda;

        // Si el usuario pegó un enlace de YouTube / YouTube Music
        if es_url_youtube(&q) {
            self.buscando = true;
            let tx = self.tx.clone();
            thread::spawn(move || {
                let (titulo, canciones) = youtube::resolver_url(&q);
                let _ = tx.send(Msg::UrlResuelta {
                    seq,
                    titulo,
                    canciones,
                });
            });
            return;
        }

        // Revisar caché de búsqueda en memoria
        if let Some(cached) = self.cache_busqueda.get(&(q.clone(), tab.indice())).cloned() {
            let marcas = vec![false; cached.len()];
            self.vista = VistaDerecha::Busqueda {
                consulta: q,
                tab,
                items: cached,
                marcas,
                sel: ListState::default().with_selected(Some(0)),
            };
            self.foco = Foco::Contenido;
            self.buscando = false;
            return;
        }

        self.buscando = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = youtube::buscar_por_tab(&q, tab);
            let _ = tx.send(Msg::Busqueda {
                seq,
                consulta: q,
                tab,
                res,
            });
        });
    }

    pub fn cargar_letra(&mut self) {
        self.pedido_letra += 1;
        self.letra = None;
        self.letra_scroll = 0;
        self.letra_aviso = t("♪ Buscando la letra…");
        let (id, titulo) = self.cancion_actual().map_or_else(
            || (String::new(), self.titulo_mpv.clone()),
            |c| (c.id.clone(), c.titulo.clone()),
        );
        if titulo.is_empty() {
            self.letra_aviso = t("Pon una canción para ver su letra");
            return;
        }
        medios::pedir_letra(self.pedido_letra, id, titulo, self.duracion, self.tx.clone());
    }

    // ───────────────────────── Recepción de mensajes ─────────────────────────

    pub fn recibir(&mut self, m: Msg) {
        match m {
            Msg::MpvError(e) => {
                self.ultimo_error_mpv = e;
            }
            Msg::Mpv(v) => match v["event"].as_str() {
                Some("start-file") => {
                    self.cargando = true;
                    self.sonando = true;
                    self.tiempo = 0.0;
                    self.duracion = 0.0;
                }
                Some("playback-restart") => {
                    self.cargando = false;
                    self.fallos_consecutivos = 0;
                    if matches!(self.vista, VistaDerecha::Letras) && self.letra.is_none() {
                        self.cargar_letra();
                    }
                    self.actualizar_titulo_terminal();
                }
                Some("end-file") => {
                    let reason = v["reason"].as_str().unwrap_or("");
                    match reason {
                        "eof" => {
                            if self.sleep_timer == SleepTimer::AlAcabarPista {
                                self.sleep_timer = SleepTimer::Apagado;
                                self.sonando = false;
                                self.cargando = false;
                                self.avisar(format!("◔ {}", t("Temporizador")));
                            } else {
                                self.siguiente_pista(false);
                            }
                        }
                        "error" => {
                            // Si falló una URL prefetched caducada, reintentar con YouTube normal una vez
                            if self.usando_prefetch_actual {
                                self.usando_prefetch_actual = false;
                                if let Some(c) = self.cancion_actual().cloned() {
                                    self.prefetch_cache.remove(&c.id);
                                    self.mpv.cargar(&url(&c.id));
                                    return;
                                }
                            }
                            self.cargando = false;
                            self.fallos_consecutivos += 1;
                            let detalle = if self.ultimo_error_mpv.contains("Sign in to confirm") {
                                t("YouTube pidió verificación (configura cookies en ~/.config/yt-dlp/config)").to_string()
                            } else if !self.ultimo_error_mpv.is_empty() {
                                let corto: String = self.ultimo_error_mpv.chars().take(70).collect();
                                format!("{}: {corto}", t("No se pudo reproducir esa canción"))
                            } else {
                                t("No se pudo reproducir esa canción").into()
                            };
                            self.avisar(detalle);
                            if self.fallos_consecutivos < 3 && self.pos + 1 < self.cola.len() {
                                self.siguiente_pista(false);
                            } else {
                                self.sonando = false;
                            }
                        }
                        _ => {}
                    }
                }
                Some("idle") => {
                    if !self.cargando {
                        self.sonando = false;
                    }
                    self.actualizar_titulo_terminal();
                }
                Some("property-change") => {
                    let d = &v["data"];
                    match v["name"].as_str() {
                        Some("time-pos") => {
                            if let Some(x) = d.as_f64() {
                                self.tiempo = x;
                                self.ultimo_time_pos_en = Instant::now();
                            }
                        }
                        Some("duration") => {
                            if let Some(x) = d.as_f64() {
                                self.duracion = x;
                            }
                        }
                        Some("pause") => {
                            self.pausa = d.as_bool().unwrap_or(false);
                            self.actualizar_titulo_terminal();
                        }
                        Some("volume") => {
                            if let Some(x) = d.as_f64() {
                                self.volumen = x;
                            }
                        }
                        Some("mute") => {
                            if let Some(x) = d.as_bool() {
                                self.silencio = x;
                            }
                        }
                        Some("media-title") => {
                            if let Some(s) = d.as_str() {
                                self.titulo_mpv = s.to_string();
                            }
                        }
                        _ => {}
                    }
                }
                _ => {}
            },
            Msg::Busqueda {
                seq,
                consulta,
                tab,
                res,
            } => {
                if seq != self.seq_busqueda {
                    return;
                }
                self.buscando = false;
                match res {
                    Ok(items) => {
                        self.cache_busqueda
                            .insert((consulta.clone(), tab.indice()), items.clone());
                        let marcas = vec![false; items.len()];
                        let sel = if items.is_empty() {
                            ListState::default()
                        } else {
                            ListState::default().with_selected(Some(0))
                        };
                        self.vista = VistaDerecha::Busqueda {
                            consulta,
                            tab,
                            items,
                            marcas,
                            sel,
                        };
                        self.foco = Foco::Contenido;
                    }
                    Err(e) => self.avisar(e),
                }
            }
            Msg::Coleccion {
                seq,
                titulo,
                canciones,
                guardar_directo,
            } => {
                if seq != self.seq_busqueda {
                    return;
                }
                self.buscando = false;
                if canciones.is_empty() {
                    self.avisar(t("Sin resultados"));
                } else if guardar_directo {
                    let nombre = titulo.replace('/', "-").trim_start_matches('.').to_string();
                    if self.listas.iter().any(|(n, _)| n.eq_ignore_ascii_case(&nombre)) {
                        self.avisar(t("Ya existe una lista con ese nombre"));
                    } else {
                        self.guardar_lista(&nombre, &canciones);
                        self.avisar(format!("✓ {nombre} ({})", canciones.len()));
                    }
                } else {
                    let previa = Box::new(self.vista.clone());
                    self.vista = VistaDerecha::Coleccion {
                        titulo,
                        canciones,
                        sel: ListState::default().with_selected(Some(0)),
                        previa,
                    };
                    self.foco = Foco::Contenido;
                }
            }
            Msg::Artista { seq, res } => {
                if seq != self.seq_busqueda {
                    return;
                }
                self.buscando = false;
                if let Some(detalle) = res {
                    let previa = Box::new(self.vista.clone());
                    let sel_cancion = if detalle.canciones.is_empty() {
                        ListState::default()
                    } else {
                        ListState::default().with_selected(Some(0))
                    };
                    let sel_album = if detalle.albumes.is_empty() {
                        ListState::default()
                    } else {
                        ListState::default().with_selected(Some(0))
                    };
                    self.vista = VistaDerecha::Artista {
                        en_albumes: detalle.canciones.is_empty(),
                        detalle,
                        sel_cancion,
                        sel_album,
                        previa,
                    };
                    self.foco = Foco::Contenido;
                } else {
                    self.avisar(t("Sin resultados"));
                }
            }
            Msg::UrlResuelta {
                seq,
                titulo,
                canciones,
            } => {
                if seq != self.seq_busqueda {
                    return;
                }
                self.buscando = false;
                if canciones.is_empty() {
                    self.avisar(t("Sin resultados"));
                } else if canciones.len() == 1 {
                    let id = canciones[0].id.clone();
                    let radio = if self.autoplay { Some(id) } else { None };
                    self.iniciar_cola(t("Radio").into(), canciones, 0, radio);
                } else {
                    let previa = Box::new(self.vista.clone());
                    self.vista = VistaDerecha::Coleccion {
                        titulo,
                        canciones,
                        sel: ListState::default().with_selected(Some(0)),
                        previa,
                    };
                    self.foco = Foco::Contenido;
                }
            }
            Msg::Radio {
                id,
                para_autoplay,
                canciones,
            } => {
                if canciones.is_empty() {
                    return;
                }
                let existentes: HashSet<String> = self.cola.iter().map(|c| c.id.clone()).collect();
                let nuevas: Vec<Cancion> = canciones
                    .into_iter()
                    .filter(|c| !existentes.contains(&c.id))
                    .collect();
                if nuevas.is_empty() {
                    return;
                }
                if para_autoplay {
                    if self.autoplay_solicitado_para.as_deref() == Some(id.as_str()) {
                        self.autoplay_solicitado_para = None;
                        let inicio_nuevo = self.cola.len();
                        self.cola.extend(nuevas.clone());
                        self.orden_original.extend(nuevas);
                        if !self.sonando || self.pos + 1 == inicio_nuevo {
                            self.pos = inicio_nuevo;
                            self.reproducir_posicion_actual();
                        }
                    }
                } else if self.cola.first().is_some_and(|c| c.id == id) && self.cola.len() == 1 {
                    self.cola.extend(nuevas.clone());
                    self.orden_original.extend(nuevas);
                }
            }
            Msg::Letra(n, l) if n == self.pedido_letra => {
                self.letra_aviso = t("No encontré letra para esta canción");
                self.letra = l;
                self.letra_scroll = 0;
            }
            Msg::Letra(..) => {}
            Msg::Caratula(car) => {
                if self.cancion_actual().is_some_and(|c| c.id == car.id) {
                    self.caratula = Some(car);
                }
            }
            Msg::StreamPrefetch { id, url } => {
                if self.prefetch_en_curso.as_deref() == Some(id.as_str()) {
                    self.prefetch_en_curso = None;
                }
                self.prefetch_cache.insert(id, (url, Instant::now()));
            }
            Msg::DescargaProgreso {
                nombre,
                actual,
                total,
                cancion,
                id_ok,
            } => {
                self.descarga = Some(ProgresoDescarga {
                    nombre,
                    actual,
                    total,
                    cancion,
                });
                if let Some((id, ruta)) = id_ok {
                    self.offline.insert(id, ruta);
                    estado::guardar_offline(&self.offline);
                }
            }
            Msg::DescargaFin { nombre, ok, fallos } => {
                self.descarga = None;
                if fallos == 0 {
                    self.avisar(format!("✓ {nombre}: {ok} offline (~/Music/descargas/{nombre})"));
                } else {
                    self.avisar(format!("↓ {nombre}: {ok} ok, {fallos} err"));
                }
            }
            Msg::ImportProgreso {
                nombre,
                actual,
                total,
                cancion,
            } => {
                self.importacion = Some(ProgresoDescarga {
                    nombre,
                    actual,
                    total,
                    cancion,
                });
            }
            Msg::ImportFin {
                nombre,
                canciones,
                omitidas,
            } => {
                self.importacion = None;
                let final_nombre = self.nombre_unico_lista(&nombre);
                let n = canciones.len();
                self.guardar_lista(&final_nombre, &canciones);
                self.vista = VistaDerecha::Biblioteca;
                self.foco = Foco::Contenido;
                self.sel_cancion.select(Some(0));
                if omitidas == 0 {
                    self.avisar(format!("✔ Importada «{final_nombre}» ({n} canciones)"));
                } else {
                    self.avisar(format!(
                        "✔ Importada «{final_nombre}» ({n} canciones, {omitidas} no encontradas)"
                    ));
                }
            }
            Msg::ImportError(e) => {
                self.importacion = None;
                self.avisar(format!("✗ {e}"));
            }
        }
    }

    // ───────────────────────── Teclado ─────────────────────────

    pub fn tecla(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            self.guardar_estado();
            self.salir = true;
            return;
        }

        // 1) Si hay un modal abierto, procesarlo primero
        if !matches!(self.modal, Modal::Ninguno) {
            self.tecla_modal(k);
            return;
        }

        // 2) Atajos globales de reproducción y sistema (siempre disponibles)
        if k.modifiers.contains(KeyModifiers::SHIFT) {
            match k.code {
                KeyCode::Right => {
                    self.mpv.buscar_rel(15.0);
                    return;
                }
                KeyCode::Left => {
                    self.mpv.buscar_rel(-15.0);
                    return;
                }
                _ => {}
            }
        }

        // Controles en vistas especiales (Búsqueda, Artista, Colección, Letras)
        match k.code {
            KeyCode::Char('?') => {
                self.modal = Modal::Ayuda { scroll: 0 };
                return;
            }
            KeyCode::Char('q') => {
                self.guardar_estado();
                self.salir = true;
                return;
            }
            KeyCode::Char('p') => {
                self.mpv.alternar_pausa();
                return;
            }
            KeyCode::Char('>') | KeyCode::Char('.') => {
                self.siguiente_pista(true);
                return;
            }
            KeyCode::Char('<') | KeyCode::Char(',') => {
                self.anterior_pista();
                return;
            }
            KeyCode::Right => {
                self.mpv.buscar_rel(5.0);
                return;
            }
            KeyCode::Left => {
                self.mpv.buscar_rel(-5.0);
                return;
            }
            KeyCode::Char('+') | KeyCode::Char('0') => {
                self.mpv.ajustar_volumen(5.0);
                self.guardar_estado();
                return;
            }
            KeyCode::Char('-') | KeyCode::Char('9') => {
                self.mpv.ajustar_volumen(-5.0);
                self.guardar_estado();
                return;
            }
            KeyCode::Char('m') => {
                self.mpv.alternar_silencio();
                self.silencio = !self.silencio;
                self.guardar_estado();
                return;
            }
            KeyCode::Char('S') => {
                self.alternar_aleatorio();
                return;
            }
            KeyCode::Char('R') => {
                self.ciclar_repetir();
                return;
            }
            KeyCode::Char('Y') => {
                self.alternar_autoplay();
                return;
            }
            KeyCode::Char('=') => {
                self.ciclar_eq();
                return;
            }
            KeyCode::Char('N') => {
                self.alternar_normalizar();
                return;
            }
            KeyCode::Char('t') => {
                self.ciclar_sleep_timer();
                return;
            }
            KeyCode::Char('T') => {
                self.tema = self.tema.siguiente();
                self.guardar_estado();
                self.avisar(format!("◐ {}", self.tema.nombre()));
                return;
            }
            KeyCode::Char('w') => {
                self.ver_caratula = !self.ver_caratula;
                self.guardar_estado();
                return;
            }
            KeyCode::Char('i') => {
                let nombre = idiomas::siguiente();
                self.avisar(format!("✓ {nombre}"));
                return;
            }
            KeyCode::Char('l') => {
                if matches!(self.vista, VistaDerecha::Letras) {
                    self.vista = VistaDerecha::Biblioteca;
                } else {
                    self.vista = VistaDerecha::Letras;
                    if self.letra.is_none() && self.sonando && !self.cargando {
                        self.cargar_letra();
                    }
                }
                return;
            }
            KeyCode::Char('v') => {
                if matches!(self.vista, VistaDerecha::Cola) {
                    self.vista = VistaDerecha::Biblioteca;
                } else if !self.cola.is_empty() {
                    self.vista = VistaDerecha::Cola;
                    self.foco = Foco::Contenido;
                }
                return;
            }
            KeyCode::Char('/') => {
                let tab = match &self.vista {
                    VistaDerecha::Busqueda { tab, .. } => *tab,
                    _ => TabBusqueda::Canciones,
                };
                self.modal = Modal::Buscar {
                    input: InputTexto::default(),
                    tab,
                };
                return;
            }
            KeyCode::Char('b') => {
                self.modal = Modal::Buscar {
                    input: InputTexto::default(),
                    tab: TabBusqueda::Albumes,
                };
                return;
            }
            KeyCode::Char('I') => {
                self.modal = Modal::Importar {
                    input: InputTexto::default(),
                };
                return;
            }
            KeyCode::Char('o') => {
                self.abrir_exportar();
                return;
            }
            KeyCode::Char('f') => {
                if let Some(c) = self.cancion_seleccionada_o_sonando() {
                    self.alternar_favorito(c);
                }
                return;
            }
            KeyCode::Char('y') => {
                if let Some(c) = self.cancion_seleccionada_o_sonando() {
                    let id = c.id.clone();
                    self.iniciar_cola(format!("{} · {}", t("Radio"), c.titulo), vec![c], 0, Some(id));
                    self.vista = VistaDerecha::Cola;
                    self.foco = Foco::Contenido;
                }
                return;
            }
            KeyCode::Char('z') | KeyCode::Char('[') => {
                self.desfase -= 0.5;
                return;
            }
            KeyCode::Char('c') | KeyCode::Char(']') => {
                self.desfase += 0.5;
                return;
            }
            _ => {}
        }

        // 3) Teclas específicas de la vista activa
        let vista_snapshot = self.vista.clone();
        match vista_snapshot {
            VistaDerecha::Busqueda { .. } => self.tecla_busqueda(k.code),
            VistaDerecha::Artista { .. } => self.tecla_artista(k.code),
            VistaDerecha::Coleccion { .. } => self.tecla_coleccion(k.code),
            VistaDerecha::Letras => self.tecla_letras(k.code),
            VistaDerecha::Cola => self.tecla_cola(k.code),
            VistaDerecha::Biblioteca => self.tecla_biblioteca(k.code),
        }
    }

    fn tecla_modal(&mut self, k: KeyEvent) {
        let modal = std::mem::replace(&mut self.modal, Modal::Ninguno);
        match modal {
            Modal::Ayuda { mut scroll } => match k.code {
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Enter => {}
                KeyCode::Down | KeyCode::Char('j') => {
                    scroll = scroll.saturating_add(1);
                    self.modal = Modal::Ayuda { scroll };
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    scroll = scroll.saturating_sub(1);
                    self.modal = Modal::Ayuda { scroll };
                }
                _ => self.modal = Modal::Ayuda { scroll },
            },
            Modal::ConfirmarBorrar { nombre } => match k.code {
                KeyCode::Enter | KeyCode::Char('s') | KeyCode::Char('y') | KeyCode::Char('o') => {
                    let ruta = self.dir.join(format!("{nombre}.tsv"));
                    if fs::remove_file(ruta).is_ok() {
                        self.listas = estado::leer_listas(&self.dir);
                        let max = self.total_entradas_bib().saturating_sub(1);
                        let sel = self.sel_bib.selected().unwrap_or(0).min(max);
                        self.sel_bib.select(Some(sel));
                        self.avisar(format!("✓ {}: {nombre}", t("Lista eliminada")));
                    }
                }
                _ => {}
            },
            Modal::ConfirmarBorrarDescarga { id, titulo } => match k.code {
                KeyCode::Enter | KeyCode::Char('s') | KeyCode::Char('y') | KeyCode::Char('o') => {
                    match estado::eliminar_descarga(&mut self.offline, &id) {
                        Ok(()) => {
                            let (_, visibles) = self.canciones_visibles_biblioteca();
                            let sel = self
                                .sel_cancion
                                .selected()
                                .unwrap_or(0)
                                .min(visibles.len().saturating_sub(1));
                            self.sel_cancion.select(if visibles.is_empty() { None } else { Some(sel) });
                            self.avisar(format!("✔ Descarga eliminada: {titulo}"));
                        }
                        Err(e) => self.avisar(format!("✗ {e}")),
                    }
                }
                _ => {}
            },
            Modal::ConfirmarBorrarTodasDescargas { .. } => match k.code {
                KeyCode::Enter | KeyCode::Char('s') | KeyCode::Char('y') | KeyCode::Char('o') => {
                    let n = estado::eliminar_todas_descargas(&mut self.offline);
                    self.sel_cancion.select(None);
                    self.avisar(format!("✔ Descargas eliminadas ({n})"));
                }
                _ => {}
            },
            Modal::Buscar { mut input, mut tab } => match k.code {
                KeyCode::Esc => {}
                KeyCode::Tab => {
                    tab = tab.siguiente();
                    self.modal = Modal::Buscar { input, tab };
                }
                KeyCode::BackTab => {
                    tab = tab.anterior();
                    self.modal = Modal::Buscar { input, tab };
                }
                KeyCode::Enter => {
                    let q = input.texto.trim().to_string();
                    if !q.is_empty() {
                        self.lanzar_busqueda(q, tab);
                    }
                }
                _ => {
                    Self::editar_input(&mut input, k);
                    self.modal = Modal::Buscar { input, tab };
                }
            },
            Modal::NuevaLista { mut input } => match k.code {
                KeyCode::Esc => {}
                KeyCode::Enter => {
                    let nombre = input.texto.trim().to_string();
                    if nombre.is_empty() {
                        return;
                    }
                    if nombre.contains('/')
                        || nombre.starts_with('.')
                        || nombre.eq_ignore_ascii_case(LISTA_FAVORITOS)
                    {
                        self.avisar(t("Nombre no válido"));
                    } else if self.listas.iter().any(|(n, _)| n.eq_ignore_ascii_case(&nombre)) {
                        self.avisar(t("Ya existe una lista con ese nombre"));
                    } else {
                        self.guardar_lista(&nombre, &[]);
                        self.avisar(format!("✓ {nombre}"));
                    }
                }
                _ => {
                    Self::editar_input(&mut input, k);
                    self.modal = Modal::NuevaLista { input };
                }
            },
            Modal::RenombrarLista {
                original,
                mut input,
            } => match k.code {
                KeyCode::Esc => {}
                KeyCode::Enter => {
                    let nuevo = input.texto.trim().to_string();
                    if nuevo.is_empty() || nuevo == original {
                        return;
                    }
                    if nuevo.contains('/')
                        || nuevo.starts_with('.')
                        || nuevo.eq_ignore_ascii_case(LISTA_FAVORITOS)
                    {
                        self.avisar(t("Nombre no válido"));
                    } else if self.listas.iter().any(|(n, _)| n.eq_ignore_ascii_case(&nuevo)) {
                        self.avisar(t("Ya existe una lista con ese nombre"));
                    } else {
                        let a = self.dir.join(format!("{original}.tsv"));
                        let b = self.dir.join(format!("{nuevo}.tsv"));
                        if fs::rename(a, b).is_ok() {
                            self.listas = estado::leer_listas(&self.dir);
                            if let Some(i) = self.listas.iter().position(|(n, _)| n == &nuevo) {
                                self.sel_bib.select(Some(i + 3));
                            }
                            self.avisar(format!("✓ {}: {nuevo}", t("Lista renombrada")));
                        }
                    }
                }
                _ => {
                    Self::editar_input(&mut input, k);
                    self.modal = Modal::RenombrarLista { original, input };
                }
            },
            Modal::Filtrar { mut input } => match k.code {
                KeyCode::Esc => {
                    self.filtro.clear();
                    self.sel_cancion.select(Some(0));
                }
                KeyCode::Enter => {
                    self.filtro = input.texto.trim().to_string();
                    self.sel_cancion.select(Some(0));
                }
                _ => {
                    Self::editar_input(&mut input, k);
                    self.filtro = input.texto.clone();
                    self.sel_cancion.select(Some(0));
                    self.modal = Modal::Filtrar { input };
                }
            },
            Modal::Importar { mut input } => match k.code {
                KeyCode::Esc => {}
                KeyCode::Enter => {
                    let fuente = input.texto.trim().to_string();
                    if !fuente.is_empty() {
                        self.iniciar_importacion(fuente);
                    }
                }
                _ => {
                    Self::editar_input(&mut input, k);
                    self.modal = Modal::Importar { input };
                }
            },
            Modal::Exportar {
                nombre,
                canciones,
                mut sel,
            } => {
                let n = FormatoExport::TODOS.len();
                let ejecutar = |app: &mut App, fmt: FormatoExport| {
                    match transferir::exportar_lista(&nombre, &canciones, &app.offline, fmt) {
                        Ok(msg) => app.avisar(msg),
                        Err(e) => app.avisar(format!("✗ {e}")),
                    }
                };
                match k.code {
                    KeyCode::Esc => {}
                    KeyCode::Down | KeyCode::Char('j') => {
                        sel = (sel + 1) % n;
                        self.modal = Modal::Exportar { nombre, canciones, sel };
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        sel = (sel + n - 1) % n;
                        self.modal = Modal::Exportar { nombre, canciones, sel };
                    }
                    KeyCode::Enter => ejecutar(self, FormatoExport::TODOS[sel]),
                    KeyCode::Char(c @ '1'..='5') => {
                        let idx = (c as usize) - ('1' as usize);
                        ejecutar(self, FormatoExport::TODOS[idx]);
                    }
                    _ => {
                        self.modal = Modal::Exportar { nombre, canciones, sel };
                    }
                }
            }
            Modal::Ninguno => {}
        }
    }

    fn editar_input(input: &mut InputTexto, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) {
            match k.code {
                KeyCode::Char('u') => input.limpiar(),
                KeyCode::Char('w') => input.borrar_palabra(),
                KeyCode::Char('a') => input.inicio(),
                KeyCode::Char('e') => input.fin(),
                _ => {}
            }
            return;
        }
        match k.code {
            KeyCode::Backspace => input.borrar_atras(),
            KeyCode::Delete => input.borrar_delante(),
            KeyCode::Left => input.izq(),
            KeyCode::Right => input.der(),
            KeyCode::Home => input.inicio(),
            KeyCode::End => input.fin(),
            KeyCode::Char(c) => input.insertar(c),
            _ => {}
        }
    }

    fn tecla_letras(&mut self, k: KeyCode) {
        match k {
            KeyCode::Esc => self.vista = VistaDerecha::Biblioteca,
            KeyCode::Char(' ') => self.mpv.alternar_pausa(),
            KeyCode::Down | KeyCode::Char('j') => self.letra_scroll = self.letra_scroll.saturating_add(1),
            KeyCode::Up | KeyCode::Char('k') => self.letra_scroll = self.letra_scroll.saturating_sub(1),
            KeyCode::Tab | KeyCode::Char('h') => {
                self.foco = Foco::Biblioteca;
                self.vista = VistaDerecha::Biblioteca;
            }
            _ => {}
        }
    }

    fn tecla_biblioteca(&mut self, k: KeyCode) {
        match k {
            KeyCode::Esc => {
                self.buscando = false;
                if !self.filtro.is_empty() {
                    self.filtro.clear();
                    self.sel_cancion.select(Some(0));
                }
            }
            KeyCode::Char(' ') => self.mpv.alternar_pausa(),
            KeyCode::Tab => {
                self.foco = if self.foco == Foco::Biblioteca {
                    Foco::Contenido
                } else {
                    Foco::Biblioteca
                };
            }
            KeyCode::Char('h') => self.foco = Foco::Biblioteca,
            KeyCode::Down | KeyCode::Char('j') => self.mover_biblioteca(1),
            KeyCode::Up | KeyCode::Char('k') => self.mover_biblioteca(-1),
            KeyCode::Char('F') => {
                self.modal = Modal::Filtrar {
                    input: InputTexto::nuevo(self.filtro.clone()),
                };
            }
            KeyCode::Char('a') => {
                self.modal = Modal::Buscar {
                    input: InputTexto::default(),
                    tab: TabBusqueda::Canciones,
                };
            }
            KeyCode::Char('n') => {
                self.modal = Modal::NuevaLista {
                    input: InputTexto::default(),
                };
            }
            KeyCode::Char('r') if self.foco == Foco::Biblioteca => {
                if let EntradaBiblioteca::Lista(i) = self.entrada_biblioteca() {
                    if let Some((nombre, _)) = self.listas.get(i) {
                        self.modal = Modal::RenombrarLista {
                            original: nombre.clone(),
                            input: InputTexto::nuevo(nombre.clone()),
                        };
                    }
                }
            }
            KeyCode::Char('D') if self.foco == Foco::Biblioteca => {
                if let EntradaBiblioteca::Lista(i) = self.entrada_biblioteca() {
                    if let Some((nombre, _)) = self.listas.get(i) {
                        self.modal = Modal::ConfirmarBorrar {
                            nombre: nombre.clone(),
                        };
                    }
                }
            }
            KeyCode::Char('s') => self.compartir(),
            KeyCode::Char('d') => self.iniciar_descarga(),
            KeyCode::Enter => {
                let (nombre, visibles) = self.canciones_visibles_biblioteca();
                let cs: Vec<Cancion> = visibles.into_iter().map(|(_, c)| c).collect();
                let desde = if self.foco == Foco::Contenido {
                    self.sel_cancion.selected().unwrap_or(0)
                } else {
                    0
                };
                self.iniciar_cola(nombre, cs, desde, None);
            }
            KeyCode::Char('e') | KeyCode::Char('E') if self.foco == Foco::Contenido => {
                let (_, visibles) = self.canciones_visibles_biblioteca();
                if let Some((_, c)) = self.sel_cancion.selected().and_then(|i| visibles.get(i)) {
                    self.encolar(c.clone(), k == KeyCode::Char('E'));
                }
            }
            KeyCode::Char('X') if self.entrada_biblioteca() == EntradaBiblioteca::Descargas => {
                let total = self.offline.values().filter(|p| p.is_file()).count();
                if total > 0 {
                    self.modal = Modal::ConfirmarBorrarTodasDescargas { total };
                } else {
                    self.avisar(t("La lista está vacía"));
                }
            }
            KeyCode::Char('x') if self.foco == Foco::Contenido => {
                let (_, visibles) = self.canciones_visibles_biblioteca();
                let Some(sel_i) = self.sel_cancion.selected() else {
                    return;
                };
                let Some((orig_i, c)) = visibles.get(sel_i).cloned() else {
                    return;
                };
                match self.entrada_biblioteca() {
                    EntradaBiblioteca::Favoritos => self.alternar_favorito(c),
                    EntradaBiblioteca::Descargas => {
                        self.modal = Modal::ConfirmarBorrarDescarga {
                            id: c.id,
                            titulo: c.titulo,
                        };
                    }
                    EntradaBiblioteca::Lista(li) => {
                        if let Some((n, mut cs)) = self.listas.get(li).cloned() {
                            if orig_i < cs.len() {
                                let q = cs.remove(orig_i);
                                self.guardar_lista(&n, &cs);
                                self.sel_cancion
                                    .select(Some(sel_i.min(cs.len().saturating_sub(1))));
                                self.avisar(format!("{}: {}", t("Quitada"), q.titulo));
                            }
                        }
                    }
                    _ => {}
                }
            }
            KeyCode::Char('J') | KeyCode::Char('K')
                if self.foco == Foco::Contenido && self.filtro.is_empty() =>
            {
                if let EntradaBiblioteca::Lista(li) = self.entrada_biblioteca() {
                    if let (Some((n, mut cs)), Some(i)) =
                        (self.listas.get(li).cloned(), self.sel_cancion.selected())
                    {
                        let nuevo = if k == KeyCode::Char('J') {
                            (i + 1).min(cs.len().saturating_sub(1))
                        } else {
                            i.saturating_sub(1)
                        };
                        if nuevo != i && i < cs.len() {
                            cs.swap(i, nuevo);
                            self.guardar_lista(&n, &cs);
                            self.sel_cancion.select(Some(nuevo));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn mover_biblioteca(&mut self, d: isize) {
        if self.foco == Foco::Biblioteca {
            let n = self.total_entradas_bib();
            if n > 0 {
                let i = self.sel_bib.selected().unwrap_or(0).min(n - 1) as isize;
                self.sel_bib
                    .select(Some((i + d).rem_euclid(n as isize) as usize));
                self.filtro.clear();
                self.sel_cancion.select(Some(0));
            }
        } else {
            let (_, cs) = self.canciones_visibles_biblioteca();
            let n = cs.len();
            if n > 0 {
                let i = self.sel_cancion.selected().unwrap_or(0).min(n - 1) as isize;
                self.sel_cancion
                    .select(Some((i + d).rem_euclid(n as isize) as usize));
            }
        }
    }

    fn tecla_cola(&mut self, k: KeyCode) {
        match k {
            KeyCode::Esc | KeyCode::Char('h') => {
                self.vista = VistaDerecha::Biblioteca;
                self.foco = Foco::Biblioteca;
            }
            KeyCode::Tab => {
                self.foco = if self.foco == Foco::Biblioteca {
                    Foco::Contenido
                } else {
                    Foco::Biblioteca
                };
                if self.foco == Foco::Biblioteca {
                    self.vista = VistaDerecha::Biblioteca;
                }
            }
            KeyCode::Char(' ') => self.mpv.alternar_pausa(),
            KeyCode::Down | KeyCode::Char('j') => {
                let n = self.cola.len();
                if n > 0 {
                    let i = self.sel_cola.selected().unwrap_or(0).min(n - 1);
                    self.sel_cola.select(Some((i + 1) % n));
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                let n = self.cola.len();
                if n > 0 {
                    let i = self.sel_cola.selected().unwrap_or(0).min(n - 1);
                    self.sel_cola.select(Some((i + n - 1) % n));
                }
            }
            KeyCode::Enter => {
                if let Some(i) = self.sel_cola.selected() {
                    if i < self.cola.len() {
                        self.pos = i;
                        self.reproducir_posicion_actual();
                    }
                }
            }
            KeyCode::Char('J') | KeyCode::Char('K') => {
                if let Some(i) = self.sel_cola.selected() {
                    let n = self.cola.len();
                    let nuevo = if k == KeyCode::Char('J') {
                        (i + 1).min(n.saturating_sub(1))
                    } else {
                        i.saturating_sub(1)
                    };
                    if nuevo != i && i < n {
                        self.cola.swap(i, nuevo);
                        if self.pos == i {
                            self.pos = nuevo;
                        } else if self.pos == nuevo {
                            self.pos = i;
                        }
                        self.sel_cola.select(Some(nuevo));
                    }
                }
            }
            KeyCode::Char('x') => {
                if let Some(i) = self.sel_cola.selected() {
                    if i < self.cola.len() {
                        let q = self.cola.remove(i);
                        if self.cola.is_empty() {
                            self.mpv.detener();
                            self.sonando = false;
                            self.pos = 0;
                        } else if i < self.pos {
                            self.pos -= 1;
                        } else if i == self.pos {
                            self.pos = self.pos.min(self.cola.len() - 1);
                            self.reproducir_posicion_actual();
                        }
                        self.sel_cola
                            .select(Some(i.min(self.cola.len().saturating_sub(1))));
                        self.avisar(format!("{}: {}", t("Quitada"), q.titulo));
                    }
                }
            }
            KeyCode::Char('X') => {
                self.cola.clear();
                self.orden_original.clear();
                self.pos = 0;
                self.mpv.detener();
                self.sonando = false;
                self.cargando = false;
                self.vista = VistaDerecha::Biblioteca;
            }
            KeyCode::Char('g') => {
                let base = if self.nombre_cola.is_empty() {
                    t("Radio").to_string()
                } else {
                    self.nombre_cola.replace('/', "-").trim_start_matches('.').to_string()
                };
                if self.listas.iter().any(|(n, _)| n.eq_ignore_ascii_case(&base)) {
                    self.avisar(t("Ya existe una lista con ese nombre"));
                } else {
                    let c = self.cola.clone();
                    self.guardar_lista(&base, &c);
                    self.avisar(format!("✓ {base}"));
                }
            }
            KeyCode::Char('s') => self.compartir(),
            KeyCode::Char('d') => self.iniciar_descarga(),
            _ => {}
        }
    }

    fn tecla_busqueda(&mut self, k: KeyCode) {
        let VistaDerecha::Busqueda {
            consulta,
            tab,
            items,
            mut marcas,
            mut sel,
        } = self.vista.clone()
        else {
            return;
        };

        let i = sel.selected().unwrap_or(0);
        match k {
            KeyCode::Esc => {
                self.vista = VistaDerecha::Biblioteca;
                return;
            }
            KeyCode::Char('1') => {
                self.lanzar_busqueda(consulta, TabBusqueda::Canciones);
                return;
            }
            KeyCode::Char('2') => {
                self.lanzar_busqueda(consulta, TabBusqueda::Albumes);
                return;
            }
            KeyCode::Char('3') => {
                self.lanzar_busqueda(consulta, TabBusqueda::Artistas);
                return;
            }
            KeyCode::Char('4') => {
                self.lanzar_busqueda(consulta, TabBusqueda::Playlists);
                return;
            }
            KeyCode::Char('5') => {
                self.lanzar_busqueda(consulta, TabBusqueda::Videos);
                return;
            }
            KeyCode::Tab => {
                self.lanzar_busqueda(consulta, tab.siguiente());
                return;
            }
            KeyCode::BackTab => {
                self.lanzar_busqueda(consulta, tab.anterior());
                return;
            }
            KeyCode::Down | KeyCode::Char('j') if !items.is_empty() => {
                sel.select(Some((i + 1) % items.len()));
            }
            KeyCode::Up | KeyCode::Char('k') if !items.is_empty() => {
                sel.select(Some((i + items.len() - 1) % items.len()));
            }
            KeyCode::Char(' ')
                if !items.is_empty()
                    && matches!(tab, TabBusqueda::Canciones | TabBusqueda::Videos) =>
            {
                if i < marcas.len() {
                    marcas[i] = !marcas[i];
                    sel.select(Some((i + 1) % items.len()));
                }
            }
            KeyCode::Char('e') | KeyCode::Char('E')
                if !items.is_empty()
                    && matches!(tab, TabBusqueda::Canciones | TabBusqueda::Videos) =>
            {
                if let Some(el) = items.get(i) {
                    self.encolar(
                        Cancion {
                            id: el.id.clone(),
                            titulo: el.titulo.clone(),
                        },
                        k == KeyCode::Char('E'),
                    );
                }
            }
            KeyCode::Enter if !items.is_empty() => {
                let el = items[i].clone();
                match tab {
                    TabBusqueda::Canciones | TabBusqueda::Videos => {
                        let c = Cancion {
                            id: el.id.clone(),
                            titulo: el.titulo,
                        };
                        let radio = if self.autoplay { Some(el.id) } else { None };
                        self.iniciar_cola(t("Radio").into(), vec![c], 0, radio);
                        return;
                    }
                    TabBusqueda::Albumes => {
                        self.abrir_album(el, false);
                        return;
                    }
                    TabBusqueda::Playlists => {
                        self.abrir_playlist_remota(el, false);
                        return;
                    }
                    TabBusqueda::Artistas => {
                        self.abrir_artista(el);
                        return;
                    }
                }
            }
            KeyCode::Char('a') if !items.is_empty() => match tab {
                TabBusqueda::Canciones | TabBusqueda::Videos => {
                    let Some((_, nombre, mut actual)) = self.lista_usuario_actual() else {
                        self.avisar(t("Primero crea una lista (esc y luego n)"));
                        self.vista = VistaDerecha::Busqueda {
                            consulta,
                            tab,
                            items,
                            marcas,
                            sel,
                        };
                        return;
                    };
                    let elegidas: Vec<Cancion> = {
                        let marcadas: Vec<Cancion> = items
                            .iter()
                            .zip(&marcas)
                            .filter(|(_, m)| **m)
                            .map(|(e, _)| Cancion {
                                id: e.id.clone(),
                                titulo: e.titulo.clone(),
                            })
                            .collect();
                        if marcadas.is_empty() {
                            vec![Cancion {
                                id: items[i].id.clone(),
                                titulo: items[i].titulo.clone(),
                            }]
                        } else {
                            marcadas
                        }
                    };
                    let mut agregadas = 0usize;
                    for c in elegidas {
                        if !actual.iter().any(|x| x.id == c.id) {
                            actual.push(c);
                            agregadas += 1;
                        }
                    }
                    self.guardar_lista(&nombre, &actual);
                    self.avisar(format!("{} {nombre}: +{agregadas}", t("✓ Añadidas a")));
                    for m in &mut marcas {
                        *m = false;
                    }
                }
                TabBusqueda::Albumes => {
                    self.abrir_album(items[i].clone(), true);
                    return;
                }
                TabBusqueda::Playlists => {
                    self.abrir_playlist_remota(items[i].clone(), true);
                    return;
                }
                TabBusqueda::Artistas => {}
            },
            _ => {}
        }

        self.vista = VistaDerecha::Busqueda {
            consulta,
            tab,
            items,
            marcas,
            sel,
        };
    }

    fn abrir_album(&mut self, album: Elemento, guardar_directo: bool) {
        self.seq_busqueda += 1;
        let seq = self.seq_busqueda;
        self.buscando = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let artista = album.detalle.split(" · ").next().unwrap_or("");
            let canciones = youtube::canciones_de_album(&album.id, artista);
            let titulo = if artista.is_empty() {
                album.titulo
            } else {
                format!("{} - {artista}", album.titulo)
            };
            let _ = tx.send(Msg::Coleccion {
                seq,
                titulo,
                canciones,
                guardar_directo,
            });
        });
    }

    fn abrir_playlist_remota(&mut self, pl: Elemento, guardar_directo: bool) {
        self.seq_busqueda += 1;
        let seq = self.seq_busqueda;
        self.buscando = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let canciones = youtube::canciones_de_playlist(&pl.id);
            let _ = tx.send(Msg::Coleccion {
                seq,
                titulo: pl.titulo,
                canciones,
                guardar_directo,
            });
        });
    }

    fn abrir_artista(&mut self, art: Elemento) {
        self.seq_busqueda += 1;
        let seq = self.seq_busqueda;
        self.buscando = true;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = youtube::detalle_artista(&art.id, &art.titulo, &art.detalle);
            let _ = tx.send(Msg::Artista { seq, res });
        });
    }

    fn tecla_artista(&mut self, k: KeyCode) {
        let VistaDerecha::Artista {
            detalle,
            mut en_albumes,
            mut sel_cancion,
            mut sel_album,
            previa,
        } = self.vista.clone()
        else {
            return;
        };

        match k {
            KeyCode::Esc => {
                self.vista = *previa;
                return;
            }
            KeyCode::Char(' ') => self.mpv.alternar_pausa(),
            KeyCode::Tab => {
                if !detalle.canciones.is_empty() && !detalle.albumes.is_empty() {
                    en_albumes = !en_albumes;
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if en_albumes {
                    let n = detalle.albumes.len();
                    if n > 0 {
                        let i = sel_album.selected().unwrap_or(0);
                        sel_album.select(Some((i + 1) % n));
                    }
                } else {
                    let n = detalle.canciones.len();
                    if n > 0 {
                        let i = sel_cancion.selected().unwrap_or(0);
                        sel_cancion.select(Some((i + 1) % n));
                    }
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if en_albumes {
                    let n = detalle.albumes.len();
                    if n > 0 {
                        let i = sel_album.selected().unwrap_or(0);
                        sel_album.select(Some((i + n - 1) % n));
                    }
                } else {
                    let n = detalle.canciones.len();
                    if n > 0 {
                        let i = sel_cancion.selected().unwrap_or(0);
                        sel_cancion.select(Some((i + n - 1) % n));
                    }
                }
            }
            KeyCode::Enter => {
                if en_albumes {
                    if let Some(alb) = sel_album.selected().and_then(|i| detalle.albumes.get(i)) {
                        self.vista = VistaDerecha::Artista {
                            detalle: detalle.clone(),
                            en_albumes,
                            sel_cancion,
                            sel_album,
                            previa,
                        };
                        self.abrir_album(alb.clone(), false);
                        return;
                    }
                } else if let Some(i) = sel_cancion.selected() {
                    self.iniciar_cola(detalle.nombre.clone(), detalle.canciones.clone(), i, None);
                }
            }
            KeyCode::Char('e') | KeyCode::Char('E') if !en_albumes => {
                if let Some(c) = sel_cancion.selected().and_then(|i| detalle.canciones.get(i)) {
                    self.encolar(c.clone(), k == KeyCode::Char('E'));
                }
            }
            KeyCode::Char('a') => {
                if en_albumes {
                    if let Some(alb) = sel_album.selected().and_then(|i| detalle.albumes.get(i)) {
                        self.abrir_album(alb.clone(), true);
                    }
                } else if let Some(c) = sel_cancion.selected().and_then(|i| detalle.canciones.get(i)) {
                    if let Some((_, nombre, mut actual)) = self.lista_usuario_actual() {
                        if !actual.iter().any(|x| x.id == c.id) {
                            actual.push(c.clone());
                            self.guardar_lista(&nombre, &actual);
                            self.avisar(format!("{} {nombre}: +1", t("✓ Añadidas a")));
                        }
                    } else {
                        self.avisar(t("Primero crea una lista (esc y luego n)"));
                    }
                }
            }
            _ => {}
        }

        self.vista = VistaDerecha::Artista {
            detalle,
            en_albumes,
            sel_cancion,
            sel_album,
            previa,
        };
    }

    fn tecla_coleccion(&mut self, k: KeyCode) {
        let VistaDerecha::Coleccion {
            titulo,
            canciones,
            mut sel,
            previa,
        } = self.vista.clone()
        else {
            return;
        };

        let i = sel.selected().unwrap_or(0);
        match k {
            KeyCode::Esc => {
                self.vista = *previa;
                return;
            }
            KeyCode::Char(' ') => self.mpv.alternar_pausa(),
            KeyCode::Down | KeyCode::Char('j') if !canciones.is_empty() => {
                sel.select(Some((i + 1) % canciones.len()));
            }
            KeyCode::Up | KeyCode::Char('k') if !canciones.is_empty() => {
                sel.select(Some((i + canciones.len() - 1) % canciones.len()));
            }
            KeyCode::Enter if !canciones.is_empty() => {
                self.iniciar_cola(titulo.clone(), canciones.clone(), i, None);
            }
            KeyCode::Char('e') | KeyCode::Char('E') if !canciones.is_empty() => {
                self.encolar(canciones[i].clone(), k == KeyCode::Char('E'));
            }
            KeyCode::Char('a') if !canciones.is_empty() => {
                let nombre = titulo.replace('/', "-").trim_start_matches('.').to_string();
                if self.listas.iter().any(|(n, _)| n.eq_ignore_ascii_case(&nombre)) {
                    self.avisar(t("Ya existe una lista con ese nombre"));
                } else {
                    self.guardar_lista(&nombre, &canciones);
                    self.avisar(format!("✓ {nombre} ({})", canciones.len()));
                }
            }
            KeyCode::Char('s') => self.compartir(),
            KeyCode::Char('d') => self.iniciar_descarga(),
            _ => {}
        }

        self.vista = VistaDerecha::Coleccion {
            titulo,
            canciones,
            sel,
            previa,
        };
    }

    // ───────────────────────── Ratón ─────────────────────────

    pub fn raton(&mut self, ev: MouseEvent) {
        if !matches!(self.modal, Modal::Ninguno) {
            if matches!(ev.kind, MouseEventKind::Down(MouseButton::Left)) {
                if matches!(self.modal, Modal::Ayuda { .. }) {
                    self.modal = Modal::Ninguno;
                }
            } else if let Modal::Ayuda { ref mut scroll } = self.modal {
                match ev.kind {
                    MouseEventKind::ScrollDown => *scroll = scroll.saturating_add(2),
                    MouseEventKind::ScrollUp => *scroll = scroll.saturating_sub(2),
                    _ => {}
                }
            }
            return;
        }

        let (x, y) = (ev.column, ev.row);
        let dentro = |r: Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;

        match ev.kind {
            MouseEventKind::ScrollDown => {
                if dentro(self.zonas.biblioteca) {
                    self.foco = Foco::Biblioteca;
                    self.mover_biblioteca(1);
                } else if dentro(self.zonas.contenido) {
                    self.foco = Foco::Contenido;
                    self.tecla(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
                }
            }
            MouseEventKind::ScrollUp => {
                if dentro(self.zonas.biblioteca) {
                    self.foco = Foco::Biblioteca;
                    self.mover_biblioteca(-1);
                } else if dentro(self.zonas.contenido) {
                    self.foco = Foco::Contenido;
                    self.tecla(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE));
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                let es_doble = self.ultimo_clic.is_some_and(|(t0, cx, cy)| {
                    t0.elapsed() < Duration::from_millis(450) && cx == x && cy == y
                });
                self.ultimo_clic = Some((Instant::now(), x, y));

                // Controles del reproductor
                if dentro(self.zonas.barra_progreso) && self.duracion > 0.0 && self.zonas.barra_progreso.width > 1 {
                    let rel = (x - self.zonas.barra_progreso.x) as f64
                        / (self.zonas.barra_progreso.width - 1) as f64;
                    self.mpv.buscar_abs(rel.clamp(0.0, 1.0) * self.duracion);
                    return;
                }
                if dentro(self.zonas.btn_prev) {
                    self.anterior_pista();
                    return;
                }
                if dentro(self.zonas.btn_play) {
                    self.mpv.alternar_pausa();
                    return;
                }
                if dentro(self.zonas.btn_next) {
                    self.siguiente_pista(true);
                    return;
                }
                if dentro(self.zonas.btn_shuffle) {
                    self.alternar_aleatorio();
                    return;
                }
                if dentro(self.zonas.btn_repeat) {
                    self.ciclar_repetir();
                    return;
                }
                if dentro(self.zonas.btn_auto) {
                    self.alternar_autoplay();
                    return;
                }
                if dentro(self.zonas.btn_fav) {
                    if let Some(c) = self.cancion_actual().cloned() {
                        self.alternar_favorito(c);
                    }
                    return;
                }
                if dentro(self.zonas.btn_letra) {
                    self.tecla(KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE));
                    return;
                }
                if dentro(self.zonas.btn_mute) {
                    self.mpv.alternar_silencio();
                    self.silencio = !self.silencio;
                    self.guardar_estado();
                    return;
                }
                if dentro(self.zonas.barra_vol) && self.zonas.barra_vol.width > 1 {
                    let rel = (x - self.zonas.barra_vol.x) as f64
                        / (self.zonas.barra_vol.width - 1) as f64;
                    let v = (rel.clamp(0.0, 1.0) * 100.0).round();
                    self.volumen = v;
                    self.mpv.poner_volumen(v);
                    self.guardar_estado();
                    return;
                }

                // Pestañas de búsqueda
                if let VistaDerecha::Busqueda { consulta, .. } = &self.vista {
                    let q = consulta.clone();
                    for (idx, r) in self.zonas.tabs.iter().enumerate() {
                        if r.width > 0 && dentro(*r) {
                            self.lanzar_busqueda(q, TabBusqueda::TODAS[idx]);
                            return;
                        }
                    }
                }

                // Clic en biblioteca
                if dentro(self.zonas.biblioteca) {
                    self.foco = Foco::Biblioteca;
                    self.vista = VistaDerecha::Biblioteca;
                    let fila = (y - self.zonas.biblioteca.y) as usize;
                    let offset = self.sel_bib.offset();
                    let idx = offset + fila;
                    // Hay un separador visual en índice 3 (entre Descargas y la primera playlist)
                    let real = if idx < 3 {
                        Some(idx)
                    } else if idx == 3 {
                        None
                    } else {
                        let r = idx - 1;
                        if r < self.total_entradas_bib() {
                            Some(r)
                        } else {
                            None
                        }
                    };
                    if let Some(r) = real {
                        self.sel_bib.select(Some(r));
                        self.filtro.clear();
                        self.sel_cancion.select(Some(0));
                        if es_doble {
                            let (nombre, cs) = self.nombre_y_canciones_actuales();
                            self.iniciar_cola(nombre, cs, 0, None);
                        }
                    }
                    return;
                }

                // Clic en lista del panel derecho
                if dentro(self.zonas.contenido) {
                    self.foco = Foco::Contenido;
                    let fila = (y - self.zonas.contenido.y) as usize;
                    match &mut self.vista {
                        VistaDerecha::Biblioteca => {
                            let idx = self.sel_cancion.offset() + fila;
                            let (nombre, visibles) = self.canciones_visibles_biblioteca();
                            if idx < visibles.len() {
                                self.sel_cancion.select(Some(idx));
                                if es_doble {
                                    let cs: Vec<Cancion> =
                                        visibles.into_iter().map(|(_, c)| c).collect();
                                    self.iniciar_cola(nombre, cs, idx, None);
                                }
                            }
                        }
                        VistaDerecha::Cola => {
                            let idx = self.sel_cola.offset() + fila;
                            if idx < self.cola.len() {
                                self.sel_cola.select(Some(idx));
                                if es_doble {
                                    self.pos = idx;
                                    self.reproducir_posicion_actual();
                                }
                            }
                        }
                        VistaDerecha::Busqueda { items, sel, .. } => {
                            let idx = sel.offset() + fila;
                            if idx < items.len() {
                                sel.select(Some(idx));
                                if es_doble {
                                    self.tecla(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                                }
                            }
                        }
                        VistaDerecha::Coleccion { canciones, sel, .. } => {
                            let idx = sel.offset() + fila;
                            if idx < canciones.len() {
                                sel.select(Some(idx));
                                if es_doble {
                                    self.tecla(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_texto_utf8() {
        let mut inp = InputTexto::nuevo("ñandú");
        assert_eq!(inp.cursor, 5);
        inp.izq();
        inp.izq();
        inp.insertar('á');
        assert_eq!(inp.texto, "ñanádú");
        inp.borrar_atras();
        assert_eq!(inp.texto, "ñandú");
        inp.inicio();
        inp.borrar_delante();
        assert_eq!(inp.texto, "andú");
    }
}
