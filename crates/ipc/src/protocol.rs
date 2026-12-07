use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sound_master_core::{
    AppStateSnapshot, AppStreamId, AutoProfileRule, ChannelDspConfig, ChannelId, ChannelKind,
    ChannelMeter, DeviceId, EqPreset, RoutingRule,
};

pub const PROTOCOL_VERSION: u32 = 1;

pub fn default_socket_path() -> PathBuf {
    if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
        // Inside Flatpak, `$XDG_RUNTIME_DIR/app/$FLATPAK_ID` is shared across
        // sandbox instances (daemon, UI, and `flatpak run --command=sound-master-ctl`).
        if let Ok(flatpak_id) = std::env::var("FLATPAK_ID")
            && !flatpak_id.is_empty()
        {
            return PathBuf::from(runtime_dir)
                .join("app")
                .join(flatpak_id)
                .join("sound-master.sock");
        }
        PathBuf::from(runtime_dir).join("sound-master.sock")
    } else {
        PathBuf::from("/tmp/sound-master.sock")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelMeterReading {
    pub channel_id: ChannelId,
    pub meter: ChannelMeter,
}

/// Optional request envelope carrying a correlation `id` for multiplexed RPC clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcEnvelope {
    #[serde(default)]
    pub id: Option<u64>,
    pub request: IpcRequest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IpcRequest {
    Ping,
    GetState,
    Undo,
    Redo,
    SetChannelVolume {
        channel_id: ChannelId,
        volume_db: f32,
    },
    SetChannelMute {
        channel_id: ChannelId,
        muted: bool,
    },
    SetChannelTarget {
        channel_id: ChannelId,
        device_id: DeviceId,
    },
    AddChannel {
        name: String,
        kind: ChannelKind,
    },
    RemoveChannel {
        channel_id: ChannelId,
    },
    RouteApp {
        app_id: AppStreamId,
        channel_id: ChannelId,
        persist_rule: bool,
    },
    UpdateChannelDsp {
        channel_id: ChannelId,
        dsp: ChannelDspConfig,
    },
    SwitchProfile {
        name: String,
    },
    SaveProfile {
        name: String,
    },
    DeleteProfile {
        name: String,
    },
    SaveEqPreset(EqPreset),
    DeleteEqPreset {
        name: String,
    },
    AddRoutingRule(RoutingRule),
    DeleteRoutingRule {
        binary_match: String,
    },
    AddAutoProfileRule(AutoProfileRule),
    DeleteAutoProfileRule {
        binary_match: String,
    },
    SetAutoProfileEnabled(bool),
    ResetConfigDefaults,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IpcResponse {
    Pong {
        protocol_version: u32,
        daemon_version: String,
        backend_name: String,
    },
    State(Box<AppStateSnapshot>),
    Ok,
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IpcMessage {
    Response {
        #[serde(default)]
        id: Option<u64>,
        response: IpcResponse,
    },
    StateChanged(Box<AppStateSnapshot>),
    MeterFrame(Vec<ChannelMeterReading>),
}

/// Parse either an `IpcEnvelope` (`{"id": 1, "request": ...}`) or a bare `IpcRequest`.
pub fn parse_incoming_request(line: &str) -> Result<IpcEnvelope, serde_json::Error> {
    if let Ok(env) = serde_json::from_str::<IpcEnvelope>(line) {
        return Ok(env);
    }
    let request = serde_json::from_str::<IpcRequest>(line)?;
    Ok(IpcEnvelope { id: None, request })
}
