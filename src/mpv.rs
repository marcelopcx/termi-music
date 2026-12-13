use crate::tipos::{cmd, Msg};
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    process::{Child, Stdio},
    sync::mpsc::Sender,
    thread,
    time::Duration,
};

pub struct Reproductor {
    proceso: Child,
    ipc: UnixStream,
    sock: PathBuf,
    tx: Sender<Msg>,
    af_actual: String,
    volumen_inicial: f64,
}

impl Reproductor {
    pub fn nuevo(
        tx: Sender<Msg>,
        volumen: f64,
        af_inicial: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let sock = std::env::temp_dir().join(format!("termi-music-{}.sock", std::process::id()));
        let (proceso, ipc) = Self::arrancar(&sock, &tx, volumen, af_inicial)?;
        Ok(Self {
            proceso,
            ipc,
            sock,
            tx,
            af_actual: af_inicial.to_string(),
            volumen_inicial: volumen,
        })
    }

    fn arrancar(
        sock: &PathBuf,
        tx: &Sender<Msg>,
        volumen: f64,
        af: &str,
    ) -> Result<(Child, UnixStream), Box<dyn std::error::Error>> {
        let _ = fs::remove_file(sock);
        let mut c = cmd("mpv");
        c.args([
            "--idle=yes",
            "--no-video",
            "--audio-display=no",
            "--force-window=no",
            "--no-terminal",
            "--no-config",
            "--ytdl-format=bestaudio/best",
            "--cache=yes",
            "--demuxer-max-bytes=50MiB",
            "--demuxer-readahead-secs=30",
            "--msg-level=all=error",
        ])
        .arg(format!("--volume={}", volumen.clamp(0.0, 130.0) as i64))
        .arg(format!("--input-ipc-server={}", sock.display()))
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

        if !af.is_empty() {
            c.arg(format!("--af={af}"));
        }

        let mut proceso = c.spawn()?;

        if let Some(stderr) = proceso.stderr.take() {
            let tx_err = tx.clone();
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for linea in reader.lines().map_while(Result::ok) {
                    let l = linea.trim();
                    if l.is_empty()
                        || l.contains("hiservices-xpcservice")
                        || l.contains("Connection invalid")
                        || l.contains("Connection Invalid")
                    {
                        continue;
                    }
                    if tx_err.send(Msg::MpvError(l.to_string())).is_err() {
                        break;
                    }
                }
            });
        }

        let mut intentos = 0;
        let ipc = loop {
            match UnixStream::connect(sock) {
                Ok(s) => break s,
                Err(e) if intentos > 100 => return Err(e.into()),
                Err(_) => thread::sleep(Duration::from_millis(50)),
            }
            intentos += 1;
        };

        let lector = BufReader::new(ipc.try_clone()?);
        let tx_ev = tx.clone();
        thread::spawn(move || {
            for l in lector.lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str(&l) {
                    if tx_ev.send(Msg::Mpv(v)).is_err() {
                        break;
                    }
                }
            }
        });

        let mut ipc_mut = ipc;
        for (i, p) in [
            "time-pos",
            "duration",
            "pause",
            "volume",
            "mute",
            "media-title",
            "core-idle",
        ]
        .iter()
        .enumerate()
        {
            let _ = writeln!(ipc_mut, "{}", json!({ "command": ["observe_property", i + 1, p] }));
        }

        Ok((proceso, ipc_mut))
    }

    pub fn asegurar_vivo(&mut self, volumen: f64) {
        let muerto = match self.proceso.try_wait() {
            Ok(Some(_)) | Err(_) => true,
            Ok(None) => false,
        };
        if muerto {
            if let Ok((p, ipc)) = Self::arrancar(&self.sock, &self.tx, volumen, &self.af_actual) {
                self.proceso = p;
                self.ipc = ipc;
            }
        }
    }

    pub fn enviar(&mut self, c: Value) {
        if writeln!(self.ipc, "{}", json!({ "command": c })).is_err() {
            self.asegurar_vivo(self.volumen_inicial);
            let _ = writeln!(self.ipc, "{}", json!({ "command": c }));
        }
    }

    pub fn cargar(&mut self, fuente: &str) {
        self.enviar(json!(["loadfile", fuente, "replace"]));
        self.enviar(json!(["set_property", "pause", false]));
    }

    pub fn detener(&mut self) {
        self.enviar(json!(["stop"]));
    }

    pub fn alternar_pausa(&mut self) {
        self.enviar(json!(["cycle", "pause"]));
    }

    pub fn pausar(&mut self, pausa: bool) {
        self.enviar(json!(["set_property", "pause", pausa]));
    }

    pub fn buscar_rel(&mut self, segundos: f64) {
        self.enviar(json!(["seek", segundos, "relative"]));
    }

    pub fn buscar_abs(&mut self, segundos: f64) {
        self.enviar(json!(["seek", segundos.max(0.0), "absolute"]));
    }

    pub fn poner_volumen(&mut self, vol: f64) {
        let v = vol.clamp(0.0, 130.0);
        self.volumen_inicial = v;
        self.enviar(json!(["set_property", "volume", v]));
    }

    pub fn ajustar_volumen(&mut self, delta: f64) {
        self.enviar(json!(["add", "volume", delta]));
    }

    pub fn poner_silencio(&mut self, mute: bool) {
        self.enviar(json!(["set_property", "mute", mute]));
    }

    pub fn alternar_silencio(&mut self) {
        self.enviar(json!(["cycle", "mute"]));
    }

    pub fn aplicar_af(&mut self, af: &str) {
        self.af_actual = af.to_string();
        self.enviar(json!(["set_property", "af", af]));
    }
}

impl Drop for Reproductor {
    fn drop(&mut self) {
        let _ = self.proceso.kill();
        let _ = self.proceso.wait();
        let _ = fs::remove_file(&self.sock);
    }
}
