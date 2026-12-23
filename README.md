# 🎥 OBS Micro

[English](#-english) | [Español](#-español)

---

## 🇬🇧 English

**OBS Micro** is an ultra-lightweight, **100% offline** screen recorder and clipper written in **Rust**, featuring a native **egui/eframe** interface inspired by **OBS Studio**. It is built for minimal CPU and RAM usage while offering OBS-style per-application audio tracks, application exclusions, GPU scaling, and instant clipping with a pleasant, customizable confirmation sound.

### ✨ Key Features

#### 🎙️ Per-Application Audio Tracks & Exclusions (OBS Style)
* **Up to 6 independent MP4 audio tracks (`P1–P6`)**: add individual programs (e.g., game, browser, voice chat) as separate audio sources with custom labels, volume sliders, mute toggles, and per-track routing.
* **1-click Auto-split tracks**: places the full mix on **Track 1** (default for standard media players) and each isolated source on **Tracks 2–6** with named `hdlr` tracks visible in editors like **DaVinci Resolve**, **Premiere Pro**, and **CapCut**.
* **Application audio exclusion**: exclude one or more apps (including background/tray apps) from Desktop Audio, or switch to recording only explicitly added app sources.
* **On-demand RNNoise suppression**: optional microphone noise suppression that automatically skips processing when the mic is neither recorded nor metered.

#### ⚡ Minimal Resource Usage & 100% Offline
* **Hardware-accelerated H.264/AAC encoding**: uses Windows Media Foundation (**NVIDIA NVENC**, **Intel Quick Sync**, **AMD AMF**) with automatic software fallback.
* **0% idle capture**: disabling the preview (*Preview: OFF (save)* or *Preview FPS = 0*) releases the DXGI/WGC capture session completely while idle.
* **100% offline by design**: no update checker, no background network activity, and zero bundled HTTP/TLS/crypto libraries (`bcrypt.dll` removed).
* **Single self-contained executable (`obs-micro.exe`)**: no installer or external runtimes required.

#### 📐 GPU Image & Resolution Scaling
* **Output resolutions**: `Native`, `2160p`, `1440p`, `1080p`, `900p`, `720p`, `480p`, or custom (`Width × Height`).
* **Scaling modes**: `Fit`, `Stretch`, and `Fill`.
* **D3D11 shader filters**: `Bilinear` (lowest cost), `Area`, `Bicubic`, and `Lanczos`.

#### 🎞️ Replay Buffer (Clipping) & Saved Clip Sound
* **Configurable clip length (`5–600 s`)**: shows live estimated RAM usage based on resolution, FPS, quality, and active audio tracks.
* **Auto-start replay buffer**: optional automatic start on launch.
* **Pleasant, configurable clip sound**: plays a soft, non-intrusive chime when saving a clip (default volume **35%**), with:
  * **4 built-in presets** synthesized in pure Rust: `Soft chime`, `Soft droplet`, `Warm pop`, and `Crystal chord`.
  * **Custom `.wav` support**: PCM 8/16/24/32-bit, IEEE Float 32-bit, or extensible (up to 5 s, auto-resampled to 48 kHz with smooth fade-out).
  * Live **Test** button and volume slider (`5%–100%`).

#### 🛠️ Startup, Languages & Reliability
* **Start with Windows**: optional `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` entry with `--startup`; paired with *Minimize to the system tray*, it launches quietly in the background.
* **Languages**: **English (default)** and **Spanish** selectable in *Settings › General*.
* **Portable mode**: place or export a `settings.json` file next to `obs-micro.exe` to store configuration locally instead of `%APPDATA%\obs-micro`.
* **Crash recovery**: automatically repairs fragmented recordings interrupted by an unexpected shutdown or power cut.

### 🏗️ Architecture

* **Native UI (`eframe` + `egui`)**: lightweight OBS-style dark interface (preview, Sources, Audio Mixer, Controls, status bar, and Settings modal) with system tray support (`tray-icon`) and global hotkeys (`global-hotkey`).
* **Screen & Window Capture (`src/win/duplication.rs`, `src/win/capture.rs`)**: DXGI Desktop Duplication and Windows Graphics Capture (WGC) driven on dedicated threads with zero-copy preview throttling.
* **D3D11 GPU Scaler (`src/win/scaler.rs`)**: precompiled HLSL/DXBC pixel shaders for `Bilinear`, `Area`, `Bicubic`, and `Lanczos` with `Fit`/`Stretch`/`Fill` geometry.
* **Encoding & Muxing (`src/win/mf.rs`, `src/fmp4.rs`, `src/mp4.rs`)**: Media Foundation H.264/AAC encoding into crash-safe fragmented MP4 / standard MP4 with named audio tracks (`hdlr`).
* **Audio Engine (`src/audio.rs`, `src/win/audio.rs`, `src/sound.rs`)**:
  * Per-process WASAPI loopback capture, multi-app exclusion mixing with reusable buffers, and routed 6-track mixing (`Mixer::start_routed`).
  * Pure-Rust audio synthesizer and WAV decoder rendered directly through `wasapi::AudioRenderClient`.

### ⌨️ Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `Ctrl+Alt+R` | Start / Stop Recording |
| `Ctrl+Alt+P` | Pause / Resume Recording |

*(All actions — Recording, Pause, Replay Buffer, Save Replay, Screenshot, Mute Mic, and Push-to-Talk — support custom primary and secondary hotkeys in **Settings › Hotkeys**.)*

### 🚀 Build & Run

#### Requirements (Windows)
* **Windows 10** (version 2004 or later) or **Windows 11**.
* **Media Feature Pack** (only on Windows **N / KN** editions).
* Rust toolchain: `x86_64-pc-windows-gnu` (edition `2024`, Rust `1.95+`).

#### Build and run in Release mode

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\mingw-tools;$env:PATH"
cargo build --release
.\target\release\obs-micro.exe
```

> **Note:** To use **portable mode**, create an empty `settings.json` next to `obs-micro.exe` (or use **File › Export settings...**).

### 🧪 Testing

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\mingw-tools;$env:PATH"

# Unit tests (config, audio routing, WAV/sound synthesis, GPU scaler, UI layout, MP4 muxer)
cargo test -- --test-threads=1

# Real hardware self-test (no UI): 1080p, Bicubic scaler, Replay Buffer & multi-track MP4
.\target\release\obs-micro.exe --selftest 3 selftest_1080p.mp4 1080 bicubic replay tracks
```

### 📄 License & Bug Reports

* **License**: [MIT License](LICENSE) — Copyright (c) 2026 **Dossow** (Original work Copyright (c) 2026 Darkk).
* **Bug reports**: open an issue at [github.com/Dossow/obs-micro/issues](https://github.com/Dossow/obs-micro/issues) or click **Report a bug** in **Settings**.

---

## 🇪🇸 Español

**OBS Micro** es un grabador de pantalla y clipeador ultraligero, **100% desconectado (offline)**, escrito en **Rust**, con una interfaz nativa basada en **egui/eframe** inspirada en **OBS Studio**. Está diseñado para consumir el mínimo de CPU y RAM, ofreciendo separación de pistas de audio por programa estilo OBS, exclusión de aplicaciones, escalado en GPU y clipeo instantáneo con un sonido suave y personalizable.

### ✨ Características Principales

#### 🎙️ Pistas de Audio por Programa y Exclusiones (Estilo OBS)
* **Hasta 6 pistas de audio independientes en MP4 (`P1–P6`)**: añade programas individuales (por ejemplo: juego, navegador, chat de voz) como fuentes de audio separadas con nombre personalizado, volumen, silencio y enrutamiento por pista.
* **Auto-separar pistas en 1 clic**: coloca la mezcla general en la **Pista 1** (predeterminada para reproductores estándar) y cada fuente aislada en las **Pistas 2–6** con su nombre `hdlr` visible en editores como **DaVinci Resolve**, **Premiere Pro** y **CapCut**.
* **Exclusión de aplicaciones**: excluye uno o varios programas (incluyendo apps en segundo plano o bandeja) del Audio del escritorio, o graba únicamente las fuentes añadidas.
* **Supresión de ruido RNNoise bajo demanda**: opción de reducción de ruido del micrófono que omite automáticamente el procesamiento cuando la pista no se graba ni tiene el medidor visible.

#### ⚡ Consumo Mínimo y Modo 100% Offline
* **Codificación H.264/AAC acelerada por hardware**: usa Windows Media Foundation (**NVIDIA NVENC**, **Intel Quick Sync**, **AMD AMF**) con respaldo automático por software.
* **0% de captura en reposo**: al apagar la vista previa (*Vista previa: OFF (ahorro)* o *FPS de vista previa = 0*), se libera por completo la sesión de captura DXGI/WGC mientras no grabas.
* **100% offline por diseño**: sin buscador de actualizaciones, sin tráfico de red en segundo plano y sin bibliotecas HTTP/TLS/criptográficas (`bcrypt.dll` eliminada).
* **Un único ejecutable autocontenido (`obs-micro.exe`)**: no requiere instalador ni librerías externas.

#### 📐 Escalado de Imagen y Resolución en GPU
* **Resoluciones de salida**: `Nativa`, `2160p`, `1440p`, `1080p`, `900p`, `720p`, `480p` o personalizada (`Ancho × Alto`).
* **Modos de escalado**: `Ajustar`, `Estirar` y `Rellenar`.
* **Filtros en shaders D3D11**: `Bilineal` (mínimo consumo), `Área`, `Bicúbico` y `Lanczos`.

#### 🎞️ Búfer de Repetición (Clips) y Sonido de Confirmación
* **Duración configurable (`5–600 s`)**: muestra la RAM estimada en vivo según la resolución, FPS, calidad y pistas activas.
* **Inicio automático del búfer**: opción para arrancar el búfer de repetición al abrir la aplicación.
* **Sonido agradable y configurable al guardar clips**: reproduce un tono suave y discreto (volumen predeterminado **35%**), con:
  * **4 sonidos preconfigurados** sintetizados en Rust puro: `Campanilla suave`, `Gota suave`, `Pop cálido` y `Acorde cristalino`.
  * **Soporte `.wav` personalizado**: PCM 8/16/24/32 bits, IEEE Float 32 bits o extensible (máximo 5 s, remuestreado automático a 48 kHz con *fade-out* suave).
  * Botón **Probar** en vivo y deslizador de volumen (`5%–100%`).

#### 🛠️ Inicio Automático, Idiomas y Fiabilidad
* **Iniciar con Windows**: registro opcional en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` con la bandera `--startup`; junto con *Minimizar a la bandeja del sistema*, arranca discretamente en segundo plano.
* **Idiomas**: **Inglés (predeterminado)** y **Español**, seleccionables en *Ajustes › General*.
* **Modo portable**: crea o exporta un archivo `settings.json` junto a `obs-micro.exe` para guardar la configuración en la misma carpeta en lugar de `%APPDATA%\obs-micro`.
* **Recuperación ante fallos**: repara automáticamente grabaciones fragmentadas interrumpidas por un cierre inesperado o corte de energía.

### 🏗️ Arquitectura

* **Interfaz nativa (`eframe` + `egui`)**: diseño oscuro ligero estilo OBS (vista previa, Fuentes, Mezclador de audio, Controles, barra de estado y modal de Ajustes) con bandeja del sistema (`tray-icon`) y atajos globales (`global-hotkey`).
* **Captura de pantalla y ventana (`src/win/duplication.rs`, `src/win/capture.rs`)**: DXGI Desktop Duplication y Windows Graphics Capture (WGC) en hilos dedicados con control de frecuencia para la vista previa.
* **Escalador GPU D3D11 (`src/win/scaler.rs`)**: shaders HLSL/DXBC precompilados para `Bilineal`, `Área`, `Bicúbico` y `Lanczos` con geometría `Ajustar`/`Estirar`/`Rellenar`.
* **Codificación y empaquetado (`src/win/mf.rs`, `src/fmp4.rs`, `src/mp4.rs`)**: codificación H.264/AAC con Media Foundation hacia fMP4 resistente a fallos / MP4 estándar con pistas nombradas (`hdlr`).
* **Motor de audio (`src/audio.rs`, `src/win/audio.rs`, `src/sound.rs`)**:
  * Captura loopback WASAPI por proceso, mezcla de exclusión múltiple con búferes reutilizables y enrutamiento de 6 pistas (`Mixer::start_routed`).
  * Sintetizador de tonos y decodificador WAV en Rust puro reproducidos directamente vía `wasapi::AudioRenderClient`.

### ⌨️ Atajos de Teclado

| Tecla | Acción |
| --- | --- |
| `Ctrl+Alt+R` | Iniciar / Detener Grabación |
| `Ctrl+Alt+P` | Pausar / Reanudar Grabación |

*(Todas las acciones — Grabación, Pausa, Búfer de repetición, Guardar clip, Captura de pantalla, Silenciar micrófono y Pulsar para hablar — permiten atajos primarios y secundarios en **Ajustes › Atajos**.)*

### 🚀 Compilación y Ejecución

#### Requisitos (Windows)
* **Windows 10** (versión 2004 o posterior) o **Windows 11**.
* **Media Feature Pack** (solo en ediciones **N / KN** de Windows).
* Toolchain de Rust: `x86_64-pc-windows-gnu` (edición `2024`, Rust `1.95+`).

#### Compilar y ejecutar en modo Release

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\mingw-tools;$env:PATH"
cargo build --release
.\target\release\obs-micro.exe
```

> **Nota:** Para activar el **modo portable**, crea un archivo `settings.json` vacío junto a `obs-micro.exe` (o usa **Archivo › Exportar ajustes...**).

### 🧪 Pruebas

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\mingw-tools;$env:PATH"

# Tests unitarios (configuración, enrutamiento de audio, síntesis WAV/sonido, escalador GPU, UI y MP4)
cargo test -- --test-threads=1

# Prueba real en hardware (sin UI): 1080p, escalador Bicúbico, búfer de repetición y multipista
.\target\release\obs-micro.exe --selftest 3 selftest_1080p.mp4 1080 bicubic replay tracks
```

### 📄 Licencia y Reporte de Errores

* **Licencia**: [Licencia MIT](LICENSE) — Copyright (c) 2026 **Dossow** (Obra original Copyright (c) 2026 Darkk).
* **Reportar errores**: abre un *issue* en [github.com/Dossow/obs-micro/issues](https://github.com/Dossow/obs-micro/issues) o pulsa **Reportar un error** dentro de **Ajustes**.
