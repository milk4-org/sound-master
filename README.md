<div align="center">
  <img src="packaging/icons/sound-master.svg" alt="Sound Master Logo" width="88" height="88" />
  <h1>Sound Master</h1>
  <p>
    <strong>Virtual audio mixer, parametric EQ, and AI noise cancellation for Linux.</strong>
  </p>
  <p>
    <a href="#installation">Installation</a> ·
    <a href="#features">Features</a> ·
    <a href="#cli">CLI</a> ·
    <a href="#developer-sdk">Developer SDK</a>
  </p>
</div>

<p align="center">
  <img src="docs/screenshot.png" alt="Sound Master UI" width="900" />
</p>

## Features

* **Virtual Channels:** Route apps to Game, Chat, Media, Aux, Mic, or custom channels with live VU meters.
* **10-Band Parametric EQ:** Interactive curve editor, live FFT spectrum, and Auto Pre-Amp.
* **Presets & AutoEQ:** Built-in playback and voice presets with AutoEQ / Equalizer APO import & export.
* **AI Noise Cancellation:** Real-time DeepFilterNet3 denoiser, Noise Gate, Compressor, and Mic Monitor (Sidetone).
* **Profiles & Workflow:** Per-app automatic profile switching, global Undo/Redo, and system tray integration.

---

## Installation

### Quick Install
Installs the latest release (`.deb`, `.tar.gz`, `.flatpak`, and AUR `PKGBUILD` are also available on [Releases](https://github.com/milk4-org/sound-master/releases)):
```bash
curl -fsSL https://raw.githubusercontent.com/milk4-org/sound-master/main/packaging/install-release.sh | bash
```

### Flatpak
Download `sound-master-x86_64.flatpak` from [Releases](https://github.com/milk4-org/sound-master/releases) and install:
```bash
flatpak install --user sound-master-x86_64.flatpak
flatpak run io.github.milk4_org.sound_master
```
The Flatpak exports its app/tray icons (`io.github.milk4_org.sound_master`) and desktop launcher automatically, and starts the audio daemon inside the sandbox. To use the CLI:
```bash
flatpak run --command=sound-master-ctl io.github.milk4_org.sound_master status
```

### Build from Source
Requires Rust, `libpipewire-0.3`, and `clang`:
```bash
git clone https://github.com/milk4-org/sound-master.git
cd sound-master
./packaging/install.sh
```

---

## CLI

Control `sound-masterd` from keybinds, scripts, or status bars using `sound-master-ctl`:

```bash
sound-master-ctl status --json     # JSON state for Waybar / Quickshell
sound-master-ctl mute mic toggle   # Toggle mic mute
sound-master-ctl volume media -3   # Set Media to -3 dB
sound-master-ctl volume game +2    # Raise Game by +2 dB
sound-master-ctl profile "FPS"     # Switch profile
sound-master-ctl undo              # Undo last action
```

Hyprland keybind example:
```ini
bind = , XF86AudioMicMute, exec, sound-master-ctl mute mic toggle
```

---

## Developer SDK

Control the daemon from Rust via `sound-master-ipc`:

```rust
use sound_master_ipc::prelude::*;

#[tokio::main]
async fn main() -> Result<(), IpcError> {
    let client = SoundMasterClient::connect_default().await?;
    client.set_channel_volume("media", -4.5).await?;
    client.set_channel_mute("mic", true).await?;
    client.undo().await?;
    Ok(())
}
```

## Supported Backends

* **PipeWire** — Supported
* **PulseAudio** — Planned

## Built With

* [iced](https://iced.rs/) — Native Rust UI
* [DeepFilterNet3](https://github.com/Rikorose/DeepFilterNet) (`dfn3_rs`) — Real-time AI noise cancellation
* [realfft](https://crates.io/crates/realfft) & [ringbuf](https://crates.io/crates/ringbuf) — Live FFT spectrum & lock-free audio buffers
* [tokio](https://tokio.rs/) & [ksni](https://crates.io/crates/ksni) — Async IPC daemon & system tray

## License

MIT

---

<div align="center">
  <a href="https://milk4.org">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="docs/milk4-dark.svg" />
      <source media="(prefers-color-scheme: light)" srcset="docs/milk4-light.svg" />
      <img src="docs/milk4-dark.svg" alt="milk4.org" width="136" />
    </picture>
  </a>
</div>
