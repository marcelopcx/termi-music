mod app;
mod estado;
mod fuente;
mod idiomas;
mod medios;
mod mpv;
mod tipos;
mod transferir;
mod ui;
mod youtube;

use app::App;
use ratatui::{
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
        execute,
    },
    DefaultTerminal,
};
use std::{
    io::stdout,
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};
use tipos::Msg;

fn correr(t: &mut DefaultTerminal, app: &mut App, rx: Receiver<Msg>) -> std::io::Result<()> {
    let mut ultimo = Instant::now();
    while !app.salir {
        while let Ok(m) = rx.try_recv() {
            app.recibir(m);
        }
        app.revisar_timers_y_prefetch();
        t.draw(|f| ui::dibujar(f, app))?;
        let espera = if matches!(app.vista, app::VistaDerecha::Letras) {
            Duration::from_millis(33)
        } else {
            Duration::from_millis(60)
        };
        if event::poll(espera)? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => app.tecla(k),
                Event::Mouse(m) => app.raton(m),
                _ => {}
            }
        }
        if ultimo.elapsed() >= Duration::from_millis(100) {
            app.tick = app.tick.wrapping_add(1);
            ultimo = Instant::now();
        }
    }
    app.guardar_estado();
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    idiomas::iniciar();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--version" || a == "-V") {
        println!("termi-music {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "--buscar") {
        for c in youtube::resultados_cli(&args[1..].join(" "))? {
            println!("{}\t{}", c.id, c.titulo);
        }
        return Ok(());
    }
    let (tx, rx) = channel();
    let mut app = App::nueva(tx)?;
    let mut t = ratatui::init();
    let _ = execute!(stdout(), EnableMouseCapture);
    let r = correr(&mut t, &mut app, rx);
    let _ = execute!(stdout(), DisableMouseCapture);
    ratatui::restore();
    Ok(r?)
}
