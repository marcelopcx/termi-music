use crate::{
    app::{App, EntradaBiblioteca, Foco, InputTexto, Modal, SleepTimer, VistaDerecha},
    fuente,
    idiomas::t,
    tipos::{reloj, Caratula, Letra, ModoRepeticion, Paleta, PresetEq, TabBusqueda},
    transferir::FormatoExport,
};
use ratatui::{
    prelude::*,
    widgets::{Block, BorderType, Clear, List, ListItem, ListState, Padding, Paragraph},
};
use std::time::{Duration, Instant};

fn caja<'a>(titulo: &str, activa: bool, p: Paleta) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(if activa { p.acento } else { p.fondo_sel }))
        .title(Span::styled(
            format!(" {titulo} "),
            Style::new().fg(if activa { p.rosa } else { p.tenue }).bold(),
        ))
        .padding(Padding::horizontal(1))
}

fn lista_ui<'a>(items: Vec<ListItem<'a>>, p: Paleta) -> List<'a> {
    List::new(items)
        .highlight_symbol("▌ ")
        .highlight_style(Style::new().bg(p.fondo_sel).fg(p.texto_sel).bold())
}

/// Colorea "Título · Artista · Duración" usando la jerarquía tipográfica del tema.
fn spans_cancion(titulo: &str, suena: bool, p: Paleta) -> Vec<Span<'static>> {
    let partes: Vec<&str> = titulo.split(" · ").collect();
    let estilo_tit = if suena {
        Style::new().fg(p.cian).bold()
    } else {
        Style::new().fg(p.texto)
    };
    let mut out = vec![Span::styled(partes[0].to_string(), estilo_tit)];
    if partes.len() == 2 {
        out.push(Span::styled(" · ", Style::new().fg(p.tenue)));
        out.push(Span::styled(
            partes[1].to_string(),
            Style::new().fg(if suena { p.cian } else { p.texto_sec }),
        ));
    } else if partes.len() >= 3 {
        let medio = partes[1..partes.len() - 1].join(" · ");
        out.push(Span::styled(" · ", Style::new().fg(p.tenue)));
        out.push(Span::styled(
            medio,
            Style::new().fg(if suena { p.cian } else { p.texto_sec }),
        ));
        out.push(Span::styled(
            format!(" · {}", partes[partes.len() - 1]),
            Style::new().fg(p.tenue),
        ));
    }
    out
}

fn ondas(ancho: usize, tick: u64, viva: bool) -> String {
    const B: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    (0..ancho)
        .map(|i| {
            if !viva {
                return '▁';
            }
            let x = i as f64 * 0.55 + tick as f64 * 0.45;
            let v = (x.sin() + (x * 1.7 + tick as f64 * 0.2).sin() + 2.0) / 4.0;
            B[((v * 7.0) as usize).min(7)]
        })
        .collect()
}

/// Renderiza una carátula RGB usando bloques `▀` (2 píxeles verticales por celda).
fn dibujar_caratula(f: &mut Frame, car: &Caratula, area: Rect) {
    if area.width == 0 || area.height == 0 || car.ancho == 0 || car.alto == 0 {
        return;
    }
    let w = area.width as usize;
    let h_px = (area.height as usize) * 2;
    let mut lineas: Vec<Line> = Vec::with_capacity(area.height as usize);
    let pixel = |x: usize, y: usize| -> Color {
        let sx = (x * car.ancho / w.max(1)).min(car.ancho - 1);
        let sy = (y * car.alto / h_px.max(1)).min(car.alto - 1);
        let i = (sy * car.ancho + sx) * 3;
        Color::Rgb(car.rgb[i], car.rgb[i + 1], car.rgb[i + 2])
    };
    for fila in 0..area.height as usize {
        let mut spans = Vec::with_capacity(w);
        let y_top = fila * 2;
        let y_bot = y_top + 1;
        for x in 0..w {
            let fg = pixel(x, y_top);
            let bg = pixel(x, y_bot);
            spans.push(Span::styled("▀", Style::new().fg(fg).bg(bg)));
        }
        lineas.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(lineas), area);
}

pub fn dibujar(f: &mut Frame, app: &mut App) {
    let p = app.paleta();
    app.zonas = Default::default();

    let [cab, cuerpo, play, pie] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(8),
        Constraint::Length(6),
        Constraint::Length(1),
    ])
    .areas(f.area());

    dibujar_cabecera(f, app, cab, p);

    if matches!(app.vista, VistaDerecha::Letras) {
        dibujar_letra(f, app, cuerpo, p);
    } else {
        let ancho_izq = if cuerpo.width >= 100 { 26 } else { 30 };
        let [izq, der] = Layout::horizontal([
            Constraint::Percentage(ancho_izq),
            Constraint::Percentage(100 - ancho_izq),
        ])
        .areas(cuerpo);

        dibujar_biblioteca(f, app, izq, p);

        match app.vista.clone() {
            VistaDerecha::Biblioteca => dibujar_lista_biblioteca(f, app, der, p),
            VistaDerecha::Cola => dibujar_cola(f, app, der, p),
            VistaDerecha::Letras => {}
            VistaDerecha::Busqueda { .. } => dibujar_busqueda(f, app, der, p),
            VistaDerecha::Artista { .. } => dibujar_artista(f, app, der, p),
            VistaDerecha::Coleccion { .. } => dibujar_coleccion(f, app, der, p),
        }
    }

    dibujar_reproductor(f, app, play, p);
    dibujar_pie(f, app, pie, p);
    dibujar_modal(f, app, p);
}

fn dibujar_cabecera(f: &mut Frame, app: &App, area: Rect, p: Paleta) {
    let animada = app.sonando && !app.pausa && !app.cargando;
    let marca = " ♫ T E R M I - M U S I C  ";

    let mut badges: Vec<Span> = Vec::new();
    if app.eq != PresetEq::Plano {
        badges.push(Span::styled(
            format!(" EQ:{} ", t(app.eq.nombre())),
            Style::new().fg(p.texto_inv).bg(p.acento).bold(),
        ));
        badges.push(Span::raw(" "));
    }
    if app.normalizar {
        badges.push(Span::styled(" NORM ", Style::new().fg(p.cian)));
    }
    match app.sleep_timer {
        SleepTimer::Apagado => {}
        SleepTimer::AlAcabarPista => {
            badges.push(Span::styled(" ◔ 1♪ ", Style::new().fg(p.amarillo).bold()));
        }
        SleepTimer::Hasta(fin) => {
            let segs = fin.saturating_duration_since(Instant::now()).as_secs();
            badges.push(Span::styled(
                format!(" ◔ {}:{:02} ", segs / 60, segs % 60),
                Style::new().fg(p.amarillo).bold(),
            ));
        }
    }
    if app.sonando_local && app.sonando {
        badges.push(Span::styled(" ↓ LOCAL ", Style::new().fg(p.verde).bold()));
    }
    badges.push(Span::styled(" ? ", Style::new().fg(p.tenue)));

    let ancho_badges: usize = badges.iter().map(|s| s.width()).sum();
    let resto = (area.width as usize)
        .saturating_sub(Span::raw(marca).width() + ancho_badges + 2);

    let mut spans = vec![
        Span::styled(marca, Style::new().fg(p.rosa).bold()),
        Span::styled(ondas(resto, app.tick, animada), Style::new().fg(p.acento)),
        Span::raw(" "),
    ];
    spans.extend(badges);
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn dibujar_biblioteca(f: &mut Frame, app: &mut App, area: Rect, p: Paleta) {
    let n_offline = app.offline.values().filter(|p| p.is_file()).count();
    let mut items: Vec<ListItem> = vec![
        ListItem::new(Line::from(vec![
            "♥ ".fg(p.rojo),
            format!("{} ", t("Favoritos")).fg(p.texto),
            format!("{}", app.favoritos.len()).fg(p.tenue),
        ])),
        ListItem::new(Line::from(vec![
            "◷ ".fg(p.cian),
            format!("{} ", t("Recientes")).fg(p.texto),
            format!("{}", app.historial.len()).fg(p.tenue),
        ])),
        ListItem::new(Line::from(vec![
            "↓ ".fg(p.verde),
            format!("{} ", t("Descargas")).fg(p.texto),
            format!("{n_offline}").fg(p.tenue),
        ])),
        ListItem::new(Line::from("──────────────".fg(p.fondo_sel))),
    ];
    for (n, c) in &app.listas {
        items.push(ListItem::new(Line::from(vec![
            "♫ ".fg(p.acento),
            format!("{n} ").fg(p.texto),
            format!("{}", c.len()).fg(p.tenue),
        ])));
    }

    let activa = app.foco == Foco::Biblioteca && matches!(app.vista, VistaDerecha::Biblioteca);
    let b = caja(t("Biblioteca"), activa, p);
    let inner = b.inner(area);
    app.zonas.biblioteca = inner;

    let mut vis_state = ListState::default();
    *vis_state.offset_mut() = app.sel_bib.offset();
    if let Some(s) = app.sel_bib.selected() {
        vis_state.select(Some(if s >= 3 { s + 1 } else { s }));
    }
    f.render_stateful_widget(lista_ui(items, p).block(b), area, &mut vis_state);
    *app.sel_bib.offset_mut() = vis_state.offset();
}

fn dibujar_lista_biblioteca(f: &mut Frame, app: &mut App, area: Rect, p: Paleta) {
    let actual_id = if app.sonando {
        app.cancion_actual().map(|c| c.id.clone())
    } else {
        None
    };
    let (nombre, visibles) = app.canciones_visibles_biblioteca();
    let titulo = if app.filtro.is_empty() {
        format!("{nombre} ({})", visibles.len())
    } else {
        format!("{nombre} · ⌕ «{}» ({})", app.filtro, visibles.len())
    };
    let b = caja(&titulo, app.foco == Foco::Contenido, p);
    let inner = b.inner(area);
    app.zonas.contenido = inner;

    if visibles.is_empty() {
        f.render_widget(b, area);
        if app.filtro.is_empty() && matches!(app.entrada_biblioteca(), EntradaBiblioteca::Lista(_) | EntradaBiblioteca::Favoritos) {
            dibujar_bienvenida(f, inner, p);
        } else {
            f.render_widget(
                Paragraph::new(format!("\n  {}", t("Sin resultados"))).fg(p.tenue),
                inner,
            );
        }
        return;
    }

    let items: Vec<ListItem> = visibles
        .iter()
        .enumerate()
        .map(|(i, (_, c))| {
            let suena = actual_id.as_deref() == Some(c.id.as_str());
            let fav = app.es_favorita(&c.id);
            let off = app.es_offline(&c.id);
            let num = if suena {
                format!("{} ", ondas(2, app.tick, !app.pausa && !app.cargando)).fg(p.cian)
            } else {
                format!("{:>2} ", i + 1).fg(p.tenue)
            };
            let corazon = if fav { "♥ ".fg(p.rojo) } else { "  ".into() };
            let local = if off { "↓ ".fg(p.verde) } else { "".into() };
            let mut spans = vec![num, corazon, local];
            spans.extend(spans_cancion(&c.titulo, suena, p));
            ListItem::new(Line::from(spans))
        })
        .collect();
    f.render_stateful_widget(lista_ui(items, p).block(b), area, &mut app.sel_cancion);
}

fn dibujar_cola(f: &mut Frame, app: &mut App, area: Rect, p: Paleta) {
    let titulo = format!(
        "{}  ·  {}/{}",
        if app.nombre_cola.is_empty() {
            t("Sonando")
        } else {
            &app.nombre_cola
        },
        (app.pos + 1).min(app.cola.len()),
        app.cola.len()
    );
    let b = caja(&titulo, true, p);
    let dentro = b.inner(area);
    f.render_widget(b, area);
    let [lista, ayuda] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(dentro);
    app.zonas.contenido = lista;

    let filas: Vec<ListItem> = app
        .cola
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let fav = if app.es_favorita(&c.id) { "♥ ".fg(p.rojo) } else { "  ".into() };
            let off = if app.es_offline(&c.id) { "↓ ".fg(p.verde) } else { "".into() };
            if i == app.pos && app.sonando {
                let barras = ondas(2, app.tick, !app.pausa && !app.cargando);
                let mut spans = vec![format!("{barras} ").fg(p.cian), fav, off];
                spans.extend(spans_cancion(&c.titulo, true, p));
                ListItem::new(Line::from(spans))
            } else {
                let mut spans = vec![format!("{:>2} ", i + 1).fg(p.tenue), fav, off];
                spans.extend(spans_cancion(&c.titulo, false, p));
                ListItem::new(Line::from(spans))
            }
        })
        .collect();
    f.render_stateful_widget(lista_ui(filas, p), lista, &mut app.sel_cola);
    f.render_widget(
        Paragraph::new(t("⏎ saltar · J/K mover · x quitar · X limpiar · g guardar · v cerrar")).fg(p.tenue),
        ayuda,
    );
}

fn dibujar_busqueda(f: &mut Frame, app: &mut App, area: Rect, p: Paleta) {
    let destino = app
        .lista_usuario_actual()
        .map(|(_, n, _)| n)
        .unwrap_or_default();
    let actual_id = if app.sonando {
        app.cancion_actual().map(|c| c.id.clone())
    } else {
        None
    };

    let VistaDerecha::Busqueda {
        consulta,
        tab,
        items,
        marcas,
        sel,
    } = &mut app.vista
    else {
        return;
    };

    let b = caja(&format!("⌕ {consulta}"), true, p);
    let dentro = b.inner(area);
    f.render_widget(b, area);

    let [barra_tabs, lista_area, pie_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(dentro);
    app.zonas.contenido = lista_area;

    // Pestañas clicables
    let mut tab_spans: Vec<Span> = Vec::new();
    let mut cursor_x = barra_tabs.x;
    for (idx, tb) in TabBusqueda::TODAS.iter().enumerate() {
        let etiqueta = format!(" [{}] {} ", idx + 1, t(tb.etiqueta()));
        let w = Span::raw(etiqueta.as_str()).width() as u16;
        app.zonas.tabs[idx] = Rect::new(cursor_x, barra_tabs.y, w, 1);
        cursor_x = cursor_x.saturating_add(w + 1);
        let estilo = if *tb == *tab {
            Style::new().fg(p.texto_inv).bg(p.acento).bold()
        } else {
            Style::new().fg(p.tenue)
        };
        tab_spans.push(Span::styled(etiqueta, estilo));
        tab_spans.push(Span::raw(" "));
    }
    f.render_widget(Paragraph::new(Line::from(tab_spans)), barra_tabs);

    if items.is_empty() {
        f.render_widget(
            Paragraph::new(format!("\n  {}", t("Sin resultados"))).fg(p.tenue),
            lista_area,
        );
    } else {
        let filas: Vec<ListItem> = items
            .iter()
            .enumerate()
            .map(|(idx, el)| {
                let suena = actual_id.as_deref() == Some(el.id.as_str());
                match tab {
                    TabBusqueda::Canciones | TabBusqueda::Videos => {
                        let marcada = marcas.get(idx).copied().unwrap_or(false);
                        let marca = if marcada { "● ".fg(p.cian) } else { "○ ".fg(p.tenue) };
                        let fav = if app.fav_ids.contains(&el.id) {
                            "♥ ".fg(p.rojo)
                        } else {
                            "".into()
                        };
                        let mut spans = vec![marca, fav];
                        spans.extend(spans_cancion(&el.titulo, suena, p));
                        ListItem::new(Line::from(spans))
                    }
                    TabBusqueda::Albumes => ListItem::new(Line::from(vec![
                        "◉ ".fg(p.cian),
                        el.titulo.clone().fg(p.texto).bold(),
                        format!("  {}", el.detalle).fg(p.texto_sec),
                    ])),
                    TabBusqueda::Artistas => ListItem::new(Line::from(vec![
                        "★ ".fg(p.amarillo),
                        el.titulo.clone().fg(p.texto).bold(),
                        format!("  {}", el.detalle).fg(p.texto_sec),
                    ])),
                    TabBusqueda::Playlists => ListItem::new(Line::from(vec![
                        "▤ ".fg(p.acento),
                        el.titulo.clone().fg(p.texto).bold(),
                        format!("  {}", el.detalle).fg(p.texto_sec),
                    ])),
                }
            })
            .collect();
        f.render_stateful_widget(lista_ui(filas, p), lista_area, sel);
    }

    let ayuda = match tab {
        TabBusqueda::Canciones | TabBusqueda::Videos => t("⏎ tocar · e/E encolar · ␣ marcar · a añadir a «{destino}» · f ♥ · y radio · Tab pestaña").replace("{destino}", &destino.to_string()),
        TabBusqueda::Albumes | TabBusqueda::Playlists => {
            t("⏎ abrir pistas · a guardar como lista · Tab cambiar pestaña · esc volver").into()
        }
        TabBusqueda::Artistas => t("⏎ ver artista · Tab cambiar pestaña · esc volver").into(),
    };
    f.render_widget(Paragraph::new(ayuda).fg(p.tenue), pie_area);
}

fn dibujar_artista(f: &mut Frame, app: &mut App, area: Rect, p: Paleta) {
    let actual_id = if app.sonando {
        app.cancion_actual().map(|c| c.id.clone())
    } else {
        None
    };
    let VistaDerecha::Artista {
        detalle,
        en_albumes,
        sel_cancion,
        sel_album,
        ..
    } = &mut app.vista
    else {
        return;
    };

    let titulo = if detalle.info.is_empty() {
        format!("★ {}", detalle.nombre)
    } else {
        format!("★ {} · {}", detalle.nombre, detalle.info)
    };
    let b = caja(&titulo, true, p);
    let dentro = b.inner(area);
    f.render_widget(b, area);

    let [top_area, alb_area, pie] = Layout::vertical([
        Constraint::Percentage(52),
        Constraint::Min(4),
        Constraint::Length(1),
    ])
    .areas(dentro);

    // Top canciones
    let bc = caja(t("Canciones"), !*en_albumes, p);
    let filas_c: Vec<ListItem> = detalle
        .canciones
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let suena = actual_id.as_deref() == Some(c.id.as_str());
            let fav = if app.fav_ids.contains(&c.id) { "♥ ".fg(p.rojo) } else { "  ".into() };
            let mut spans = vec![format!("{:>2} ", i + 1).fg(p.tenue), fav];
            spans.extend(spans_cancion(&c.titulo, suena, p));
            ListItem::new(Line::from(spans))
        })
        .collect();
    f.render_stateful_widget(lista_ui(filas_c, p).block(bc), top_area, sel_cancion);

    // Álbumes
    let ba = caja(t("Álbumes"), *en_albumes, p);
    let filas_a: Vec<ListItem> = detalle
        .albumes
        .iter()
        .map(|a| {
            ListItem::new(Line::from(vec![
                "◉ ".fg(p.cian),
                a.titulo.clone().fg(p.texto).bold(),
                format!("  {}", a.detalle).fg(p.texto_sec),
            ]))
        })
        .collect();
    f.render_stateful_widget(lista_ui(filas_a, p).block(ba), alb_area, sel_album);

    f.render_widget(
        Paragraph::new(t("Tab canciones/álbumes · ⏎ abrir/tocar · e/E encolar · a guardar · esc volver"))
            .fg(p.tenue),
        pie,
    );
}

fn dibujar_coleccion(f: &mut Frame, app: &mut App, area: Rect, p: Paleta) {
    let actual_id = if app.sonando {
        app.cancion_actual().map(|c| c.id.clone())
    } else {
        None
    };
    let VistaDerecha::Coleccion {
        titulo,
        canciones,
        sel,
        ..
    } = &mut app.vista
    else {
        return;
    };

    let b = caja(&format!("◉ {titulo} ({})", canciones.len()), true, p);
    let dentro = b.inner(area);
    f.render_widget(b, area);
    let [lista, pie] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(dentro);
    app.zonas.contenido = lista;

    let filas: Vec<ListItem> = canciones
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let suena = actual_id.as_deref() == Some(c.id.as_str());
            let fav = if app.fav_ids.contains(&c.id) { "♥ ".fg(p.rojo) } else { "  ".into() };
            let mut spans = vec![format!("{:>2} ", i + 1).fg(p.tenue), fav];
            spans.extend(spans_cancion(&c.titulo, suena, p));
            ListItem::new(Line::from(spans))
        })
        .collect();
    f.render_stateful_widget(lista_ui(filas, p), lista, sel);
    f.render_widget(
        Paragraph::new(t("⏎ tocar desde aquí · e/E encolar · a guardar lista · d descargar · esc volver"))
            .fg(p.tenue),
        pie,
    );
}

fn dibujar_reproductor(f: &mut Frame, app: &mut App, area: Rect, p: Paleta) {
    let b = caja(t("Sonando"), app.sonando, p);
    let dentro = b.inner(area);
    f.render_widget(b, area);

    // Carátula compacta a la izquierda si cabe y está activada
    let area_info = if app.ver_caratula && app.caratula.is_some() && dentro.width >= 50 && dentro.height >= 3 {
        let w_car = (dentro.height * 2).min(10);
        let [c_area, _, rest] = Layout::horizontal([
            Constraint::Length(w_car),
            Constraint::Length(1),
            Constraint::Min(20),
        ])
        .areas(dentro);
        if let Some(ref car) = app.caratula {
            dibujar_caratula(f, car, c_area);
        }
        rest
    } else {
        dentro
    };

    let [fila_tit, fila_bar, fila_ctrl, fila_extra] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(area_info);

    // 1) Título + badges
    let actual = app.cancion_actual();
    let titulo = if let Some(c) = actual {
        c.titulo.clone()
    } else if app.sonando && !app.titulo_mpv.is_empty() && !app.titulo_mpv.starts_with("watch?") {
        app.titulo_mpv.clone()
    } else {
        t("Nada sonando · elige una canción y pulsa enter").into()
    };
    let fav_activo = actual.is_some_and(|c| app.es_favorita(&c.id));
    let mut tit_spans = if app.sonando || actual.is_some() {
        let partes: Vec<&str> = titulo.split(" · ").collect();
        let mut s = vec![Span::styled(
            partes[0].to_string(),
            Style::new().fg(p.texto_brillante).bold(),
        )];
        if partes.len() >= 2 {
            s.push(Span::styled(" · ", Style::new().fg(p.tenue)));
            s.push(Span::styled(
                partes[1].to_string(),
                Style::new().fg(p.texto_sec),
            ));
        }
        s
    } else {
        vec![Span::styled(titulo, Style::new().fg(p.tenue))]
    };
    if fav_activo {
        tit_spans.push(Span::styled("  ♥", Style::new().fg(p.rojo).bold()));
    }
    if app.sonando && app.sonando_local {
        tit_spans.push(Span::styled("  ↓", Style::new().fg(p.verde)));
    }
    f.render_widget(Paragraph::new(Line::from(tit_spans)), fila_tit);

    // 2) Barra de progreso (clicable)
    if app.cargando {
        const GIRO: [&str; 8] = ["⣾", "⣽", "⣻", "⢿", "⡿", "⣟", "⣯", "⣷"];
        let l = Line::from(vec![
            GIRO[app.tick as usize % 8].fg(p.acento),
            format!("  {}", t("Cargando canción…")).fg(p.cian),
        ]);
        f.render_widget(Paragraph::new(l), fila_bar);
    } else {
        let t_izq = format!("{:>5} ", reloj(app.tiempo));
        let t_der = format!(" {}", reloj(app.duracion));
        let ancho_bar = (fila_bar.width as usize)
            .saturating_sub(t_izq.len() + t_der.len() + 1)
            .max(4);
        let prop = if app.duracion > 0.0 {
            (app.tiempo / app.duracion).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lleno = (prop * ancho_bar as f64) as usize;
        let x_bar = fila_bar.x + t_izq.len() as u16;
        app.zonas.barra_progreso = Rect::new(x_bar, fila_bar.y, (ancho_bar + 1) as u16, 1);
        let l = Line::from(vec![
            t_izq.fg(p.tenue),
            "━".repeat(lleno).fg(p.acento),
            "●".fg(p.rosa),
            "─".repeat(ancho_bar.saturating_sub(lleno)).fg(p.fondo_sel),
            t_der.fg(p.tenue),
        ]);
        f.render_widget(Paragraph::new(l), fila_bar);
    }

    // 3) Botones clicables + volumen
    let y = fila_ctrl.y;
    let mut x = fila_ctrl.x;
    let mut spans: Vec<Span> = Vec::new();
    let agregar_btn = |x: &mut u16, spans: &mut Vec<Span>, txt: &str, estilo: Style, slot: &mut Rect| {
        let w = Span::raw(txt).width() as u16;
        *slot = Rect::new(*x, y, w, 1);
        *x = x.saturating_add(w);
        spans.push(Span::styled(txt.to_string(), estilo));
    };

    agregar_btn(&mut x, &mut spans, " ◂◂ ", Style::new().fg(p.texto), &mut app.zonas.btn_prev);
    let play_txt = if app.pausa {
        " ▶ "
    } else if app.sonando {
        " ❚❚ "
    } else {
        " ▶ "
    };
    agregar_btn(
        &mut x,
        &mut spans,
        play_txt,
        Style::new().fg(if app.pausa { p.rosa } else { p.cian }).bold(),
        &mut app.zonas.btn_play,
    );
    agregar_btn(&mut x, &mut spans, " ▸▸ ", Style::new().fg(p.texto), &mut app.zonas.btn_next);
    spans.push(Span::raw("  "));
    x += 2;

    agregar_btn(
        &mut x,
        &mut spans,
        " ⇄ ",
        Style::new().fg(if app.aleatorio { p.cian } else { p.tenue }),
        &mut app.zonas.btn_shuffle,
    );
    let rep_txt = match app.repetir {
        ModoRepeticion::No => " ↻ ",
        ModoRepeticion::Cola => " ↻∞",
        ModoRepeticion::Una => " ↻1",
    };
    agregar_btn(
        &mut x,
        &mut spans,
        rep_txt,
        Style::new().fg(if app.repetir != ModoRepeticion::No {
            p.cian
        } else {
            p.tenue
        }),
        &mut app.zonas.btn_repeat,
    );
    agregar_btn(
        &mut x,
        &mut spans,
        " ∞ ",
        Style::new().fg(if app.autoplay { p.acento } else { p.tenue }),
        &mut app.zonas.btn_auto,
    );
    agregar_btn(
        &mut x,
        &mut spans,
        if fav_activo { " ♥ " } else { " ♡ " },
        Style::new().fg(if fav_activo { p.rojo } else { p.tenue }),
        &mut app.zonas.btn_fav,
    );
    agregar_btn(
        &mut x,
        &mut spans,
        " ≣ ",
        Style::new().fg(if matches!(app.vista, VistaDerecha::Letras) {
            p.rosa
        } else {
            p.tenue
        }),
        &mut app.zonas.btn_letra,
    );
    spans.push(Span::raw("  "));
    x += 2;

    let vol_ico = if app.silencio || app.volumen <= 0.0 {
        "✕ "
    } else {
        "◢ "
    };
    agregar_btn(
        &mut x,
        &mut spans,
        vol_ico,
        Style::new().fg(if app.silencio { p.rojo } else { p.tenue }),
        &mut app.zonas.btn_mute,
    );
    let vol_n = (app.volumen / 10.0).round().clamp(0.0, 10.0) as usize;
    let vol_bar = format!(
        "{}{}",
        "▮".repeat(vol_n),
        "▯".repeat(10usize.saturating_sub(vol_n))
    );
    app.zonas.barra_vol = Rect::new(x, y, 10, 1);
    spans.push(Span::styled(
        vol_bar,
        Style::new().fg(if app.silencio { p.fondo_sel } else { p.acento }),
    ));
    spans.push(Span::styled(
        format!(" {:>3}%", app.volumen.round() as u64),
        Style::new().fg(p.tenue),
    ));
    f.render_widget(Paragraph::new(Line::from(spans)), fila_ctrl);

    // 4) Progreso de descarga o importación en curso (si aplica)
    if fila_extra.height > 0 {
        if let Some(ref imp) = app.importacion {
            let txt = if imp.total > 0 {
                format!("↑ {} ({}/{}) · {}", imp.nombre, imp.actual, imp.total, imp.cancion)
            } else {
                format!("↑ {} · {}", imp.nombre, imp.cancion)
            };
            f.render_widget(Paragraph::new(txt).fg(p.cian), fila_extra);
        } else if let Some(ref d) = app.descarga {
            let txt = format!(
                "↓ {} ({}/{}) · {}",
                d.nombre, d.actual, d.total, d.cancion
            );
            f.render_widget(Paragraph::new(txt).fg(p.verde), fila_extra);
        }
    }
}

fn dibujar_pie(f: &mut Frame, app: &App, area: Rect, p: Paleta) {
    let linea = if app.buscando {
        Line::from(format!(" ⌕ {}", t("Buscando…  (esc cancela)")).fg(p.cian))
    } else if !app.aviso.0.is_empty() && app.aviso.1.elapsed() < Duration::from_secs(5) {
        Line::from(format!(" {}", app.aviso.0).fg(p.cian))
    } else {
        let ayuda: &[(&str, &str)] = &[
            ("⏎", t("tocar")),
            ("/", t("buscar")),
            ("n", t("nueva")),
            ("v", t("cola")),
            ("l", t("letra")),
            ("f", "♥"),
            ("S", "⇄"),
            ("R", "↻"),
            ("=", "EQ"),
            ("t", "◔"),
            ("T", "◐"),
            ("?", t("ayuda")),
            ("q", t("salir")),
        ];
        Line::from(
            ayuda
                .iter()
                .flat_map(|(k, d)| [format!(" {k}").fg(p.acento).bold(), format!(" {d} ").fg(p.tenue)])
                .collect::<Vec<_>>(),
        )
    };
    f.render_widget(Paragraph::new(linea), area);
}

// ───────────────────────── Karaoke y Letras ─────────────────────────

fn rgb_componentes(c: Color) -> (u8, u8, u8) {
    match c {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (200, 200, 200),
    }
}

/// Interpolación RGB suave entre dos colores de la paleta del tema.
fn mezclar_color(a: Color, b: Color, t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    let (ar, ag, ab) = rgb_componentes(a);
    let (br, bg, bb) = rgb_componentes(b);
    let lerp = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round().clamp(0.0, 255.0) as u8;
    Color::Rgb(lerp(ar, br), lerp(ag, bg), lerp(ab, bb))
}

fn ease_out_cubic(t: f64) -> f64 {
    let x = 1.0 - t.clamp(0.0, 1.0);
    1.0 - x * x * x
}

/// Color suave de un punto del verso según su distancia al frente de canto.
/// Todo el texto permanece siempre nítido y legible.
fn color_barrido(pos: f64, frente: f64, ancho_brillo: f64, p: Paleta) -> Color {
    let dist = frente - pos;
    let pendiente = mezclar_color(p.tenue, p.texto_sec, 0.72);
    if dist >= ancho_brillo {
        p.texto_brillante
    } else if dist >= 0.0 {
        let u = dist / ancho_brillo;
        if u < 0.45 {
            mezclar_color(p.acento, p.rosa, u / 0.45)
        } else {
            mezclar_color(p.rosa, p.texto_brillante, (u - 0.45) / 0.55)
        }
    } else if dist > -ancho_brillo * 0.45 {
        let u = 1.0 + dist / (ancho_brillo * 0.45);
        mezclar_color(pendiente, p.acento, u)
    } else {
        pendiente
    }
}

/// Pinta 3 puntos grandes (3 filas de alto, igual que la tipografía principal)
/// pulsando suavemente en onda para intros, pausas instrumentales o espera.
fn pintar_orbes_grandes(
    filas: &mut [Line<'static>],
    foco_y: isize,
    t_real: f64,
    extra: Option<String>,
    p: Paleta,
) -> (isize, isize) {
    const FORMAS: [&str; 3] = [" ▄▄ ", "████", " ▀▀ "];
    let y_top = (foco_y - 1).max(1);
    let colores: [Color; 3] = std::array::from_fn(|k| {
        let fase = (t_real * 2.6 - k as f64 * 0.85).sin() * 0.5 + 0.5;
        if fase > 0.7 {
            mezclar_color(p.rosa, p.texto_brillante, (fase - 0.7) / 0.3)
        } else if fase > 0.35 {
            mezclar_color(p.acento, p.rosa, (fase - 0.35) / 0.35)
        } else {
            mezclar_color(p.fondo_sel, p.acento, fase / 0.35)
        }
    });

    for (r, forma) in FORMAS.iter().enumerate() {
        let mut spans = Vec::with_capacity(5);
        for (k, &col) in colores.iter().enumerate() {
            spans.push(Span::styled(*forma, Style::new().fg(col)));
            if k < 2 {
                spans.push(Span::raw("    "));
            }
        }
        if let Some(slot) = usize::try_from(y_top + r as isize)
            .ok()
            .and_then(|y| filas.get_mut(y))
        {
            *slot = Line::from(spans);
        }
    }

    let mut y_abajo = y_top + 4;
    if let Some(s) = extra {
        if let Some(slot) = usize::try_from(y_top + 4).ok().and_then(|y| filas.get_mut(y)) {
            *slot = Line::from(Span::styled(s, Style::new().fg(p.tenue)));
        }
        y_abajo = y_top + 6;
    }
    (y_top - 2, y_abajo)
}

fn partir(texto: &str, ancho: usize) -> Vec<String> {
    let ancho = ancho.max(1);
    let mut filas: Vec<String> = vec![String::new()];
    for palabra in texto.split_whitespace() {
        let ultima = filas.last_mut().unwrap();
        if !ultima.is_empty() && ultima.chars().count() + 1 + palabra.chars().count() > ancho {
            filas.push(String::new());
        }
        let ultima = filas.last_mut().unwrap();
        if !ultima.is_empty() {
            ultima.push(' ');
        }
        ultima.push_str(palabra);
        while filas.last().unwrap().chars().count() > ancho {
            let resto: String = filas.last().unwrap().chars().skip(ancho).collect();
            let u = filas.last_mut().unwrap();
            *u = u.chars().take(ancho).collect();
            filas.push(resto);
        }
    }
    filas
}

/// Pinta el verso activo en tipografía proporcional (`Escala::Grande` y, si la ventana
/// es más reducida o el verso es muy largo, baja suavemente a `Escala::Mediana`),
/// manteniendo siempre el barrido de luz continuo en cualquier alfabeto.
/// Devuelve `(y_inicio_anteriores, y_inicio_siguientes, escala_usada)`.
fn pintar_verso_grande(
    filas: &mut [Line<'static>],
    foco_y: isize,
    verso: &str,
    ancho_max: usize,
    prog: f64,
    p: Paleta,
) -> (isize, isize, Option<fuente::Escala>) {
    let alto_total = filas.len();
    let mut poner = |y: isize, linea: Line<'static>| {
        if let Some(slot) = usize::try_from(y).ok().and_then(|y| filas.get_mut(y)) {
            *slot = linea;
        }
    };

    if ancho_max >= 18 && alto_total >= 6 && fuente::soportado(verso) {
        // Intentar primero Grande; si la ventana es estrecha/baja o requiere demasiados renglones,
        // escalar suavemente a Mediana para conservar proporción sin desplomarse a 1 línea.
        let escalas = if ancho_max < 46 || alto_total < 12 {
            &[fuente::Escala::Mediana][..]
        } else {
            &[fuente::Escala::Grande, fuente::Escala::Mediana][..]
        };

        for &escala in escalas {
            let filas_r = fuente::filas_por_renglon(verso, escala);
            let paso_r = filas_r + 1;
            let espacio_disp = alto_total.saturating_sub(2);
            let max_renglones = (espacio_disp / paso_r).clamp(1, 4);
            let renglones = fuente::partir_en_escala(verso, escala, ancho_max);
            let alto_bloque_u = renglones.len() * paso_r - 1;
            let cabe_ancho = renglones
                .iter()
                .all(|r| fuente::ancho_en_escala(r, escala) <= ancho_max);

            // En Grande preferimos <= 2 renglones (o <= 3 si hay bastante altura) antes de pasar a Mediana
            let limite_reng = if escala == fuente::Escala::Grande {
                if alto_total >= 24 {
                    max_renglones.min(3)
                } else {
                    max_renglones.min(2)
                }
            } else {
                max_renglones
            };

            if renglones.len() <= limite_reng && alto_bloque_u <= espacio_disp && cabe_ancho {
                let bloques: Vec<Vec<Vec<char>>> = renglones
                    .iter()
                    .map(|r| fuente::render_filas(r, escala))
                    .collect();
                let total_cols: usize = bloques
                    .iter()
                    .map(|b| b.first().map_or(0, |r| r.len()))
                    .sum();
                let frente = prog.clamp(0.0, 1.0) * total_cols as f64;
                let alto_bloque = alto_bloque_u as isize;
                let y_top = (foco_y - alto_bloque / 2)
                    .clamp(1, (alto_total as isize - alto_bloque - 1).max(1));
                let mut offset_col = 0usize;
                let brillo = if escala == fuente::Escala::Grande { 7.0 } else { 5.0 };

                for (bi, bloque) in bloques.iter().enumerate() {
                    let cols = bloque.first().map_or(0, |r| r.len());
                    let y_base = y_top + (bi * paso_r) as isize;
                    for (r, fila_chars) in bloque.iter().enumerate() {
                        let mut spans = Vec::with_capacity(cols);
                        for (c, &ch) in fila_chars.iter().enumerate() {
                            if ch == ' ' {
                                spans.push(Span::raw(" "));
                            } else {
                                let col =
                                    color_barrido((offset_col + c) as f64, frente, brillo, p);
                                spans.push(Span::styled(ch.to_string(), Style::new().fg(col)));
                            }
                        }
                        poner(y_base + r as isize, Line::from(spans));
                    }
                    offset_col += cols;
                }
                return (y_top - 2, y_top + alto_bloque + 2, Some(escala));
            }
        }
    }

    // Último recurso solo para ventanas extremadamente diminutas (< 18 cols o < 6 filas)
    let util = ancho_max.min(76).saturating_sub(4).max(12);
    let trozos = partir(verso, util);
    let total_chars: usize = trozos.iter().map(|x| x.chars().count() + 1).sum();
    let frente = prog.clamp(0.0, 1.0) * total_chars as f64;
    let mut desde = 0usize;
    for (k, trozo) in trozos.iter().enumerate() {
        let mut spans = Vec::with_capacity(trozo.chars().count());
        for (i, ch) in trozo.chars().enumerate() {
            let col = color_barrido((desde + i) as f64, frente, 4.0, p);
            spans.push(Span::styled(ch.to_string(), Style::new().fg(col).bold()));
        }
        poner(foco_y + k as isize, Line::from(spans));
        desde += trozo.chars().count() + 1;
    }
    let alto = trozos.len() as isize;
    (foco_y - 2, foco_y + alto + 1, None)
}

fn dibujar_letra(f: &mut Frame, app: &mut App, area: Rect, p: Paleta) {
    let t_suave = app.tiempo_suave();
    let t_real = app.iniciado_en.elapsed().as_secs_f64();

    // Si la canción todavía está cargando, no reproducir ni animar en bucle ningún verso:
    // mostrar los orbes grandes de espera hasta que el audio realmente empiece a sonar.
    if app.cargando {
        let b = caja(t("Karaoke  ·  z/c desfase  ·  l cerrar"), true, p);
        let dentro = b.inner(area);
        f.render_widget(b, area);
        app.zonas.contenido = dentro;
        let alto = dentro.height as usize;
        let mut filas: Vec<Line> = vec![Line::default(); alto];
        let medio = (alto / 2) as isize;
        pintar_orbes_grandes(
            &mut filas,
            medio,
            t_real,
            Some(t("Cargando canción…").to_string()),
            p,
        );
        f.render_widget(Paragraph::new(filas).alignment(Alignment::Center), dentro);
        return;
    }

    let idx_actual: isize = match &app.letra {
        Some(Letra::Sincronizada(l)) => {
            let ahora = t_suave + app.desfase;
            l.iter().take_while(|(m, _)| *m <= ahora).count() as isize - 1
        }
        Some(Letra::Plana(lineas)) => {
            let n = lineas.iter().filter(|s| !s.trim().is_empty()).count();
            if n == 0 {
                -1
            } else {
                let base = if app.duracion > 1.0 {
                    ((t_suave / app.duracion).clamp(0.0, 0.999) * n as f64) as isize
                } else {
                    0
                };
                (base + app.letra_scroll).clamp(0, n as isize - 1)
            }
        }
        None => -1,
    };

    if idx_actual != app.ultimo_verso_karaoke {
        app.ultimo_verso_karaoke = idx_actual;
        app.cambio_verso_en = Instant::now();
    }
    let ease_entrada = ease_out_cubic(app.cambio_verso_en.elapsed().as_secs_f64() / 0.45);

    let titulo = match &app.letra {
        Some(Letra::Sincronizada(l)) => format!(
            "● {}  ·  {}/{}  ·  {:+.1}s",
            t("Karaoke  ·  z/c desfase  ·  l cerrar"),
            (idx_actual + 1).max(0),
            l.len(),
            app.desfase
        ),
        Some(Letra::Plana(lineas)) => {
            let n = lineas.iter().filter(|l| !l.trim().is_empty()).count();
            format!(
                "○ {}  ·  {}/{}",
                t("Letra  ·  ↑/↓ desplazar  ·  l cerrar"),
                (idx_actual + 1).max(0),
                n
            )
        }
        None => t("Karaoke  ·  z/c desfase  ·  l cerrar").to_string(),
    };

    let b = caja(&titulo, true, p);
    let dentro = b.inner(area);
    f.render_widget(b, area);
    app.zonas.contenido = dentro;

    let alto = dentro.height as usize;
    let ancho_grande_max = (dentro.width as usize).saturating_sub(4).max(12);
    let ancho_medio_max = (dentro.width as usize).saturating_sub(6).max(16);
    let util_normal = (dentro.width as usize).min(76).saturating_sub(4).max(14);
    let foco_y = ((alto * 46) / 100).clamp(4, alto.saturating_sub(5).max(4)) as isize;

    // Convierte un verso a MAYÚSCULAS con tracking espaciado ("H O L A   M U N D O").
    // Para scripts CJK evita ensanchar en exceso los ideogramas (que ya ocupan 2 columnas).
    let espaciado = |s: &str| -> String {
        if fuente::tiene_cjk(s) {
            return s.to_string();
        }
        let mut out = String::with_capacity(s.len() * 2);
        let mut prev_espacio = false;
        for (i, ch) in s.to_uppercase().chars().enumerate() {
            if ch.is_whitespace() {
                if !prev_espacio && i > 0 {
                    out.push_str("   ");
                }
                prev_espacio = true;
            } else {
                if i > 0 && !prev_espacio {
                    out.push(' ');
                }
                out.push(ch);
                prev_espacio = false;
            }
        }
        out
    };

    // Renderiza un verso de contexto (-1 o +1) en bloque proporcional de un solo color:
    // mantiene la jerarquía visual respecto a la escala del verso activo.
    let bloque_contexto_prop =
        |s: &str, col: Color, escala_activa: Option<fuente::Escala>| -> Option<Vec<Line<'static>>> {
            if !fuente::soportado(s) || ancho_grande_max < 24 {
                return None;
            }
            // Solo pintamos bloque bitmap en contexto cuando el verso activo es Grande
            // (así nunca queda un verso de contexto igual o más grande que el activo en ventanas chicas).
            if escala_activa != Some(fuente::Escala::Grande) {
                return None;
            }
            let candidatos: &[fuente::Escala] = if alto >= 20 && !fuente::tiene_cjk(s) {
                &[fuente::Escala::Grande, fuente::Escala::Mediana]
            } else if alto >= 14 {
                &[fuente::Escala::Mediana]
            } else {
                return None;
            };
            for &esc in candidatos {
                if fuente::ancho_en_escala(s, esc) <= ancho_grande_max {
                    let b = fuente::render_filas(s, esc);
                    let estilo = Style::new().fg(col);
                    return Some(
                        b.into_iter()
                            .map(|fila| {
                                let txt: String = fila.into_iter().collect();
                                Line::from(Span::styled(txt, estilo))
                            })
                            .collect(),
                    );
                }
            }
            None
        };

    let pintar_contexto = |filas: &mut [Line<'static>],
                           y_arriba_ini: isize,
                           y_abajo_ini: isize,
                           escala_activa: Option<fuente::Escala>,
                           anteriores: &[&str],
                           siguientes: &[&str]| {
        let mut poner = |y: isize, linea: Line<'static>| {
            if let Some(slot) = usize::try_from(y).ok().and_then(|y| filas.get_mut(y)) {
                *slot = linea;
            }
        };

        // Siguientes (abajo): +1 proporcional; +2 espaciado; +3 normal tenue
        let mut y = y_abajo_ini + 1;
        for (d, s) in siguientes.iter().take(3).enumerate() {
            if y >= alto as isize - 1 {
                break;
            }
            if d == 0 {
                let col_sig = mezclar_color(p.tenue, p.texto_sec, 0.75);
                if let Some(bloque) = bloque_contexto_prop(s, col_sig, escala_activa) {
                    let h = bloque.len() as isize;
                    if y + h - 1 < alto as isize {
                        for (r, linea) in bloque.into_iter().enumerate() {
                            poner(y + r as isize, linea);
                        }
                        y += h + 2;
                        continue;
                    }
                }
            }
            let (texto, estilo, ancho_l) = match d {
                0 => (espaciado(s), Style::new().fg(p.texto).bold(), ancho_medio_max),
                1 => (
                    espaciado(s),
                    Style::new().fg(mezclar_color(p.tenue, p.texto_sec, 0.5)),
                    ancho_medio_max,
                ),
                _ => (
                    (*s).to_string(),
                    Style::new().fg(mezclar_color(p.fondo_sel, p.tenue, 0.65)),
                    util_normal,
                ),
            };
            let trozos = if d <= 1 && Span::raw(&texto).width() <= ancho_l {
                vec![texto]
            } else {
                partir(s, util_normal)
            };
            for trozo in trozos {
                poner(y, Line::from(Span::styled(trozo, estilo)));
                y += 1;
            }
            y += 1;
        }

        // Anteriores (arriba): -1 proporcional atenuado (con fade); -2 espaciado muy tenue
        let mut y = y_arriba_ini - 1;
        for (d, s) in anteriores.iter().rev().take(2).enumerate() {
            if y <= 0 {
                break;
            }
            if d == 0 {
                let base_ant = mezclar_color(p.fondo_sel, p.tenue, 0.85);
                let col_ant = mezclar_color(p.texto_brillante, base_ant, ease_entrada);
                if let Some(bloque) = bloque_contexto_prop(s, col_ant, escala_activa) {
                    let h = bloque.len() as isize;
                    let y_top = y - (h - 1);
                    if y_top >= 0 {
                        for (r, linea) in bloque.into_iter().enumerate() {
                            poner(y_top + r as isize, linea);
                        }
                        y = y_top - 2;
                        continue;
                    }
                }
            }
            let (texto, col, ancho_l) = match d {
                0 => (
                    espaciado(s),
                    mezclar_color(p.texto_brillante, p.tenue, ease_entrada.max(0.55)),
                    ancho_medio_max,
                ),
                _ => (
                    espaciado(s),
                    mezclar_color(p.fondo_sel, p.tenue, 0.55),
                    ancho_medio_max,
                ),
            };
            let trozos = if Span::raw(&texto).width() <= ancho_l {
                vec![texto]
            } else {
                partir(s, util_normal)
            };
            for trozo in trozos.into_iter().rev() {
                poner(y, Line::from(Span::styled(trozo, Style::new().fg(col))));
                y -= 1;
            }
            y -= 1;
        }
    };

    match &app.letra {
        Some(Letra::Sincronizada(l)) => {
            let mut filas: Vec<Line> = vec![Line::default(); alto];
            let ahora = t_suave + app.desfase;
            let actual = usize::try_from(idx_actual).ok().and_then(|i| l.get(i));

            let (y_arr, y_abj, esc_act) = if let Some((inicio, s)) = actual {
                let fin = l.get(idx_actual as usize + 1).map_or(inicio + 5.0, |x| x.0);
                if s.trim().is_empty() {
                    let falta = (fin - ahora).ceil().max(0.0) as usize;
                    let extra = if falta > 2 { Some(format!("{falta}s")) } else { None };
                    let (a, b) = pintar_orbes_grandes(&mut filas, foco_y, t_real, extra, p);
                    (a, b, Some(fuente::Escala::Grande))
                } else {
                    let dura = (fin - inicio)
                        .min(s.chars().count() as f64 / 9.5 + 0.9)
                        .max(0.5);
                    let prog = if app.sonando {
                        ((ahora - inicio) / dura).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    pintar_verso_grande(&mut filas, foco_y, s.trim(), ancho_grande_max, prog, p)
                }
            } else if let Some((primera, _)) = l.first() {
                let falta = (primera - ahora).ceil().max(0.0) as usize;
                let extra = if falta > 0 { Some(format!("{falta}s")) } else { None };
                let (a, b) = pintar_orbes_grandes(&mut filas, foco_y, t_real, extra, p);
                (a, b, Some(fuente::Escala::Grande))
            } else {
                (foco_y - 2, foco_y + 2, None)
            };

            let anteriores: Vec<&str> = l
                .iter()
                .take(idx_actual.max(0) as usize)
                .map(|(_, s)| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            let siguientes: Vec<&str> = l
                .iter()
                .skip((idx_actual + 1).max(0) as usize)
                .map(|(_, s)| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            pintar_contexto(&mut filas, y_arr, y_abj, esc_act, &anteriores, &siguientes);

            f.render_widget(Paragraph::new(filas).alignment(Alignment::Center), dentro);
        }
        Some(Letra::Plana(lineas)) => {
            let versos: Vec<&str> = lineas
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if versos.is_empty() {
                return;
            }
            let idx = idx_actual.clamp(0, versos.len() as isize - 1) as usize;
            let prog = if app.sonando && app.duracion > 1.0 {
                let exacto = (t_suave / app.duracion).clamp(0.0, 0.999) * versos.len() as f64;
                exacto.fract()
            } else {
                0.0
            };

            let mut filas: Vec<Line> = vec![Line::default(); alto];
            let (y_arr, y_abj, esc_act) =
                pintar_verso_grande(&mut filas, foco_y, versos[idx], ancho_grande_max, prog, p);
            pintar_contexto(
                &mut filas,
                y_arr,
                y_abj,
                esc_act,
                &versos[..idx],
                &versos[idx + 1..],
            );

            f.render_widget(Paragraph::new(filas).alignment(Alignment::Center), dentro);
        }
        None => {
            let mut filas: Vec<Line> = vec![Line::default(); alto];
            let medio = (alto / 2) as isize;
            let mensaje = if app.sonando {
                app.letra_aviso
            } else {
                t("Pon una canción para ver su letra")
            };
            pintar_orbes_grandes(&mut filas, medio, t_real, Some(mensaje.to_string()), p);
            f.render_widget(Paragraph::new(filas).alignment(Alignment::Center), dentro);
        }
    }
}

fn dibujar_bienvenida(f: &mut Frame, area: Rect, p: Paleta) {
    let opciones = [
        ("/", t("Buscar canción, álbum, artista o URL")),
        ("b", t("Buscar álbum")),
        ("n", t("Nombre de la nueva lista")),
        ("l", t("letra")),
        ("T", t("Cambiar tema")),
        ("?", t("Ver todos los atajos")),
    ];
    let mut v = vec![Line::default(); (area.height as usize).saturating_sub(opciones.len() + 4) / 2];
    v.push(Line::from("♫  ♪  ♬".fg(p.acento)));
    v.push(Line::default());
    v.extend(opciones.iter().map(|(k, d)| {
        Line::from(vec![
            format!(" {k} ").fg(p.texto_inv).bg(p.acento).bold(),
            format!("  {:<36}", d).fg(p.texto),
        ])
    }));
    f.render_widget(
        Paragraph::new(v).alignment(Alignment::Center),
        area.inner(Margin::new(1, 1)),
    );
}

// ───────────────────────── Modales ─────────────────────────

fn centrado(a: Rect, ancho: u16, alto: u16) -> Rect {
    let w = ancho.min(a.width);
    let h = alto.min(a.height);
    Rect::new(a.x + (a.width - w) / 2, a.y + (a.height - h) / 2, w, h)
}

fn render_input(f: &mut Frame, area: Rect, titulo: &str, input: &InputTexto, p: Paleta) {
    let r = centrado(area, 68, 3);
    f.render_widget(Clear, r);
    let (izq, der) = input.partes_cursor();
    let linea = Line::from(vec![
        "❯ ".fg(p.rosa).bold(),
        izq.to_string().fg(p.texto),
        "█".fg(p.acento),
        der.to_string().fg(p.texto),
    ]);
    f.render_widget(Paragraph::new(linea).block(caja(titulo, true, p)), r);
}

fn dibujar_modal(f: &mut Frame, app: &App, p: Paleta) {
    let area = f.area();
    match &app.modal {
        Modal::Ninguno => {}
        Modal::Buscar { input, tab } => {
            let titulo = format!(
                "{}  [{} · Tab]",
                t("Buscar música o pegar enlace de YouTube"),
                t(tab.etiqueta())
            );
            render_input(f, area, &titulo, input, p);
        }
        Modal::NuevaLista { input } => {
            render_input(f, area, t("Nombre de la nueva lista"), input, p);
        }
        Modal::RenombrarLista { input, .. } => {
            render_input(f, area, t("Renombrar lista"), input, p);
        }
        Modal::Filtrar { input } => {
            render_input(f, area, t("Filtrar canciones"), input, p);
        }
        Modal::Importar { input } => {
            let r = centrado(area, 76, 5);
            f.render_widget(Clear, r);
            let (izq, der) = input.partes_cursor();
            let lineas = vec![
                Line::from(vec![
                    "❯ ".fg(p.rosa).bold(),
                    izq.to_string().fg(p.texto),
                    "█".fg(p.acento),
                    der.to_string().fg(p.texto),
                ]),
                Line::default(),
                Line::from("  Spotify · Apple Music · YouTube · SoundCloud · CSV / M3U8 / JSON / TXT".fg(p.tenue)),
            ];
            f.render_widget(
                Paragraph::new(lineas).block(caja("Importar lista (enlace o ruta de archivo)", true, p)),
                r,
            );
        }
        Modal::Exportar {
            nombre,
            canciones,
            sel,
        } => {
            let r = centrado(area, 68, 10);
            f.render_widget(Clear, r);
            let mut lineas = vec![
                Line::from(vec![
                    "  ♫ ".fg(p.acento),
                    nombre.clone().fg(p.texto_brillante).bold(),
                    format!(" ({})", canciones.len()).fg(p.tenue),
                ]),
                Line::default(),
            ];
            for (i, fmt) in FormatoExport::TODOS.iter().enumerate() {
                let activa = i == *sel;
                let pref = if activa { "  ▌ " } else { "    " };
                let estilo = if activa {
                    Style::new().bg(p.fondo_sel).fg(p.texto_sel).bold()
                } else {
                    Style::new().fg(p.texto)
                };
                lineas.push(Line::from(Span::styled(
                    format!("{pref}[{}] {}", i + 1, fmt.etiqueta()),
                    estilo,
                )));
            }
            lineas.push(Line::default());
            lineas.push(Line::from(
                "  ⏎ / 1-5 exportar a ~/Music/exportadas · esc cancelar".fg(p.tenue),
            ));
            f.render_widget(
                Paragraph::new(lineas).block(caja("Exportar lista a otras plataformas", true, p)),
                r,
            );
        }
        Modal::ConfirmarBorrar { nombre } => {
            let r = centrado(area, 58, 5);
            f.render_widget(Clear, r);
            let txt = vec![
                Line::from(format!("  ♫ {nombre}").fg(p.rosa).bold()),
                Line::default(),
                Line::from(format!("  {}", t("¿Eliminar esta lista? (s/enter confirma · esc cancela)")).fg(p.texto)),
            ];
            f.render_widget(
                Paragraph::new(txt).block(caja("▲", true, p).border_style(Style::new().fg(p.rojo))),
                r,
            );
        }
        Modal::ConfirmarBorrarDescarga { titulo, .. } => {
            let r = centrado(area, 64, 5);
            f.render_widget(Clear, r);
            let txt = vec![
                Line::from(format!("  ↓ {titulo}").fg(p.rosa).bold()),
                Line::default(),
                Line::from("  ¿Eliminar archivo descargado del disco? (s/enter · esc)".fg(p.texto)),
            ];
            f.render_widget(
                Paragraph::new(txt).block(caja("▲", true, p).border_style(Style::new().fg(p.rojo))),
                r,
            );
        }
        Modal::ConfirmarBorrarTodasDescargas { total } => {
            let r = centrado(area, 62, 5);
            f.render_widget(Clear, r);
            let txt = vec![
                Line::from(format!("  ↓ {} canciones descargadas", total).fg(p.rosa).bold()),
                Line::default(),
                Line::from("  ¿Eliminar TODAS las descargas del disco? (s/enter · esc)".fg(p.texto)),
            ];
            f.render_widget(
                Paragraph::new(txt).block(caja("▲", true, p).border_style(Style::new().fg(p.rojo))),
                r,
            );
        }
        Modal::Ayuda { scroll } => {
            let r = centrado(area, 76, 26);
            f.render_widget(Clear, r);
            let seccion = |s: &str| Line::from(Span::styled(format!("  ▸ {s}"), Style::new().fg(p.rosa).bold()));
            let fila = |k: &str, d: &str| {
                Line::from(vec![
                    Span::styled(format!("    {k:<14}"), Style::new().fg(p.acento).bold()),
                    Span::styled(d.to_string(), Style::new().fg(p.texto)),
                ])
            };
            let lineas = vec![
                seccion(t("Reproducción")),
                fila(t("Espacio / p"), t("Play / Pausa")),
                fila("> / .   < / ,", t("Siguiente / Anterior pista (reinicia si >4s)")),
                fila("← / →", t("Retroceder / Adelantar 5s  (Shift: ±15s)")),
                fila("+ / -   m", t("Volumen ±5%  ·  Silenciar (Mute)")),
                fila("S   R   Y", t("Aleatorio (Shuffle) · Repetir (∞/1) · Autoplay")),
                fila("=   N", t("Ecualizador (6 presets) · Normalizar volumen")),
                fila("t", t("Temporizador de apagado (15/30/45/60m / fin pista)")),
                Line::default(),
                seccion(t("Descubrimiento y Búsqueda")),
                fila("/   b", t("Buscar (Canciones/Álbumes/Artistas/Playlists/Videos) o pegar URL")),
                fila("1-5 / Tab", t("Cambiar pestaña de búsqueda al instante")),
                fila("y", t("Iniciar Radio de YouTube Music desde esta canción")),
                fila("e / E", t("Añadir a la cola / Reproducir siguiente (Play Next)")),
                Line::default(),
                seccion(t("Biblioteca y Cola")),
                fila("Tab / h", t("Cambiar foco Biblioteca ↔ Contenido")),
                fila("f", t("Añadir / Quitar de ♥ Favoritos")),
                fila("F", t("Filtrar canciones en vivo dentro de la lista")),
                fila("n / r / D", t("Nueva lista · Renombrar · Eliminar (en Biblioteca)")),
                fila("J / K / x", t("Subir / Bajar / Quitar canción (lista o cola)")),
                fila("v / g / X", t("Ver cola · Guardar cola como lista · Limpiar cola")),
                fila("d / s", t("Descargar para modo offline · Copiar enlace compartible")),
                fila("x / X (↓)", "Eliminar descarga del disco · Limpiar todas las descargas"),
                fila("I / o", "Importar (Spotify/Apple/YT/CSV/M3U8) · Exportar (CSV/M3U8/TXT/JSON)"),
                Line::default(),
                seccion(t("Letras, Apariencia y Ratón")),
                fila("l   z / c", t("Karaoke & Letras + carátula · Ajustar desfase ±0.5s")),
                fila("T   w   i", t("Cambiar tema (8 paletas) · Carátula · Idioma (5)")),
                fila(t("Ratón"), t("Clic en listas, pestañas, botones y barra de progreso/volumen")),
                Line::default(),
                Line::from(Span::styled(t("  Esc / ? para cerrar  ·  ↑/↓ desplazar"), Style::new().fg(p.tenue))),
            ];
            f.render_widget(
                Paragraph::new(lineas)
                    .block(caja(t("Atajos de teclado y controles"), true, p))
                    .scroll((*scroll, 0)),
                r,
            );
        }
    }
}
