//! Generación de sonidos suaves preconfigurados, lectura de WAV y reproducción al guardar clips.

use std::f32::consts::TAU;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use crate::audio::{CHANNELS, SAMPLE_RATE};
use crate::config::ReplaySound;

/// Generación activa para cancelar inmediatamente una vista previa anterior si se pulsa «Probar».
static PLAY_GEN: AtomicU64 = AtomicU64::new(0);

/// Silencio final (15 ms) para evitar cortes abruptos del controlador de audio.
const TAIL_SILENCE_FRAMES: usize = (SAMPLE_RATE as usize) * 15 / 1000;
/// Duración máxima admitida para un archivo WAV personalizado (5 s).
const MAX_CUSTOM_FRAMES: usize = (SAMPLE_RATE as usize) * 5;
/// Pico base suave de los sonidos sintetizados (con volumen 0.35 queda cerca de 0.19 ≈ -14 dBFS).
const SYNTH_BASE_GAIN: f32 = 0.55;

/// Genera o carga las muestras estéreo a 48 kHz listas para reproducir.
pub fn build_samples(preset: ReplaySound, custom_path: Option<&Path>, volume: f32) -> Result<Vec<f32>, String> {
    let vol = clamp_volume(volume);
    match preset {
        ReplaySound::Custom => {
            let path = custom_path.filter(|p| !p.as_os_str().is_empty()).ok_or_else(|| "No se ha seleccionado ningún archivo .wav".to_owned())?;
            let bytes = std::fs::read(path).map_err(|e| format!("No se pudo leer '{}': {e}", path.display()))?;
            decode_wav(&bytes, vol)
        }
        other => Ok(synthesize(other, vol)),
    }
}

/// Reproduce el sonido configurado al guardar un clip (en un hilo ligero).
/// Si el archivo personalizado falla, usa la campanilla suave como respaldo.
pub fn play_clip_saved(preset: ReplaySound, custom_path: Option<&Path>, volume: f32) {
    if cfg!(test) {
        return;
    }
    let samples = build_samples(preset, custom_path, volume).unwrap_or_else(|_| synthesize(ReplaySound::Chime, clamp_volume(volume)));
    spawn_playback(samples);
}

/// Valida y reproduce una vista previa del sonido desde Ajustes.
pub fn play_preview(preset: ReplaySound, custom_path: Option<&Path>, volume: f32) -> Result<(), String> {
    let samples = build_samples(preset, custom_path, volume)?;
    if cfg!(test) {
        return Ok(());
    }
    spawn_playback(samples);
    Ok(())
}

fn spawn_playback(samples: Vec<f32>) {
    let generation = PLAY_GEN.fetch_add(1, Ordering::Relaxed) + 1;
    let _ = thread::Builder::new().name("clip-sound".to_owned()).spawn(move || {
        #[cfg(windows)]
        let _ = crate::win::audio::play_stereo_f32(&samples, generation, &PLAY_GEN);
        #[cfg(not(windows))]
        let _ = (samples, generation);
    });
}

fn clamp_volume(volume: f32) -> f32 {
    if volume.is_finite() { volume.clamp(0.05, 1.0) } else { 0.35 }
}

/// Envolvente de ataque suave con coseno elevado (evita chasquidos al inicio).
fn smooth_attack(t: f32, attack_s: f32) -> f32 {
    if t <= 0.0 {
        0.0
    } else if t < attack_s {
        0.5 * (1.0 - (std::f32::consts::PI * t / attack_s).cos())
    } else {
        1.0
    }
}

/// Añade una nota cálida con armónicos tenues y ligera apertura estéreo.
fn add_warm_note(buf: &mut [f32], start_s: f32, dur_s: f32, freq: f32, amp: f32, pan: f32, decay_rate: f32, h2: f32, h3: f32) {
    let sr = SAMPLE_RATE as f32;
    let start = (start_s * sr).round() as usize;
    let len = (dur_s * sr).round() as usize;
    let total_frames = buf.len() / CHANNELS;
    let end = (start + len).min(total_frames);
    let left_gain = ((1.0 - pan) * 0.5).clamp(0.25, 0.85);
    let right_gain = ((1.0 + pan) * 0.5).clamp(0.25, 0.85);
    let fade_out_s = 0.025;
    for frame in start..end {
        let t = (frame - start) as f32 / sr;
        let rem = dur_s - t;
        let attack = smooth_attack(t, 0.006);
        let release = if rem < fade_out_s { (rem / fade_out_s).clamp(0.0, 1.0) } else { 1.0 };
        let env1 = attack * release * (-decay_rate * t).exp();
        let env2 = attack * release * (-decay_rate * 1.8 * t).exp();
        let env3 = attack * release * (-decay_rate * 2.5 * t).exp();
        let sample = amp
            * ((TAU * freq * t).sin() * env1
                + h2 * (TAU * freq * 2.0 * t).sin() * env2
                + h3 * (TAU * freq * 3.0 * t).sin() * env3);
        let idx = frame * CHANNELS;
        buf[idx] += sample * left_gain * 1.414;
        buf[idx + 1] += sample * right_gain * 1.414;
    }
}

/// Sintetiza los sonidos preconfigurados en estéreo f32 a 48 kHz.
fn synthesize(preset: ReplaySound, volume: f32) -> Vec<f32> {
    let sr = SAMPLE_RATE as usize;
    let mut buf = match preset {
        ReplaySound::Chime | ReplaySound::Custom => {
            // Dos notas ascendentes cálidas estilo marimba/Rhodes: E5 (659.25 Hz) → B5 (987.77 Hz).
            let frames = sr * 340 / 1000 + TAIL_SILENCE_FRAMES;
            let mut b = vec![0.0f32; frames * CHANNELS];
            add_warm_note(&mut b, 0.0, 0.25, 659.25, 0.82, -0.14, 9.5, 0.18, 0.04);
            add_warm_note(&mut b, 0.075, 0.265, 987.77, 0.90, 0.14, 8.5, 0.18, 0.04);
            b
        }
        ReplaySound::Droplet => {
            // Gota suave: seno limpio con deslizamiento 520 → 880 Hz en 110 ms + eco tenue.
            let frames = sr * 200 / 1000 + TAIL_SILENCE_FRAMES;
            let mut b = vec![0.0f32; frames * CHANNELS];
            let main_frames = sr * 140 / 1000;
            let mut phase = 0.0f32;
            for frame in 0..main_frames.min(frames) {
                let t = frame as f32 / sr as f32;
                let u = (t / 0.11).clamp(0.0, 1.0);
                let freq = 520.0 + (880.0 - 520.0) * (1.0 - (1.0 - u) * (1.0 - u));
                phase += TAU * freq / sr as f32;
                let attack = smooth_attack(t, 0.005);
                let env = attack * (-14.0 * t).exp();
                let s = 0.95 * phase.sin() * env;
                let idx = frame * CHANNELS;
                b[idx] += s * 0.96;
                b[idx + 1] += s * 1.04;
            }
            add_warm_note(&mut b, 0.085, 0.115, 880.0, 0.26, 0.18, 18.0, 0.05, 0.0);
            b
        }
        ReplaySound::SoftPop => {
            // Doble toque percusivo cálido y discreto: 440→360 Hz y 660→580 Hz.
            let frames = sr * 140 / 1000 + TAIL_SILENCE_FRAMES;
            let mut b = vec![0.0f32; frames * CHANNELS];
            let pulses = [(0.0f32, 0.035f32, 440.0f32, 360.0f32, 0.85f32, -0.10f32), (0.065, 0.045, 660.0, 580.0, 0.95, 0.10)];
            for (start_s, dur_s, f0, f1, amp, pan) in pulses {
                let start = (start_s * sr as f32).round() as usize;
                let len = (dur_s * sr as f32).round() as usize;
                let end = (start + len).min(frames);
                let mut phase = 0.0f32;
                let left_gain = ((1.0 - pan) * 0.5).clamp(0.3, 0.8) * 1.414;
                let right_gain = ((1.0 + pan) * 0.5).clamp(0.3, 0.8) * 1.414;
                for frame in start..end {
                    let t = (frame - start) as f32 / sr as f32;
                    let u = (t / dur_s).clamp(0.0, 1.0);
                    let freq = f0 + (f1 - f0) * u;
                    phase += TAU * freq / sr as f32;
                    let attack = smooth_attack(t, 0.004);
                    let rem = dur_s - t;
                    let release = if rem < 0.010 { (rem / 0.010).clamp(0.0, 1.0) } else { 1.0 };
                    let env = attack * release * (-32.0 * t).exp();
                    let s = amp * (phase.sin() + 0.10 * (phase * 2.0).sin()) * env;
                    let idx = frame * CHANNELS;
                    b[idx] += s * left_gain;
                    b[idx + 1] += s * right_gain;
                }
            }
            b
        }
        ReplaySound::Bell => {
            // Arpegio sutil de tríada mayor: C5, E5, G5 escalonados cada 45 ms con brillo de octava.
            let frames = sr * 400 / 1000 + TAIL_SILENCE_FRAMES;
            let mut b = vec![0.0f32; frames * CHANNELS];
            add_warm_note(&mut b, 0.0, 0.32, 523.25, 0.62, -0.22, 7.5, 0.10, 0.02);
            add_warm_note(&mut b, 0.045, 0.32, 659.25, 0.66, 0.0, 7.8, 0.10, 0.02);
            add_warm_note(&mut b, 0.090, 0.31, 783.99, 0.72, 0.22, 7.2, 0.10, 0.02);
            b
        }
    };

    // Normalizar a un pico base uniforme y aplicar el volumen del usuario.
    let peak = buf.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
    if peak > 0.0 {
        let scale = (SYNTH_BASE_GAIN / peak) * clamp_volume(volume);
        for s in &mut buf {
            *s = (*s * scale).clamp(-0.95, 0.95);
        }
    }
    buf
}

/// Decodifica un archivo WAV (PCM 8/16/24/32 bits, IEEE Float 32 bits o extensible)
/// a estéreo f32 a 48 kHz, con límite máximo de 5 s y fade-out suave si se recorta.
pub fn decode_wav(bytes: &[u8], volume: f32) -> Result<Vec<f32>, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("El archivo no es un WAV válido (encabezado RIFF/WAVE)".to_owned());
    }
    let mut format_tag: Option<u16> = None;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut data_slice: Option<&[u8]> = None;

    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]]) as usize;
        pos += 8;
        let Some(end) = pos.checked_add(size) else { break };
        if end > bytes.len() {
            return Err("El archivo WAV está truncado".to_owned());
        }
        let chunk = &bytes[pos..end];
        if id == b"fmt " {
            if chunk.len() < 16 {
                return Err("Bloque 'fmt ' inválido en el WAV".to_owned());
            }
            let mut tag = u16::from_le_bytes([chunk[0], chunk[1]]);
            channels = u16::from_le_bytes([chunk[2], chunk[3]]);
            sample_rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            bits_per_sample = u16::from_le_bytes([chunk[14], chunk[15]]);
            if tag == 0xFFFE && chunk.len() >= 26 {
                // WAVE_FORMAT_EXTENSIBLE: los dos primeros bytes del SubFormat GUID indican PCM (1) o Float (3).
                tag = u16::from_le_bytes([chunk[24], chunk[25]]);
            }
            format_tag = Some(tag);
        } else if id == b"data" {
            data_slice = Some(chunk);
        }
        // Los chunks RIFF se alinean a límites de 2 bytes.
        pos = end + (size & 1);
    }

    let tag = format_tag.ok_or_else(|| "El WAV no contiene bloque 'fmt '".to_owned())?;
    let data = data_slice.ok_or_else(|| "El WAV no contiene datos de audio".to_owned())?;
    if channels == 0 || sample_rate == 0 {
        return Err("Formato WAV inválido (canales o frecuencia en 0)".to_owned());
    }
    let bytes_per_sample = (bits_per_sample / 8) as usize;
    let supported = matches!((tag, bits_per_sample), (1, 8 | 16 | 24 | 32) | (3, 32));
    if !supported || bytes_per_sample == 0 {
        return Err(format!("Formato WAV no compatible (tipo {tag}, {bits_per_sample} bits)"));
    }

    let frame_bytes = bytes_per_sample * channels as usize;
    let src_frames = data.len() / frame_bytes;
    if src_frames == 0 {
        return Err("El archivo WAV no contiene muestras de audio".to_owned());
    }

    let read_sample = |slice: &[u8]| -> f32 {
        match (tag, bits_per_sample) {
            (1, 8) => (slice[0] as f32 - 128.0) / 128.0,
            (1, 16) => i16::from_le_bytes([slice[0], slice[1]]) as f32 / 32768.0,
            (1, 24) => {
                let raw = ((slice[2] as i32) << 24 | (slice[1] as i32) << 16 | (slice[0] as i32) << 8) >> 8;
                raw as f32 / 8_388_608.0
            }
            (1, 32) => i32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as f32 / 2_147_483_648.0,
            (3, 32) => {
                let v = f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]);
                if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 }
            }
            _ => 0.0,
        }
    };

    // Convertir a estéreo (mono duplicado o canales L/R si es estéreo/multicanal).
    let mut stereo = Vec::with_capacity(src_frames * CHANNELS);
    for f in 0..src_frames {
        let base = f * frame_bytes;
        let left = read_sample(&data[base..base + bytes_per_sample]);
        let right = if channels >= 2 {
            read_sample(&data[base + bytes_per_sample..base + 2 * bytes_per_sample])
        } else {
            left
        };
        stereo.push(left);
        stereo.push(right);
    }

    // Remuestrear linealmente a 48 kHz si difiere la frecuencia de muestreo.
    let mut out = if sample_rate == SAMPLE_RATE {
        stereo
    } else {
        let ratio = sample_rate as f64 / SAMPLE_RATE as f64;
        let dst_frames = ((src_frames as f64) / ratio).round().max(1.0) as usize;
        let cap_frames = dst_frames.min(MAX_CUSTOM_FRAMES);
        let mut resampled = Vec::with_capacity((cap_frames + TAIL_SILENCE_FRAMES) * CHANNELS);
        for i in 0..cap_frames {
            let src_pos = i as f64 * ratio;
            let idx0 = (src_pos as usize).min(src_frames - 1);
            let idx1 = (idx0 + 1).min(src_frames - 1);
            let frac = (src_pos - idx0 as f64) as f32;
            let l = stereo[idx0 * 2] + (stereo[idx1 * 2] - stereo[idx0 * 2]) * frac;
            let r = stereo[idx0 * 2 + 1] + (stereo[idx1 * 2 + 1] - stereo[idx0 * 2 + 1]) * frac;
            resampled.push(l);
            resampled.push(r);
        }
        resampled
    };

    // Limitar a 5 segundos máximos con fade-out suave de 20 ms si se recorta.
    let max_samples = MAX_CUSTOM_FRAMES * CHANNELS;
    let trimmed = out.len() > max_samples;
    if trimmed {
        out.truncate(max_samples);
        let fade_frames = (SAMPLE_RATE as usize) * 20 / 1000;
        let total = out.len() / CHANNELS;
        let start_fade = total.saturating_sub(fade_frames);
        for f in start_fade..total {
            let g = (total - f) as f32 / fade_frames as f32;
            out[f * 2] *= g;
            out[f * 2 + 1] *= g;
        }
    }

    let gain = clamp_volume(volume) * 0.70;
    for s in &mut out {
        *s = (*s * gain).clamp(-0.95, 0.95);
    }
    out.resize(out.len() + TAIL_SILENCE_FRAMES * CHANNELS, 0.0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_wav(tag: u16, channels: u16, sample_rate: u32, bits: u16, data: &[u8], extra_chunk: bool) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&0u32.to_le_bytes()); // relleno
        out.extend_from_slice(b"WAVE");
        if extra_chunk {
            out.extend_from_slice(b"JUNK");
            out.extend_from_slice(&3u32.to_le_bytes()); // impar para probar padding
            out.extend_from_slice(&[1, 2, 3, 0]);
        }
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        let byte_rate = sample_rate * channels as u32 * (bits as u32 / 8);
        let block_align = channels * (bits / 8);
        out.extend_from_slice(&byte_rate.to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        if data.len() % 2 == 1 {
            out.push(0);
        }
        let riff_size = (out.len() - 8) as u32;
        out[4..8].copy_from_slice(&riff_size.to_le_bytes());
        out
    }

    #[test]
    fn all_presets_are_smooth_finite_and_quiet_at_default_volume() {
        for preset in [ReplaySound::Chime, ReplaySound::Droplet, ReplaySound::SoftPop, ReplaySound::Bell] {
            let samples = build_samples(preset, None, 0.35).unwrap();
            assert!(!samples.is_empty(), "{preset:?}");
            assert_eq!(samples.len() % CHANNELS, 0, "{preset:?}");
            assert!(samples.iter().all(|s| s.is_finite()), "{preset:?}");
            let peak = samples.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
            assert!((0.05..=0.35).contains(&peak), "{preset:?}: pico inesperado {peak}");
            assert_eq!(samples[0], 0.0, "{preset:?}: no inicia en silencio");
            assert_eq!(samples[samples.len() - 1], 0.0, "{preset:?}: no termina en silencio");
            let frames = samples.len() / CHANNELS;
            assert!((SAMPLE_RATE as usize / 10..=SAMPLE_RATE as usize).contains(&frames), "{preset:?}: {frames} frames");
        }
    }

    #[test]
    fn decode_wav_supports_pcm_float_resampling_and_limits() {
        // PCM 16-bit mono a 44.1 kHz con chunk JUNK impar.
        let mut pcm = Vec::new();
        for i in 0..4410u32 {
            let s = ((TAU * 440.0 * i as f32 / 44_100.0).sin() * 20_000.0) as i16;
            pcm.extend_from_slice(&s.to_le_bytes());
        }
        let wav_mono = make_wav(1, 1, 44_100, 16, &pcm, true);
        let decoded = decode_wav(&wav_mono, 0.35).unwrap();
        let expected_frames = 4800 + TAIL_SILENCE_FRAMES;
        assert_eq!(decoded.len(), expected_frames * CHANNELS);
        assert!(decoded.iter().all(|s| s.is_finite()));

        // IEEE Float 32-bit estéreo a 48 kHz.
        let mut flt = Vec::new();
        for _ in 0..480 {
            flt.extend_from_slice(&0.5f32.to_le_bytes());
            flt.extend_from_slice(&(-0.5f32).to_le_bytes());
        }
        let wav_flt = make_wav(3, 2, 48_000, 32, &flt, false);
        let dec_flt = decode_wav(&wav_flt, 0.5).unwrap();
        assert_eq!(dec_flt.len(), (480 + TAIL_SILENCE_FRAMES) * CHANNELS);
        assert!((dec_flt[0] + dec_flt[1]).abs() < 1e-6);

        // Límite de 5 segundos.
        let long_data = vec![0u8; (SAMPLE_RATE as usize * 6) * 2];
        let wav_long = make_wav(1, 1, SAMPLE_RATE, 16, &long_data, false);
        let dec_long = decode_wav(&wav_long, 0.35).unwrap();
        assert_eq!(dec_long.len(), (MAX_CUSTOM_FRAMES + TAIL_SILENCE_FRAMES) * CHANNELS);

        // Rechaza datos inválidos.
        assert!(decode_wav(b"not a wav", 0.35).is_err());
        assert!(decode_wav(&wav_flt[..20], 0.35).is_err());
    }
}
