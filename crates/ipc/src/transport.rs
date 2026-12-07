use std::path::Path;

use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;

use crate::protocol::{IpcMessage, IpcRequest};

#[derive(Debug, Error)]
pub enum IpcError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("remote daemon error: {0}")]
    Remote(String),
    #[error("unexpected IPC response variant")]
    UnexpectedResponse,
    #[error("connection closed")]
    Closed,
}

pub struct IpcClient {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
}

impl IpcClient {
    pub async fn connect(path: &Path) -> Result<Self, IpcError> {
        let stream = UnixStream::connect(path).await?;
        let (read_half, write_half) = stream.into_split();
        Ok(Self {
            reader: BufReader::new(read_half),
            writer: write_half,
        })
    }

    pub async fn send_request(&mut self, req: &IpcRequest) -> Result<(), IpcError> {
        let mut line = serde_json::to_string(req)?;
        line.push('\n');
        self.writer.write_all(line.as_bytes()).await?;
        self.writer.flush().await?;
        Ok(())
    }

    pub async fn read_message(&mut self) -> Result<IpcMessage, IpcError> {
        let mut line = String::new();
        let n = self.reader.read_line(&mut line).await?;
        if n == 0 {
            return Err(IpcError::Closed);
        }
        Ok(serde_json::from_str(&line)?)
    }

    pub fn into_split(self) -> (BufReader<OwnedReadHalf>, OwnedWriteHalf) {
        (self.reader, self.writer)
    }
}

pub async fn write_json_line<T: serde::Serialize>(
    writer: &mut OwnedWriteHalf,
    value: &T,
) -> Result<(), IpcError> {
    let mut line = serde_json::to_string(value)?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;
    writer.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::IpcResponse;
    use tokio::net::UnixListener;

    #[tokio::test]
    async fn unix_socket_ndjson_roundtrip() {
        let sock_path = std::env::temp_dir().join(format!(
            "sound-master-test-{}.sock",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&sock_path);

        let listener = UnixListener::bind(&sock_path).expect("bind");
        let server_task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accept");
            let (r, mut w) = stream.into_split();
            let mut reader = BufReader::new(r);
            let mut line = String::new();
            reader.read_line(&mut line).await.expect("read");
            let req: IpcRequest = serde_json::from_str(&line).expect("parse req");
            assert!(matches!(req, IpcRequest::GetState));
            write_json_line(
                &mut w,
                &IpcMessage::Response {
                    id: None,
                    response: IpcResponse::Ok,
                },
            )
            .await
            .expect("write");
        });

        let mut client = IpcClient::connect(&sock_path).await.expect("connect");
        client
            .send_request(&IpcRequest::GetState)
            .await
            .expect("send");
        let msg = client.read_message().await.expect("read msg");
        assert!(matches!(
            msg,
            IpcMessage::Response {
                response: IpcResponse::Ok,
                ..
            }
        ));

        server_task.await.expect("server join");
        let _ = std::fs::remove_file(&sock_path);
    }
}
