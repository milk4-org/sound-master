//! Versioned NDJSON Unix-socket IPC protocol and typed async client SDK (`SoundMasterClient`).

pub mod client;
pub mod protocol;
pub mod transport;

pub use client::SoundMasterClient;
pub use protocol::{
    default_socket_path, ChannelMeterReading, IpcEnvelope, IpcMessage, IpcRequest, IpcResponse,
    PROTOCOL_VERSION,
};
pub use transport::{IpcClient, IpcError};

/// Convenient re-exports for building CLI tools, widgets, or alternative UIs against `sound-masterd`.
pub mod prelude {
    pub use crate::client::SoundMasterClient;
    pub use crate::protocol::{
        default_socket_path, ChannelMeterReading, IpcEnvelope, IpcMessage, IpcRequest, IpcResponse,
        PROTOCOL_VERSION,
    };
    pub use crate::transport::IpcError;
}
