use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use sound_master_ipc::prelude::*;

#[derive(Debug, Parser)]
#[command(
    name = "sound-master-ctl",
    about = "Command-line controller for sound-masterd (ideal for Hyprland/i3 keybinds, Stream Deck, and Waybar)"
)]
struct Cli {
    /// Custom Unix domain socket path
    #[arg(long)]
    socket: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum MuteMode {
    Toggle,
    On,
    Off,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Check daemon health and protocol version
    Ping,
    /// Show active profile, channels, and routed apps
    Status {
        /// Output machine-readable JSON (for Waybar / Quickshell widgets)
        #[arg(long)]
        json: bool,
    },
    /// Set channel volume in dB (absolute like '-6' or relative like '+2' / '-3')
    Volume {
        /// Channel ID or name (e.g. game, chat, media, aux, mic)
        channel: String,
        /// Target dB or relative delta (+2, -5)
        #[arg(allow_hyphen_values = true)]
        value: String,
    },
    /// Mute, unmute, or toggle a channel
    Mute {
        /// Channel ID or name (e.g. mic, game, media)
        channel: String,
        /// Action: toggle (default), on, or off
        #[arg(value_enum, default_value_t = MuteMode::Toggle)]
        mode: MuteMode,
    },
    /// Switch active profile
    Profile {
        /// Profile name
        name: String,
    },
    /// Undo last change globally
    Undo,
    /// Redo last undone change globally
    Redo,
}

fn resolve_channel<'a>(
    channels: &'a [sound_master_core::VirtualChannel],
    query: &str,
) -> Option<&'a sound_master_core::VirtualChannel> {
    channels
        .iter()
        .find(|c| c.id.0.eq_ignore_ascii_case(query) || c.name.eq_ignore_ascii_case(query))
}

fn parse_volume_target(current_db: f32, expr: &str) -> Result<f32, String> {
    let trimmed = expr.trim();
    if let Some(rest) = trimmed.strip_prefix('+') {
        let delta: f32 = rest
            .parse()
            .map_err(|_| format!("invalid volume delta '{expr}'"))?;
        Ok((current_db + delta).clamp(-60.0, 12.0))
    } else if let Some(rest) = trimmed.strip_prefix("--") {
        let delta: f32 = rest
            .parse()
            .map_err(|_| format!("invalid volume delta '{expr}'"))?;
        Ok((current_db - delta).clamp(-60.0, 12.0))
    } else if trimmed.starts_with('-') && trimmed.ends_with("rel") {
        let delta: f32 = trimmed
            .trim_end_matches("rel")
            .parse()
            .map_err(|_| format!("invalid volume delta '{expr}'"))?;
        Ok((current_db + delta).clamp(-60.0, 12.0))
    } else {
        let abs: f32 = trimmed
            .parse()
            .map_err(|_| format!("invalid volume value '{expr}'"))?;
        Ok(abs.clamp(-60.0, 12.0))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let sock = cli.socket.unwrap_or_else(default_socket_path);
    let client = SoundMasterClient::connect(&sock).await.map_err(|e| {
        format!(
            "Failed to connect to sound-masterd at {}: {e}",
            sock.display()
        )
    })?;

    match cli.command {
        Commands::Ping => {
            let (proto, ver, backend) = client.ping().await?;
            println!("pong: sound-masterd v{ver} (protocol v{proto}, backend: {backend})");
        }
        Commands::Status { json } => {
            let state = client.get_state().await?;
            if json {
                println!("{}", serde_json::to_string_pretty(&state)?);
            } else {
                println!(
                    "Sound Master [{}] — Profile: {}",
                    state.backend_name, state.active_profile
                );
                for ch in &state.channels {
                    let mute_str = if ch.muted { "MUTED" } else { "ACTIVE" };
                    println!("  {:<12} {:+5.1} dB  [{}]", ch.name, ch.volume_db, mute_str);
                }
            }
        }
        Commands::Volume { channel, value } => {
            let state = client.get_state().await?;
            let ch = resolve_channel(&state.channels, &channel)
                .ok_or_else(|| format!("channel '{channel}' not found"))?;
            let target_db = parse_volume_target(ch.volume_db, &value)?;
            client.set_channel_volume(&ch.id.0, target_db).await?;
            println!("{} volume -> {:+.1} dB", ch.name, target_db);
        }
        Commands::Mute { channel, mode } => {
            let state = client.get_state().await?;
            let ch = resolve_channel(&state.channels, &channel)
                .ok_or_else(|| format!("channel '{channel}' not found"))?;
            let next_muted = match mode {
                MuteMode::Toggle => !ch.muted,
                MuteMode::On => true,
                MuteMode::Off => false,
            };
            client.set_channel_mute(&ch.id.0, next_muted).await?;
            println!(
                "{} -> {}",
                ch.name,
                if next_muted { "MUTED" } else { "ACTIVE" }
            );
        }
        Commands::Profile { name } => {
            client.switch_profile(&name).await?;
            println!("active profile -> {name}");
        }
        Commands::Undo => {
            client.undo().await?;
            println!("undo applied");
        }
        Commands::Redo => {
            client.redo().await?;
            println!("redo applied");
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_parser_handles_absolute_and_relative() {
        assert_eq!(parse_volume_target(-6.0, "+2").unwrap(), -4.0);
        assert_eq!(parse_volume_target(-6.0, "-12").unwrap(), -12.0);
        assert_eq!(parse_volume_target(10.0, "+5").unwrap(), 12.0);
        assert_eq!(parse_volume_target(-58.0, "-5rel").unwrap(), -60.0);
    }
}
