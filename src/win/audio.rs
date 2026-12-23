//! Audio capture through WASAPI, in shared mode with automatic conversion to 48 kHz stereo f32.

use std::collections::{HashMap, HashSet, VecDeque};
use std::error::Error;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use wasapi::{AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
    eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{HRESULT, Interface};

use crate::audio::{CHANNELS, Device, InputKind, InputShared, SAMPLE_RATE};
use crate::i18n::tr;

fn direction(kind: &InputKind) -> Direction {
    match kind {
        // Loopback capture opens the render (output) endpoint.
        InputKind::System | InputKind::SystemExcept(_) | InputKind::SystemExceptMany(_) | InputKind::Application(_) => Direction::Render,
        InputKind::Microphone => Direction::Capture,
    }
}

/// Lista los procesos con sesiones de audio activas en el dispositivo de salida predeterminado.
/// Debe ejecutarse en un hilo con COM inicializado como MTA.
fn active_audio_pids_mta() -> Vec<(u32, String)> {
    let list = || -> Result<Vec<(u32, String)>, Box<dyn Error>> {
        wasapi::initialize_mta().ok()?;
        let own_pid = std::process::id();
        let enumerator: IMMDeviceEnumerator = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let device = unsafe { enumerator.GetDefaultAudioEndpoint(eRender, eConsole)? };
        let manager: IAudioSessionManager2 = unsafe { device.Activate(CLSCTX_ALL, None)? };
        let sessions = unsafe { manager.GetSessionEnumerator()? };
        let count = unsafe { sessions.GetCount()? };
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for i in 0..count {
            let Ok(ctrl) = (unsafe { sessions.GetSession(i) }) else { continue };
            let Ok(state) = (unsafe { ctrl.GetState() }) else { continue };
            if state != AudioSessionStateActive {
                continue;
            }
            let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
            let Ok(pid) = (unsafe { ctrl2.GetProcessId() }) else { continue };
            if pid == 0 || pid == own_pid || !seen.insert(pid) {
                continue;
            }
            if let Some(exe) = super::capture::process_exe(pid) {
                out.push((pid, exe));
            }
        }
        Ok(out)
    };
    list().unwrap_or_default()
}

/// Versión segura desde cualquier hilo (incluido el hilo STA de la interfaz gráfica).
pub fn active_audio_pids() -> Vec<(u32, String)> {
    thread::spawn(active_audio_pids_mta).join().unwrap_or_default()
}

/// Active endpoints for an input kind. One that cannot be read (unplugged just now, or a driver
/// that gives no name) is left out, without hiding the others.
pub fn list_devices(kind: InputKind) -> Vec<Device> {
    let dir = direction(&kind);
    let list = move || -> Result<Vec<Device>, Box<dyn Error>> {
        wasapi::initialize_mta().ok()?;
        let collection = DeviceEnumerator::new()?.get_device_collection(dir)?;
        let read = |device: wasapi::Device| Some(Device { id: device.get_id().ok()?, name: device.get_friendlyname().ok()? });
        Ok(collection.into_iter().flatten().filter_map(read).collect())
    };
    // COM is initialized per thread; keep it off the UI thread.
    thread::spawn(move || list().map_err(|e| e.to_string())).join().ok().and_then(Result::ok).unwrap_or_default()
}

/// Captures until asked to stop. An input on the default device follows it: when Windows
/// switches to another (headphones plugged in) or the one in use goes away, the new default is
/// opened. A chosen device that goes away, or a stream that never opened, ends with an error.
pub fn capture(kind: InputKind, device_id: Option<&str>, shared: &InputShared) -> Result<(), Box<dyn Error>> {
    wasapi::initialize_mta().ok()?;
    if let InputKind::SystemExceptMany(excluded) = &kind {
        return capture_except_many(excluded, shared);
    }
    let follows_default = device_id.is_none() && matches!(kind, InputKind::System | InputKind::Microphone);
    let mut opened = false;
    while !shared.stopped() {
        let started = Instant::now();
        match stream(&kind, device_id, shared, follows_default, &mut opened) {
            Ok(()) => {}
            Err(_) if follows_default && opened => {
                shared.silent();
                // The device went away, or its format changed, while it was in use: the default one
                // may be ready already.
                if started.elapsed() >= Duration::from_secs(1) {
                    continue;
                }
                // No default device for now (the only one was unplugged): try again shortly, still
                // stopping at once when asked.
                for _ in 0..20 {
                    if shared.stopped() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            }
            Err(e) => return Err(explain(&kind, e)),
        }
    }
    Ok(())
}

/// Says why a device could not be used, where the user can fix it.
fn explain(kind: &InputKind, e: Box<dyn Error>) -> Box<dyn Error> {
    const AUDCLNT_E_DEVICE_INVALIDATED: HRESULT = HRESULT(0x88890004_u32 as i32);
    const AUDCLNT_E_DEVICE_IN_USE: HRESULT = HRESULT(0x8889000A_u32 as i32);
    let windows = match e.downcast_ref::<wasapi::WasapiError>() {
        Some(wasapi::WasapiError::Windows(w)) => Some(w),
        _ => e.downcast_ref::<windows::core::Error>(),
    };
    let Some(windows) = windows else { return e };
    let mut known = vec![
        (AUDCLNT_E_DEVICE_IN_USE, tr!("otra aplicación usa este dispositivo en modo exclusivo", "another app is using this device in exclusive mode")),
        (AUDCLNT_E_DEVICE_INVALIDATED, tr!("el dispositivo se desconectó o se desactivó", "the device was unplugged or turned off")),
    ];
    // Windows' privacy settings block microphones only.
    if matches!(kind, InputKind::Microphone) {
        known.push((
            E_ACCESSDENIED,
            tr!(
                "OBS Micro no tiene acceso al micrófono: actívalo en Configuración > Privacidad y seguridad > Micrófono",
                "OBS Micro has no access to the microphone: turn it on in Settings > Privacy & security > Microphone"
            ),
        ));
    }
    super::sys::explain(windows, &known).into()
}

/// Hilo hijo ligero que captura el audio de un único PID activo para la exclusión múltiple.
struct ChildStream {
    stop: Arc<AtomicBool>,
    buffer: Arc<Mutex<VecDeque<f32>>>,
    last_active: Instant,
    thread: Option<JoinHandle<()>>,
}

impl ChildStream {
    fn start(pid: u32) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let buffer = Arc::new(Mutex::new(VecDeque::with_capacity(SAMPLE_RATE as usize * CHANNELS / 5)));
        let thread = thread::Builder::new()
            .name(format!("audio-excl-{pid}"))
            .spawn({
                let (stop, buffer) = (stop.clone(), buffer.clone());
                move || {
                    let _ = capture_single_pid(pid, &stop, &buffer);
                }
            })
            .ok();
        Self { stop, buffer, last_active: Instant::now(), thread }
    }

    fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for ChildStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn capture_single_pid(pid: u32, stop: &AtomicBool, buffer: &Mutex<VecDeque<f32>>) -> Result<(), Box<dyn Error>> {
    wasapi::initialize_mta().ok()?;
    let format = WaveFormat::new(32, 32, SampleType::Float, SAMPLE_RATE as usize, CHANNELS, None);
    let mut client = AudioClient::new_application_loopback_client(pid, true)?;
    let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };
    client.initialize_client(&format, Direction::Capture, mode, None)?;
    let event = client.set_get_eventhandle()?;
    let capture = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let mut raw: VecDeque<u8> = VecDeque::new();
    let mut scratch: Vec<u8> = Vec::with_capacity(4096);
    const MAX_CHILD_BUFFERED: usize = SAMPLE_RATE as usize * CHANNELS / 2;
    while !stop.load(Ordering::Relaxed) {
        loop {
            let before = raw.len();
            let info = capture.read_from_device_to_deque(&mut raw)?;
            if raw.len() == before {
                break;
            }
            if info.flags.silent {
                raw.range_mut(before..).for_each(|b| *b = 0);
            }
        }
        let usable = raw.len() / 4 * 4;
        if usable > 0 {
            scratch.clear();
            scratch.extend(raw.drain(..usable));
            let mut buf = buffer.lock().unwrap();
            buf.extend(scratch.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)));
            let excess = buf.len().saturating_sub(MAX_CHILD_BUFFERED);
            buf.drain(..excess);
        }
        let _ = event.wait_for_event(20);
    }
    let _ = client.stop_stream();
    Ok(())
}

/// Captura el audio de todas las aplicaciones activas EXCEPTO las listadas en `excluded_exes`.
/// Suma directamente los flujos permitidos evitando desfase y cancelación de fase.
fn capture_except_many(excluded_exes: &[String], shared: &InputShared) -> Result<(), Box<dyn Error>> {
    shared.opened();
    let mut children: HashMap<u32, ChildStream> = HashMap::new();
    let mut last_scan = Instant::now() - Duration::from_secs(1);
    let mut last_sound = Instant::now();
    let mut last_tick = Instant::now();
    let mut mixed: Vec<f32> = Vec::new();
    let excluded_lower: Vec<String> = excluded_exes.iter().map(|s| s.to_lowercase()).collect();

    while !shared.stopped() {
        let now = Instant::now();
        if now.duration_since(last_scan) >= Duration::from_millis(350) {
            last_scan = now;
            let active = active_audio_pids_mta();
            let mut active_pids = HashSet::new();
            for (pid, exe) in active {
                if excluded_lower.iter().any(|ex| exe.eq_ignore_ascii_case(ex)) {
                    continue;
                }
                active_pids.insert(pid);
                if let Some(child) = children.get_mut(&pid) {
                    child.last_active = now;
                } else {
                    children.insert(pid, ChildStream::start(pid));
                }
            }
            children.retain(|pid, child| {
                !child.finished() && (active_pids.contains(pid) || now.duration_since(child.last_active) < Duration::from_secs(3))
            });
        }

        thread::sleep(Duration::from_millis(10));
        let elapsed = last_tick.elapsed().min(Duration::from_millis(50));
        last_tick = Instant::now();
        let target_frames = (elapsed.as_secs_f64() * SAMPLE_RATE as f64).round() as usize;
        let max_samples = target_frames.max(1) * CHANNELS;
        mixed.clear();
        mixed.resize(max_samples, 0.0);
        let mut any_samples = false;
        let mut peak = 0.0f32;
        for child in children.values() {
            let mut buf = child.buffer.lock().unwrap();
            let take = buf.len().min(max_samples);
            if take > 0 {
                any_samples = true;
                for (dst, s) in mixed[..take].iter_mut().zip(buf.drain(..take)) {
                    *dst += s;
                    peak = peak.max(dst.abs());
                }
            }
        }
        if any_samples && peak > 0.0 {
            shared.deliver(mixed.clone());
            last_sound = Instant::now();
        } else if last_sound.elapsed() >= Duration::from_millis(50) {
            shared.silent();
        }
    }
    drop(children);
    Ok(())
}

/// One stream, until asked to stop or, when following the default device, until that changes.
fn stream(kind: &InputKind, device_id: Option<&str>, shared: &InputShared, follows_default: bool, opened: &mut bool) -> Result<(), Box<dyn Error>> {
    let format = WaveFormat::new(32, 32, SampleType::Float, SAMPLE_RATE as usize, CHANNELS, None);
    let enumerator = DeviceEnumerator::new()?;
    let mut device_in_use = None;
    let (mut client, mode) = match *kind {
        // Process loopback (Windows 10 2004+) only works event-driven. It includes the process
        // tree, or excludes it and takes everything else that plays.
        InputKind::Application(pid) | InputKind::SystemExcept(pid) => (
            AudioClient::new_application_loopback_client(pid, matches!(kind, InputKind::Application(_)))?,
            StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 },
        ),
        _ => {
            let device = match device_id {
                Some(id) => enumerator.get_device(id)?,
                None => enumerator.get_default_device(direction(kind))?,
            };
            device_in_use = Some(device.get_id()?);
            // A microphone always sends packets (silence too), every 10 ms: woken when each one
            // is ready instead of looking every 5 ms. Desktop sound is still looked for: its
            // loopback sends nothing while nothing plays.
            let mode = if matches!(kind, InputKind::Microphone) {
                StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 1_000_000 }
            } else {
                StreamMode::PollingShared { autoconvert: true, buffer_duration_hns: 1_000_000 }
            };
            (device.get_iaudioclient()?, mode)
        }
    };
    client.initialize_client(&format, Direction::Capture, mode, None)?;
    let event = match mode {
        StreamMode::EventsShared { .. } => Some(client.set_get_eventhandle()?),
        _ => None,
    };
    let capture = client.get_audiocaptureclient()?;
    client.start_stream()?;
    *opened = true;
    shared.opened();

    let mut raw: VecDeque<u8> = VecDeque::new();
    let mut scratch: Vec<u8> = Vec::with_capacity(4096);
    let mut checked = Instant::now();
    let mut last_sound = Instant::now();
    while !shared.stopped() {
        // Every packet waiting, not one per wake-up: otherwise a delay is never caught up.
        loop {
            let before = raw.len();
            let info = capture.read_from_device_to_deque(&mut raw)?;
            if raw.len() == before {
                break;
            }
            if info.flags.silent {
                raw.range_mut(before..).for_each(|b| *b = 0);
            }
        }
        let usable = raw.len() / 4 * 4;
        if usable > 0 {
            scratch.clear();
            scratch.extend(raw.drain(..usable));
            let mut samples = Vec::with_capacity(usable / 4);
            for c in scratch.as_chunks::<4>().0 {
                samples.push(f32::from_le_bytes(*c));
            }
            shared.deliver(samples);
            last_sound = Instant::now();
        } else if last_sound.elapsed() >= Duration::from_millis(50) {
            // Polled every 5 ms against 10 ms packets, half the polls find nothing: only a
            // longer wait is silence. Otherwise the meter dropped between packets and every
            // packet woke the window, about 100 times a second (as on Linux, after 50 ms).
            shared.silent();
        }
        if follows_default && checked.elapsed() >= Duration::from_secs(1) {
            checked = Instant::now();
            let default = enumerator.get_default_device(direction(kind)).and_then(|d| d.get_id());
            if default.ok() != device_in_use {
                break;
            }
        }
        match &event {
            // Times out while the application is silent; that is fine. A microphone's packet is
            // looked for after 10 ms at the latest, as the desktop's is in silence, in case its
            // driver does not signal.
            Some(event) => {
                let _ = event.wait_for_event(if matches!(kind, InputKind::Microphone) { 10 } else { 20 });
            }
            // After 50 ms without a packet the system is silent (a loopback delivers nothing
            // then): asked every 10 ms, not 5. Not longer: the first packets of a new sound
            // would then wait so long that the mixer, which keeps only a 10 ms cushion, would cut
            // a few ms out of that sound a second later, a click in the file.
            None => thread::sleep(Duration::from_millis(if last_sound.elapsed() >= Duration::from_millis(50) { 10 } else { 5 })),
        }
    }
    client.stop_stream()?;
    Ok(())
}

/// Reproduce audio estéreo f32 a 48 kHz por el dispositivo de salida predeterminado mediante WASAPI.
/// Se cancela de inmediato si `current_gen` cambia respecto a `generation`.
pub fn play_stereo_f32(samples: &[f32], generation: u64, current_gen: &AtomicU64) -> Result<(), Box<dyn Error>> {
    if samples.len() < CHANNELS {
        return Ok(());
    }
    wasapi::initialize_mta().ok()?;
    let enumerator = DeviceEnumerator::new()?;
    let device = enumerator.get_default_device(Direction::Render)?;
    let mut client = device.get_iaudioclient()?;
    let format = WaveFormat::new(32, 32, SampleType::Float, SAMPLE_RATE as usize, CHANNELS, None);
    let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 500_000 };
    client.initialize_client(&format, Direction::Render, mode, None)?;
    let event = client.set_get_eventhandle()?;
    let render = client.get_audiorenderclient()?;
    client.start_stream()?;

    let total_frames = samples.len() / CHANNELS;
    let mut cursor = 0usize;
    let mut bytes: Vec<u8> = Vec::with_capacity(4096);
    while cursor < total_frames && current_gen.load(Ordering::Relaxed) == generation {
        let avail = client.get_available_space_in_frames()? as usize;
        if avail > 0 {
            let count = avail.min(total_frames - cursor);
            bytes.clear();
            bytes.reserve(count * CHANNELS * 4);
            let start = cursor * CHANNELS;
            let end = start + count * CHANNELS;
            for &s in &samples[start..end] {
                bytes.extend_from_slice(&s.to_le_bytes());
            }
            render.write_to_device(&bytes, None)?;
            cursor += count;
        } else {
            let _ = event.wait_for_event(20);
        }
    }

    // Esperar a que el búfer de salida drene completamente para no cortar la cola del sonido.
    let drain_deadline = Instant::now() + Duration::from_secs(2);
    while current_gen.load(Ordering::Relaxed) == generation && Instant::now() < drain_deadline {
        if client.get_current_padding().unwrap_or(0) == 0 {
            break;
        }
        let _ = event.wait_for_event(20);
    }
    let _ = client.stop_stream();
    Ok(())
}
