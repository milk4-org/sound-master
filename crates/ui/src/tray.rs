use ksni::menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{Handle, MenuItem, Tray, TrayMethods};
use sound_master_core::{AppStateSnapshot, ChannelId};
use sound_master_ipc::IpcRequest;
use tokio::sync::mpsc;

pub enum TrayAction {
    Ipc(IpcRequest),
    QuitUi,
}

pub struct SoundMasterTray {
    pub mic_muted: bool,
    pub active_profile: String,
    pub profiles: Vec<String>,
    pub tx: mpsc::UnboundedSender<TrayAction>,
}

impl Tray for SoundMasterTray {
    fn id(&self) -> String {
        "io.github.milk4_org.sound_master".to_string()
    }

    fn title(&self) -> String {
        if self.mic_muted {
            "Sound Master (Mic Muted)".to_string()
        } else {
            format!("Sound Master — {}", self.active_profile)
        }
    }

    fn icon_name(&self) -> String {
        // Flatpak only exports icons prefixed with `$FLATPAK_ID` to the host desktop.
        if let Ok(flatpak_id) = std::env::var("FLATPAK_ID")
            && !flatpak_id.is_empty()
        {
            return if self.mic_muted {
                format!("{flatpak_id}-muted")
            } else {
                flatpak_id
            };
        }

        if self.mic_muted {
            "sound-master-muted".to_string()
        } else {
            "sound-master".to_string()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let selected_idx = self
            .profiles
            .iter()
            .position(|p| p == &self.active_profile)
            .unwrap_or(0);

        let profile_options: Vec<RadioItem> = self
            .profiles
            .iter()
            .map(|name| RadioItem {
                label: name.clone(),
                ..Default::default()
            })
            .collect();

        vec![
            CheckmarkItem {
                label: "Mute Microphone".to_string(),
                checked: self.mic_muted,
                activate: Box::new(|this: &mut Self| {
                    let next = !this.mic_muted;
                    this.mic_muted = next;
                    let _ = this.tx.send(TrayAction::Ipc(IpcRequest::SetChannelMute {
                        channel_id: ChannelId::new("mic"),
                        muted: next,
                    }));
                }),
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: format!("Profile: {}", self.active_profile),
                submenu: vec![RadioGroup {
                    selected: selected_idx,
                    select: Box::new(|this: &mut Self, idx| {
                        if let Some(name) = this.profiles.get(idx).cloned() {
                            this.active_profile = name.clone();
                            let _ = this
                                .tx
                                .send(TrayAction::Ipc(IpcRequest::SwitchProfile { name }));
                        }
                    }),
                    options: profile_options,
                }
                .into()],
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit Sound Master UI".to_string(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayAction::QuitUi);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub async fn spawn_tray(tx: mpsc::UnboundedSender<TrayAction>) -> Option<Handle<SoundMasterTray>> {
    let tray = SoundMasterTray {
        mic_muted: false,
        active_profile: "Default".to_string(),
        profiles: vec!["Default".to_string()],
        tx,
    };
    tray.spawn().await.ok()
}

pub async fn sync_tray(handle: &Handle<SoundMasterTray>, snap: &AppStateSnapshot) {
    let mic_muted = snap
        .channels
        .iter()
        .find(|c| c.kind.is_input())
        .is_some_and(|c| c.muted);
    let active_profile = snap.active_profile.clone();
    let profiles = snap.profile_names.clone();

    let _ = handle
        .update(move |tray| {
            tray.mic_muted = mic_muted;
            tray.active_profile = active_profile;
            tray.profiles = profiles;
        })
        .await;
}
