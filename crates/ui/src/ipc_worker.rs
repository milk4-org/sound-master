use std::time::Duration;

use sound_master_core::{export_autoeq_txt, parse_autoeq_txt, EqPreset};
use sound_master_ipc::{default_socket_path, IpcClient, IpcMessage, IpcRequest};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

use crate::message::Message;
use crate::tray::{spawn_tray, sync_tray, TrayAction};

pub fn ipc_worker() -> impl iced::futures::Stream<Item = Message> {
    iced::stream::channel(
        64,
        |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
            use iced::futures::SinkExt;

            let (tray_tx, mut tray_rx) = mpsc::unbounded_channel::<TrayAction>();
            let tray_handle = spawn_tray(tray_tx).await;

            let sock_path = default_socket_path();
            loop {
                match IpcClient::connect(&sock_path).await {
                    Ok(client) => {
                        let (mut reader, mut writer) = client.into_split();
                        let (req_tx, mut req_rx) = mpsc::unbounded_channel::<IpcRequest>();
                        let _ = output.send(Message::IpcConnected(req_tx)).await;

                        let mut line = String::new();
                        loop {
                            line.clear();
                            tokio::select! {
                                Some(req) = req_rx.recv() => {
                                    if let Ok(mut s) = serde_json::to_string(&req) {
                                        s.push('\n');
                                        if writer.write_all(s.as_bytes()).await.is_err()
                                            || writer.flush().await.is_err()
                                        {
                                            break;
                                        }
                                    }
                                }
                                Some(tray_act) = tray_rx.recv() => {
                                    match tray_act {
                                        TrayAction::Ipc(req) => {
                                            if let Ok(mut s) = serde_json::to_string(&req) {
                                                s.push('\n');
                                                let _ = writer.write_all(s.as_bytes()).await;
                                                let _ = writer.flush().await;
                                            }
                                        }
                                        TrayAction::QuitUi => {
                                            std::process::exit(0);
                                        }
                                    }
                                }
                                read_res = reader.read_line(&mut line) => {
                                    match read_res {
                                        Ok(0) => break,
                                        Ok(_) => {
                                            if let Ok(msg) = serde_json::from_str::<IpcMessage>(&line) {
                                                if let Some(ref handle) = tray_handle {
                                                    match &msg {
                                                        IpcMessage::Response {
                                                            response: sound_master_ipc::IpcResponse::State(snap),
                                                            ..
                                                        }
                                                        | IpcMessage::StateChanged(snap) => {
                                                            sync_tray(handle, snap).await;
                                                        }
                                                        _ => {}
                                                    }
                                                }
                                                let _ = output.send(Message::IpcIncoming(msg)).await;
                                            }
                                        }
                                        Err(_) => break,
                                    }
                                }
                            }
                        }
                        let _ = output
                            .send(Message::IpcDisconnected("socket closed".to_string()))
                            .await;
                    }
                    Err(e) => {
                        let _ = output.send(Message::IpcDisconnected(e.to_string())).await;
                    }
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        },
    )
}

pub async fn import_preset_dialog() -> Result<EqPreset, String> {
    let handle = rfd::AsyncFileDialog::new()
        .set_title("Import EQ Preset (AutoEQ .txt or Sound Master .json)")
        .add_filter("EQ Presets", &["txt", "json"])
        .pick_file()
        .await;

    let Some(file) = handle else {
        return Err(String::new());
    };

    let filename = file.file_name();
    let stem = filename
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(&filename)
        .to_string();

    let bytes = file.read().await;
    let content = String::from_utf8(bytes)
        .map_err(|_| "Selected file is not valid UTF-8 text.".to_string())?;

    if filename.ends_with(".json") {
        serde_json::from_str::<EqPreset>(&content)
            .map_err(|e| format!("Invalid JSON preset: {e}"))
    } else {
        parse_autoeq_txt(&content, stem).map_err(|e| e.to_string())
    }
}

pub async fn export_preset_dialog(preset: EqPreset) -> Result<String, String> {
    let suggested = format!(
        "{}.txt",
        preset
            .name
            .to_lowercase()
            .replace(|c: char| !c.is_ascii_alphanumeric(), "_")
    );
    let handle = rfd::AsyncFileDialog::new()
        .set_title("Export EQ Preset")
        .set_file_name(&suggested)
        .add_filter("AutoEQ / Equalizer APO (.txt)", &["txt"])
        .add_filter("Sound Master JSON (.json)", &["json"])
        .save_file()
        .await;

    let Some(file) = handle else {
        return Err(String::new());
    };

    let filename = file.file_name();
    let payload = if filename.ends_with(".json") {
        serde_json::to_string_pretty(&preset).map_err(|e| format!("Serialize error: {e}"))?
    } else {
        export_autoeq_txt(&preset)
    };

    file.write(payload.as_bytes())
        .await
        .map_err(|e| format!("Failed to write file: {e}"))?;

    Ok(filename)
}
