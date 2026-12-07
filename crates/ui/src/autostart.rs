use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sound_master_core::AppConfig;
use tracing::{info, warn};

/// Returns `true` when running inside a Flatpak sandbox.
pub fn is_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some_and(|v| !v.is_empty())
        || Path::new("/.flatpak-info").exists()
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn systemd_service_path() -> Option<PathBuf> {
    Some(home_dir()?.join(".config/systemd/user/sound-masterd.service"))
}

fn autostart_desktop_path() -> Option<PathBuf> {
    Some(home_dir()?.join(".config/autostart/sound-master-ui.desktop"))
}

fn autostart_marker_path() -> PathBuf {
    AppConfig::default_path()
        .parent()
        .map(|p| p.join(".autostart_initialized"))
        .unwrap_or_else(|| PathBuf::from(".autostart_initialized"))
}

fn resolve_daemon_binary() -> String {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("sound-masterd");
        if sibling.exists() {
            return sibling.display().to_string();
        }
    }
    if let Some(home) = home_dir() {
        let local_bin = home.join(".local/bin/sound-masterd");
        if local_bin.exists() {
            return local_bin.display().to_string();
        }
    }
    if PathBuf::from("/usr/bin/sound-masterd").exists() {
        return "/usr/bin/sound-masterd".to_string();
    }
    "sound-masterd".to_string()
}

fn resolve_ui_binary() -> String {
    if let Ok(exe) = std::env::current_exe() {
        return exe.display().to_string();
    }
    "sound-master-ui".to_string()
}

pub fn is_daemon_autostart_enabled() -> bool {
    if is_flatpak() {
        return true;
    }
    Command::new("systemctl")
        .args(["--user", "is-enabled", "sound-masterd.service"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_daemon_autostart(enabled: bool) -> Result<(), String> {
    if is_flatpak() {
        return Ok(());
    }
    let service_path =
        systemd_service_path().ok_or_else(|| "HOME directory not set".to_string())?;

    if enabled {
        if let Some(parent) = service_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create systemd dir failed: {e}"))?;
        }
        let bin = resolve_daemon_binary();
        let unit = format!(
            "[Unit]\n\
             Description=Sound Master Background Audio Daemon\n\
             After=pipewire.service wireplumber.service\n\
             Wants=pipewire.service wireplumber.service\n\
             \n\
             [Service]\n\
             Type=simple\n\
             ExecStart={bin} --backend pipewire\n\
             Restart=on-failure\n\
             RestartSec=2\n\
             \n\
             [Install]\n\
             WantedBy=default.target\n"
        );
        fs::write(&service_path, unit).map_err(|e| format!("write service failed: {e}"))?;

        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .status();
        let status = Command::new("systemctl")
            .args(["--user", "enable", "sound-masterd.service"])
            .status()
            .map_err(|e| format!("systemctl enable failed: {e}"))?;
        if !status.success() {
            return Err("systemctl --user enable sound-masterd.service failed".to_string());
        }
        info!("enabled systemd user autostart for sound-masterd");
    } else {
        let _ = Command::new("systemctl")
            .args(["--user", "disable", "sound-masterd.service"])
            .status();
        info!("disabled systemd user autostart for sound-masterd");
    }

    Ok(())
}

/// Default-enabled autostart: configures `sound-masterd.service` once on first launch
/// unless the user has already configured or disabled it.
pub fn ensure_default_daemon_autostart() -> bool {
    if is_flatpak() {
        return true;
    }
    let marker = autostart_marker_path();
    if !marker.exists() {
        if let Some(parent) = marker.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&marker, "1");
        if !is_daemon_autostart_enabled()
            && let Err(e) = set_daemon_autostart(true)
        {
            warn!("initial auto-start setup skipped: {e}");
        }
    }
    is_daemon_autostart_enabled()
}

pub fn is_tray_autostart_enabled() -> bool {
    if is_flatpak() {
        return false;
    }
    autostart_desktop_path().is_some_and(|p| p.exists())
}

pub fn set_tray_autostart(enabled: bool) -> Result<(), String> {
    if is_flatpak() {
        return Err(
            "Autostart in Flatpak is managed by your desktop environment settings.".to_string(),
        );
    }
    let desktop_path =
        autostart_desktop_path().ok_or_else(|| "HOME directory not set".to_string())?;

    if enabled {
        if let Some(parent) = desktop_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create autostart dir failed: {e}"))?;
        }
        let ui_bin = resolve_ui_binary();
        let entry = format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Sound Master\n\
             Comment=Virtual Audio Mixer & Parametric EQ\n\
             Exec={ui_bin}\n\
             Icon=sound-master\n\
             Terminal=false\n\
             Categories=AudioVideo;Audio;Mixer;\n\
             X-GNOME-Autostart-enabled=true\n"
        );
        fs::write(&desktop_path, entry).map_err(|e| format!("write autostart file failed: {e}"))?;
    } else if desktop_path.exists() {
        fs::remove_file(&desktop_path).map_err(|e| format!("remove autostart file failed: {e}"))?;
    }
    Ok(())
}
