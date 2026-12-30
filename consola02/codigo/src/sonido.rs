//! Sonidos de computadora de los 70, sintetizados en el momento (no hay
//! ninguna grabación). Un solo hilo los reproduce, de a uno por vez.

use crate::dibujo::Azar;
use std::sync::mpsc::{self, Sender};

const HZ: u32 = 22050;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Son {
    /// Arranque y tableteo mientras se escribe la pantalla.
    Escritura,
    /// Ráfaga corta al actualizar los datos.
    Refresco,
    Seleccion,
    Alerta,
}

pub struct Parlante(Sender<(Son, f32)>);

impl Parlante {
    pub fn nuevo() -> Self {
        let (tx, rx) = mpsc::channel::<(Son, f32)>();
        std::thread::spawn(move || {
            let mut azar = Azar(0x2037_1979);
            let mut salida = Salida::default();
            while let Ok(mut s) = rx.recv() {
                // Si se acumularon pedidos vale el último que no sea de relleno.
                while let Ok(n) = rx.try_recv() {
                    if n.0 != Son::Refresco || s.0 == Son::Refresco {
                        s = n;
                    }
                }
                salida.tocar(&generar(s.0, s.1, &mut azar));
            }
        });
        Parlante(tx)
    }
    pub fn tocar(&self, s: Son, volumen: f32) {
        let _ = self.0.send((s, volumen));
    }
}

/// Suma un pitido en `t` (segundos). `dureza` 0 = seno, 1 = casi cuadrada.
fn pitido(b: &mut Vec<f32>, t: f32, dur: f32, f0: f32, f1: f32, vol: f32, dureza: f32) {
    let ini = (t * HZ as f32) as usize;
    let n = (dur * HZ as f32) as usize;
    if b.len() < ini + n {
        b.resize(ini + n, 0.0);
    }
    let mut fase = 0.0f32;
    for i in 0..n {
        let u = i as f32 / n as f32;
        fase += std::f32::consts::TAU * (f0 + (f1 - f0) * u) / HZ as f32;
        let s = fase.sin();
        let onda = s * (1.0 - dureza) + (s * 4.0).clamp(-1.0, 1.0) * dureza * 0.7;
        // Ataque de 1 ms y caída, para que no chasquee.
        let env = (i as f32 / (HZ as f32 * 0.001)).min(1.0) * (1.0 - u).powf(0.6);
        b[ini + i] += onda * env * vol;
    }
}

/// Golpeteo: un pulso muy corto por carácter, con pausas de fin de renglón.
fn tableteo(b: &mut Vec<f32>, desde: f32, dur: f32, vol: f32, a: &mut Azar) {
    let notas = [1180.0, 1320.0, 1560.0, 1760.0, 2090.0];
    let mut t = desde;
    let mut renglon = 8 + a.hasta(14);
    while t < desde + dur {
        let f = notas[a.hasta(notas.len())];
        pitido(b, t, 0.016, f, f * 0.96, vol, 0.8);
        pitido(b, t, 0.006, 3900.0, 2600.0, vol * 0.35, 1.0);
        t += 0.026 + a.hasta(8) as f32 * 0.001;
        renglon -= 1;
        if renglon == 0 {
            pitido(b, t, 0.03, 620.0, 600.0, vol * 0.9, 0.5);
            t += 0.07 + a.hasta(50) as f32 * 0.001;
            renglon = 8 + a.hasta(14);
        }
    }
}

pub const SEG_ESCRITURA: f32 = 2.6;

fn generar(s: Son, volumen: f32, a: &mut Azar) -> Vec<i16> {
    let mut b = Vec::new();
    match s {
        Son::Escritura => {
            // Relé, zumbido que levanta y tableteo.
            pitido(&mut b, 0.0, 0.09, 130.0, 55.0, 0.8, 0.4);
            pitido(&mut b, 0.02, 0.5, 90.0, 210.0, 0.22, 0.2);
            tableteo(&mut b, 0.12, SEG_ESCRITURA - 0.4, 0.34, a);
            pitido(&mut b, SEG_ESCRITURA - 0.15, 0.09, 990.0, 990.0, 0.4, 0.3);
            pitido(&mut b, SEG_ESCRITURA - 0.03, 0.16, 1320.0, 1320.0, 0.4, 0.3);
        }
        Son::Refresco => {
            let d = 0.12 + a.hasta(16) as f32 * 0.01;
            tableteo(&mut b, 0.0, d, 0.13, a);
        }
        Son::Seleccion => {
            pitido(&mut b, 0.0, 0.04, 1560.0, 1560.0, 0.35, 0.5);
            pitido(&mut b, 0.05, 0.06, 2090.0, 2090.0, 0.35, 0.5);
        }
        Son::Alerta => {
            for i in 0..4 {
                let t = i as f32 * 0.42;
                pitido(&mut b, t, 0.2, 740.0, 740.0, 0.55, 0.7);
                pitido(&mut b, t + 0.2, 0.2, 520.0, 520.0, 0.55, 0.7);
            }
        }
    }
    b.iter()
        .map(|v| ((v * volumen).clamp(-1.0, 1.0) * 30000.0) as i16)
        .collect()
}

fn wav(m: &[i16]) -> Vec<u8> {
    let n = m.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + n as usize);
    v.extend(b"RIFF");
    v.extend((36 + n).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend([1, 0, 1, 0]); // PCM, mono
    v.extend(HZ.to_le_bytes());
    v.extend((HZ * 2).to_le_bytes());
    v.extend([2, 0, 16, 0]);
    v.extend(b"data");
    v.extend(n.to_le_bytes());
    v.extend(m.iter().flat_map(|x| x.to_le_bytes()));
    v
}

/// Guarda todos los sonidos como .wav (opción --sonidos).
pub fn exportar(dir: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut a = Azar(0x2037_1979);
    for s in [Son::Escritura, Son::Refresco, Son::Seleccion, Son::Alerta] {
        let nombre = format!("{s:?}.wav").to_lowercase();
        std::fs::write(std::path::Path::new(dir).join(nombre), wav(&generar(s, 1.0, &mut a)))?;
    }
    Ok(())
}

#[cfg(windows)]
#[derive(Default)]
struct Salida;

#[cfg(windows)]
impl Salida {
    fn tocar(&mut self, m: &[i16]) {
        use windows_sys::Win32::Media::Audio::*;
        let w = wav(m);
        // SND_SYNC: `w` sigue vivo hasta que termina de sonar.
        unsafe {
            PlaySoundW(w.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_SYNC | SND_NODEFAULT);
        }
    }
}

/// En Linux se usa el reproductor que ya trae el sistema (PulseAudio,
/// PipeWire o ALSA), sin enlazar bibliotecas de audio.
#[cfg(not(windows))]
#[derive(Default)]
struct Salida {
    cual: usize,
}

#[cfg(not(windows))]
impl Salida {
    fn tocar(&mut self, m: &[i16]) {
        use std::io::Write;
        use std::process::{Command, Stdio};
        const PROGRAMAS: [(&str, &[&str]); 2] = [
            (
                "pacat",
                &["--playback", "--raw", "--format=s16le", "--rate=22050", "--channels=1",
                  "--latency-msec=60", "--client-name=cyber-monitor"],
            ),
            ("aplay", &["-q", "-t", "wav", "-"]),
        ];
        while let Some((prog, args)) = PROGRAMAS.get(self.cual) {
            let hijo = Command::new(prog)
                .args(*args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            if let Ok(mut h) = hijo {
                let mut datos = wav(m);
                if self.cual == 0 {
                    datos.drain(..44); // pacat recibe las muestras sin cabecera
                }
                if let Some(mut e) = h.stdin.take() {
                    let _ = e.write_all(&datos);
                }
                if h.wait().is_ok_and(|s| s.success()) {
                    return;
                }
            }
            self.cual += 1; // no anda: probar el siguiente; si no hay, silencio
        }
    }
}
