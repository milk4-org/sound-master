use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use sound_master_core::{
    built_in_presets, AppConfig, AppStateSnapshot, AppStreamId, AudioApp, AudioBackend,
    AudioDevice, AutoProfileRule, BackendEvent, ChannelDspConfig, ChannelId, DeviceDirection,
    RoutingRule, UndoHistory, VirtualChannel,
};
use sound_master_ipc::{IpcRequest, IpcResponse, PROTOCOL_VERSION};
use tracing::{info, warn};
use uuid::Uuid;

#[derive(Debug, Clone)]
struct UndoableSnapshot {
    config: AppConfig,
    app_assignments: HashMap<AppStreamId, Option<ChannelId>>,
}

pub struct DaemonState {
    backend: Arc<dyn AudioBackend>,
    config: AppConfig,
    devices: Vec<AudioDevice>,
    apps: Vec<AudioApp>,
    history: UndoHistory<UndoableSnapshot>,
    config_dirty: bool,
    manual_base_profile: Option<String>,
    active_auto_triggers: Vec<(AppStreamId, String)>,
    auto_profile_manual_override: bool,
}

impl DaemonState {
    pub async fn initialize(
        backend: Arc<dyn AudioBackend>,
        config: AppConfig,
    ) -> sound_master_core::Result<Self> {
        let devices = backend.list_devices().await?;
        let apps = backend.list_apps().await?;

        if let Some(profile) = config.active_profile() {
            for ch in &profile.channels {
                if let Err(e) = backend.create_virtual_channel(ch).await {
                    warn!("failed to create virtual channel '{}': {e}", ch.name);
                }
            }
        }

        let mut this = Self {
            backend,
            config,
            devices,
            apps,
            history: UndoHistory::new(64),
            config_dirty: false,
            manual_base_profile: None,
            active_auto_triggers: Vec::new(),
            auto_profile_manual_override: false,
        };

        this.assign_default_devices_to_unassigned_channels().await;
        this.apply_routing_rules_to_existing_apps().await;
        Ok(this)
    }

    async fn assign_default_devices_to_unassigned_channels(&mut self) {
        let default_out = self
            .devices
            .iter()
            .find(|d| d.direction == DeviceDirection::Output && d.is_default)
            .or_else(|| {
                self.devices
                    .iter()
                    .find(|d| d.direction == DeviceDirection::Output)
            })
            .map(|d| d.id.clone());

        let default_in = self
            .devices
            .iter()
            .find(|d| d.direction == DeviceDirection::Input && d.is_default)
            .or_else(|| {
                self.devices
                    .iter()
                    .find(|d| d.direction == DeviceDirection::Input)
            })
            .map(|d| d.id.clone());

        let mut to_bind = Vec::new();
        if let Some(profile) = self.config.active_profile_mut() {
            for ch in &mut profile.channels {
                let target_missing = ch
                    .target_device
                    .as_ref()
                    .is_none_or(|id| !self.devices.iter().any(|d| &d.id == id));
                if !target_missing {
                    continue;
                }
                let chosen = if ch.kind.is_input() {
                    default_in.clone()
                } else {
                    default_out.clone()
                };
                if let Some(dev_id) = chosen {
                    ch.target_device = Some(dev_id.clone());
                    to_bind.push((ch.id.clone(), dev_id));
                }
            }
        }

        if !to_bind.is_empty() {
            for (ch_id, dev_id) in to_bind {
                let _ = self.backend.set_channel_target(&ch_id, &dev_id).await;
            }
            self.config_dirty = true;
        }
    }

    pub fn take_dirty_config(&mut self) -> Option<AppConfig> {
        if self.config_dirty {
            self.config_dirty = false;
            Some(self.config.clone())
        } else {
            None
        }
    }

    pub fn config_clone(&self) -> AppConfig {
        self.config.clone()
    }

    fn capture_undo_state(&self) -> UndoableSnapshot {
        UndoableSnapshot {
            config: self.config.clone(),
            app_assignments: self
                .apps
                .iter()
                .map(|a| (a.id.clone(), a.assigned_channel.clone()))
                .collect(),
        }
    }

    fn record_undo(&mut self, label: impl Into<String>, coalesce_key: Option<String>) {
        let snap = self.capture_undo_state();
        self.history.push(label, coalesce_key, snap);
    }

    fn find_channel_mut(&mut self, id: &ChannelId) -> Option<&mut VirtualChannel> {
        self.config
            .active_profile_mut()?
            .channels
            .iter_mut()
            .find(|c| &c.id == id)
    }

    fn channel_name(&self, id: &ChannelId) -> String {
        self.config
            .active_profile()
            .and_then(|p| p.channels.iter().find(|c| &c.id == id))
            .map(|c| c.name.clone())
            .unwrap_or_else(|| id.0.clone())
    }

    async fn apply_routing_rules_to_existing_apps(&mut self) {
        let Some(profile) = self.config.active_profile().cloned() else {
            return;
        };
        for app in &self.apps {
            if app.assigned_channel.is_some() {
                continue;
            }
            if let Some(rule) = profile.routing_rules.iter().find(|r| r.matches(app)) {
                let _ = self.backend.route_app(&app.id, &rule.channel_id).await;
            }
        }
    }

    /// Reconcile PipeWire/Mock backend state to match a restored `UndoableSnapshot`.
    async fn restore_snapshot(&mut self, target: UndoableSnapshot) {
        let prev_channels: Vec<VirtualChannel> = self
            .config
            .active_profile()
            .map(|p| p.channels.clone())
            .unwrap_or_default();
        let prev_ids: HashSet<ChannelId> = prev_channels.iter().map(|c| c.id.clone()).collect();

        let next_channels: Vec<VirtualChannel> = target
            .config
            .active_profile()
            .map(|p| p.channels.clone())
            .unwrap_or_default();
        let next_ids: HashSet<ChannelId> = next_channels.iter().map(|c| c.id.clone()).collect();

        // 1. Remove channels that did not exist in target snapshot.
        for id in prev_ids.difference(&next_ids) {
            let _ = self.backend.remove_virtual_channel(id).await;
        }

        // 2. Create missing channels, or update volume/mute/target/DSP on existing ones.
        for ch in &next_channels {
            if !prev_ids.contains(&ch.id) {
                let _ = self.backend.create_virtual_channel(ch).await;
            } else {
                let _ = self.backend.set_channel_volume(&ch.id, ch.volume_db).await;
                let _ = self.backend.set_channel_mute(&ch.id, ch.muted).await;
                let _ = self.backend.update_channel_dsp(&ch.id, &ch.dsp).await;
                if let Some(dev) = &ch.target_device {
                    let _ = self.backend.set_channel_target(&ch.id, dev).await;
                }
            }
        }

        // 3. Re-route live apps whose channel assignment changed.
        for app in &mut self.apps {
            if let Some(target_ch) = target.app_assignments.get(&app.id)
                && &app.assigned_channel != target_ch
            {
                if let Some(ch_id) = target_ch {
                    let _ = self.backend.route_app(&app.id, ch_id).await;
                }
                app.assigned_channel = target_ch.clone();
            }
        }

        self.config = target.config;
        self.config_dirty = true;
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        let active = self.config.active_profile();
        let mut eq_presets = built_in_presets();
        for user_preset in &self.config.eq_presets {
            eq_presets.retain(|p| p.name != user_preset.name);
            eq_presets.push(user_preset.clone());
        }
        AppStateSnapshot {
            backend_name: self.backend.name().to_string(),
            active_profile: self.config.active_profile.clone(),
            profile_names: self.config.profiles.iter().map(|p| p.name.clone()).collect(),
            devices: self.devices.clone(),
            channels: active.map(|p| p.channels.clone()).unwrap_or_default(),
            apps: self.apps.clone(),
            routing_rules: active.map(|p| p.routing_rules.clone()).unwrap_or_default(),
            eq_presets,
            auto_profile_enabled: self.config.auto_profile_enabled,
            auto_profile_rules: self.config.auto_profile_rules.clone(),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            undo_label: self.history.undo_label().map(str::to_string),
            redo_label: self.history.redo_label().map(str::to_string),
        }
    }

    pub async fn handle_backend_event(&mut self, event: BackendEvent) -> Option<AppStateSnapshot> {
        match event {
            BackendEvent::DeviceAdded(dev) => {
                if !self.devices.iter().any(|d| d.id == dev.id) {
                    self.devices.push(dev);
                }
                self.assign_default_devices_to_unassigned_channels().await;
                Some(self.snapshot())
            }
            BackendEvent::DeviceRemoved(id) => {
                self.devices.retain(|d| d.id != id);
                Some(self.snapshot())
            }
            BackendEvent::AppAdded(app) => {
                let matched_channel = self.config.active_profile().and_then(|p| {
                    p.routing_rules
                        .iter()
                        .find(|r| r.matches(&app))
                        .map(|r| r.channel_id.clone())
                });
                let app_id = app.id.clone();
                let auto_profile = self.match_auto_profile(&app);
                self.apps.retain(|a| a.id != app.id);
                self.apps.push(app);
                if let Some(ch_id) = matched_channel {
                    let _ = self.backend.route_app(&app_id, &ch_id).await;
                }
                if let Some(target_profile) = auto_profile {
                    self.handle_auto_profile_enter(app_id, target_profile).await;
                }
                Some(self.snapshot())
            }
            BackendEvent::AppUpdated(app) => {
                if let Some(existing) = self.apps.iter_mut().find(|a| a.id == app.id) {
                    *existing = app;
                } else {
                    self.apps.push(app);
                }
                Some(self.snapshot())
            }
            BackendEvent::AppRemoved(id) => {
                self.apps.retain(|a| a.id != id);
                self.handle_auto_profile_exit(&id).await;
                Some(self.snapshot())
            }
            BackendEvent::MeterUpdate { .. } => None,
            BackendEvent::ChannelMuteChanged { channel_id, muted } => {
                let mut changed = false;
                if let Some(profile) = self.config.active_profile_mut()
                    && let Some(ch) = profile.channels.iter_mut().find(|c| c.id == channel_id)
                    && ch.muted != muted
                {
                    ch.muted = muted;
                    changed = true;
                }
                changed.then(|| self.snapshot())
            }
            BackendEvent::Error(msg) => {
                warn!("backend error event: {msg}");
                None
            }
        }
    }

    fn match_auto_profile(&self, app: &AudioApp) -> Option<String> {
        if !self.config.auto_profile_enabled {
            return None;
        }
        self.config
            .auto_profile_rules
            .iter()
            .find(|r| {
                r.matches(app)
                    && self
                        .config
                        .profiles
                        .iter()
                        .any(|p| p.name == r.profile_name)
            })
            .map(|r| r.profile_name.clone())
    }

    async fn switch_profile_silent(&mut self, name: &str) {
        if self.config.active_profile == name
            || !self.config.profiles.iter().any(|p| p.name == name)
        {
            return;
        }
        let mut next_cfg = self.config.clone();
        next_cfg.active_profile = name.to_string();
        let next_snap = UndoableSnapshot {
            config: next_cfg,
            app_assignments: self
                .apps
                .iter()
                .map(|a| (a.id.clone(), a.assigned_channel.clone()))
                .collect(),
        };
        self.restore_snapshot(next_snap).await;
    }

    async fn handle_auto_profile_enter(&mut self, app_id: AppStreamId, profile_name: String) {
        if self.active_auto_triggers.is_empty() {
            self.manual_base_profile = Some(self.config.active_profile.clone());
        }
        self.active_auto_triggers.retain(|(id, _)| id != &app_id);
        self.active_auto_triggers
            .push((app_id, profile_name.clone()));

        if !self.auto_profile_manual_override {
            info!("auto-profile: switching to '{profile_name}'");
            self.switch_profile_silent(&profile_name).await;
        }
    }

    async fn handle_auto_profile_exit(&mut self, app_id: &AppStreamId) {
        let before = self.active_auto_triggers.len();
        self.active_auto_triggers.retain(|(id, _)| id != app_id);
        if self.active_auto_triggers.len() == before {
            return;
        }

        if let Some((_, next_prof)) = self.active_auto_triggers.last().cloned() {
            if !self.auto_profile_manual_override {
                info!("auto-profile: falling back to '{next_prof}'");
                self.switch_profile_silent(&next_prof).await;
            }
        } else {
            let was_overridden = self.auto_profile_manual_override;
            self.auto_profile_manual_override = false;
            if let Some(base) = self.manual_base_profile.take()
                && !was_overridden
            {
                info!("auto-profile: restoring base profile '{base}'");
                self.switch_profile_silent(&base).await;
            }
        }
    }

    pub async fn handle_request(
        &mut self,
        req: IpcRequest,
    ) -> (IpcResponse, Option<AppStateSnapshot>) {
        match req {
            IpcRequest::Ping => (
                IpcResponse::Pong {
                    protocol_version: PROTOCOL_VERSION,
                    daemon_version: env!("CARGO_PKG_VERSION").to_string(),
                    backend_name: self.backend.name().to_string(),
                },
                None,
            ),
            IpcRequest::GetState => (IpcResponse::State(Box::new(self.snapshot())), None),
            IpcRequest::Undo => {
                let current = self.capture_undo_state();
                if let Some((label, prev)) = self.history.undo(current) {
                    info!("undo: {label}");
                    self.restore_snapshot(prev).await;
                    (IpcResponse::Ok, Some(self.snapshot()))
                } else {
                    (IpcResponse::Ok, None)
                }
            }
            IpcRequest::Redo => {
                let current = self.capture_undo_state();
                if let Some((label, next)) = self.history.redo(current) {
                    info!("redo: {label}");
                    self.restore_snapshot(next).await;
                    (IpcResponse::Ok, Some(self.snapshot()))
                } else {
                    (IpcResponse::Ok, None)
                }
            }
            IpcRequest::SetChannelVolume {
                channel_id,
                volume_db,
            } => {
                let clamped = volume_db.clamp(-60.0, 12.0);
                let name = self.channel_name(&channel_id);
                self.record_undo(
                    format!("Volume {name} ({clamped:+.1} dB)"),
                    Some(format!("vol:{}", channel_id.0)),
                );
                if let Err(e) = self.backend.set_channel_volume(&channel_id, clamped).await {
                    return (IpcResponse::Error(e.to_string()), None);
                }
                if let Some(ch) = self.find_channel_mut(&channel_id) {
                    ch.volume_db = clamped;
                }
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::SetChannelMute { channel_id, muted } => {
                let name = self.channel_name(&channel_id);
                self.record_undo(
                    format!("{} {name}", if muted { "Mute" } else { "Unmute" }),
                    None,
                );
                if let Err(e) = self.backend.set_channel_mute(&channel_id, muted).await {
                    return (IpcResponse::Error(e.to_string()), None);
                }
                if let Some(ch) = self.find_channel_mut(&channel_id) {
                    ch.muted = muted;
                }
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::SetChannelTarget {
                channel_id,
                device_id,
            } => {
                let name = self.channel_name(&channel_id);
                self.record_undo(format!("Output {name}"), None);
                if let Err(e) = self.backend.set_channel_target(&channel_id, &device_id).await {
                    return (IpcResponse::Error(e.to_string()), None);
                }
                if let Some(ch) = self.find_channel_mut(&channel_id) {
                    ch.target_device = Some(device_id);
                }
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::AddChannel { name, kind } => {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    return (
                        IpcResponse::Error("channel name cannot be empty".into()),
                        None,
                    );
                }
                self.record_undo(format!("Add Channel '{trimmed}'"), None);
                let slug: String = trimmed
                    .to_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect();
                let id = ChannelId::new(format!("{}-{}", slug, &Uuid::new_v4().to_string()[..6]));
                let default_target = self
                    .devices
                    .iter()
                    .find(|d| {
                        d.direction
                            == if kind.is_input() {
                                DeviceDirection::Input
                            } else {
                                DeviceDirection::Output
                            }
                            && d.is_default
                    })
                    .or_else(|| {
                        self.devices.iter().find(|d| {
                            d.direction
                                == if kind.is_input() {
                                    DeviceDirection::Input
                                } else {
                                    DeviceDirection::Output
                                }
                        })
                    })
                    .map(|d| d.id.clone());

                let ch = VirtualChannel {
                    id,
                    name: trimmed.to_string(),
                    kind,
                    volume_db: 0.0,
                    muted: false,
                    target_device: default_target,
                    dsp: ChannelDspConfig::default_5band(),
                };
                if let Err(e) = self.backend.create_virtual_channel(&ch).await {
                    return (IpcResponse::Error(e.to_string()), None);
                }
                if let Some(profile) = self.config.active_profile_mut() {
                    profile.channels.push(ch);
                }
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::RemoveChannel { channel_id } => {
                let removable = self
                    .config
                    .active_profile()
                    .and_then(|p| p.channels.iter().find(|c| c.id == channel_id))
                    .is_some_and(|c| c.kind.is_removable());
                if !removable {
                    return (
                        IpcResponse::Error("default channels cannot be removed".into()),
                        None,
                    );
                }
                let name = self.channel_name(&channel_id);
                self.record_undo(format!("Remove Channel '{name}'"), None);
                if let Err(e) = self.backend.remove_virtual_channel(&channel_id).await {
                    return (IpcResponse::Error(e.to_string()), None);
                }
                if let Some(profile) = self.config.active_profile_mut() {
                    profile.channels.retain(|c| c.id != channel_id);
                    profile.routing_rules.retain(|r| r.channel_id != channel_id);
                }
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::RouteApp {
                app_id,
                channel_id,
                persist_rule,
            } => {
                let app_name = self
                    .apps
                    .iter()
                    .find(|a| a.id == app_id)
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| app_id.0.clone());
                let ch_name = self.channel_name(&channel_id);
                self.record_undo(format!("Route {app_name} → {ch_name}"), None);

                if let Err(e) = self.backend.route_app(&app_id, &channel_id).await {
                    return (IpcResponse::Error(e.to_string()), None);
                }
                let mut binary_for_rule = None;
                if let Some(app) = self.apps.iter_mut().find(|a| a.id == app_id) {
                    app.assigned_channel = Some(channel_id.clone());
                    binary_for_rule = Some(app.binary_name.clone());
                }
                if persist_rule
                    && let (Some(binary), Some(profile)) =
                        (binary_for_rule, self.config.active_profile_mut())
                {
                    profile
                        .routing_rules
                        .retain(|r| !r.binary_match.eq_ignore_ascii_case(&binary));
                    profile.routing_rules.push(RoutingRule {
                        binary_match: binary,
                        channel_id,
                    });
                    self.config_dirty = true;
                }
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::UpdateChannelDsp { channel_id, dsp } => {
                let name = self.channel_name(&channel_id);
                let label = match &dsp.active_preset {
                    Some(preset) => format!("Preset '{preset}' ({name})"),
                    None => format!("EQ / DSP ({name})"),
                };
                self.record_undo(label, Some(format!("dsp:{}", channel_id.0)));

                if let Err(e) = self.backend.update_channel_dsp(&channel_id, &dsp).await {
                    return (IpcResponse::Error(e.to_string()), None);
                }
                if let Some(ch) = self.find_channel_mut(&channel_id) {
                    ch.dsp = dsp;
                }
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::SwitchProfile { name } => {
                if !self.config.profiles.iter().any(|p| p.name == name) {
                    return (
                        IpcResponse::Error(format!("profile '{name}' not found")),
                        None,
                    );
                }
                self.record_undo(format!("Switch Profile '{name}'"), None);
                if !self.active_auto_triggers.is_empty() {
                    self.auto_profile_manual_override = true;
                }
                let mut next_cfg = self.config.clone();
                next_cfg.active_profile = name.clone();
                let next_snap = UndoableSnapshot {
                    config: next_cfg,
                    app_assignments: self
                        .apps
                        .iter()
                        .map(|a| (a.id.clone(), a.assigned_channel.clone()))
                        .collect(),
                };
                self.restore_snapshot(next_snap).await;
                info!("switched active profile to '{name}'");
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::SaveProfile { name } => {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    return (
                        IpcResponse::Error("profile name cannot be empty".into()),
                        None,
                    );
                }
                self.record_undo(format!("Save Profile '{trimmed}'"), None);
                if let Some(mut cloned) = self.config.active_profile().cloned() {
                    cloned.name = trimmed.to_string();
                    self.config.profiles.retain(|p| p.name != trimmed);
                    self.config.profiles.push(cloned);
                    self.config.active_profile = trimmed.to_string();
                    self.config_dirty = true;
                }
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::DeleteProfile { name } => {
                if name == "Default" || self.config.profiles.len() <= 1 {
                    return (
                        IpcResponse::Error("the Default profile cannot be deleted".into()),
                        None,
                    );
                }
                if !self.config.profiles.iter().any(|p| p.name == name) {
                    return (
                        IpcResponse::Error(format!("profile '{name}' not found")),
                        None,
                    );
                }
                self.record_undo(format!("Delete Profile '{name}'"), None);
                let mut next_cfg = self.config.clone();
                next_cfg.profiles.retain(|p| p.name != name);
                if next_cfg.active_profile == name {
                    next_cfg.active_profile = next_cfg
                        .profiles
                        .first()
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "Default".to_string());
                }
                let next_snap = UndoableSnapshot {
                    config: next_cfg,
                    app_assignments: self
                        .apps
                        .iter()
                        .map(|a| (a.id.clone(), a.assigned_channel.clone()))
                        .collect(),
                };
                self.restore_snapshot(next_snap).await;
                info!("deleted profile '{name}'");
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::SaveEqPreset(mut preset) => {
                let trimmed = preset.name.trim().to_string();
                if trimmed.is_empty() {
                    return (
                        IpcResponse::Error("preset name cannot be empty".into()),
                        None,
                    );
                }
                self.record_undo(format!("Save Preset '{trimmed}'"), None);
                preset.name = trimmed.clone();
                preset.built_in = false;
                self.config.eq_presets.retain(|p| p.name != trimmed);
                self.config.eq_presets.push(preset);
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::DeleteEqPreset { name } => {
                let exists = self.config.eq_presets.iter().any(|p| p.name == name);
                if !exists {
                    return (
                        IpcResponse::Error(format!(
                            "custom preset '{name}' not found (built-in presets cannot be deleted)"
                        )),
                        None,
                    );
                }
                self.record_undo(format!("Delete Preset '{name}'"), None);
                self.config.eq_presets.retain(|p| p.name != name);
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::AddRoutingRule(rule) => {
                let trimmed = rule.binary_match.trim().to_string();
                if trimmed.is_empty() {
                    return (
                        IpcResponse::Error("application match pattern cannot be empty".into()),
                        None,
                    );
                }
                self.record_undo(format!("Add Rule '{trimmed}'"), None);
                if let Some(profile) = self.config.active_profile_mut() {
                    profile
                        .routing_rules
                        .retain(|r| !r.binary_match.eq_ignore_ascii_case(&trimmed));
                    profile.routing_rules.push(RoutingRule {
                        binary_match: trimmed,
                        channel_id: rule.channel_id,
                    });
                }
                self.config_dirty = true;
                self.apply_routing_rules_to_existing_apps().await;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::DeleteRoutingRule { binary_match } => {
                self.record_undo(format!("Remove Rule '{binary_match}'"), None);
                if let Some(profile) = self.config.active_profile_mut() {
                    profile
                        .routing_rules
                        .retain(|r| !r.binary_match.eq_ignore_ascii_case(&binary_match));
                }
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::AddAutoProfileRule(rule) => {
                let binary = rule.binary_match.trim().to_string();
                if binary.is_empty() {
                    return (
                        IpcResponse::Error("application match pattern cannot be empty".into()),
                        None,
                    );
                }
                if !self.config.profiles.iter().any(|p| p.name == rule.profile_name) {
                    return (
                        IpcResponse::Error(format!("profile '{}' not found", rule.profile_name)),
                        None,
                    );
                }
                self.record_undo(
                    format!("Auto-Profile '{binary}' → '{}'", rule.profile_name),
                    None,
                );
                self.config
                    .auto_profile_rules
                    .retain(|r| !r.binary_match.eq_ignore_ascii_case(&binary));
                self.config.auto_profile_rules.push(AutoProfileRule {
                    binary_match: binary,
                    profile_name: rule.profile_name,
                    enabled: rule.enabled,
                });
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::DeleteAutoProfileRule { binary_match } => {
                self.record_undo(format!("Remove Auto-Profile '{binary_match}'"), None);
                self.config
                    .auto_profile_rules
                    .retain(|r| !r.binary_match.eq_ignore_ascii_case(&binary_match));
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::SetAutoProfileEnabled(enabled) => {
                self.record_undo(
                    if enabled {
                        "Enable Auto-Profile"
                    } else {
                        "Disable Auto-Profile"
                    },
                    None,
                );
                self.config.auto_profile_enabled = enabled;
                self.config_dirty = true;
                (IpcResponse::Ok, Some(self.snapshot()))
            }
            IpcRequest::ResetConfigDefaults => {
                self.record_undo("Reset All Defaults", None);
                let next_cfg = AppConfig {
                    eq_presets: self.config.eq_presets.clone(),
                    ..AppConfig::default()
                };
                let next_snap = UndoableSnapshot {
                    config: next_cfg,
                    app_assignments: self
                        .apps
                        .iter()
                        .map(|a| (a.id.clone(), a.assigned_channel.clone()))
                        .collect(),
                };
                self.restore_snapshot(next_snap).await;
                self.assign_default_devices_to_unassigned_channels().await;
                self.apply_routing_rules_to_existing_apps().await;
                info!("reset configuration to factory defaults");
                (IpcResponse::Ok, Some(self.snapshot()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sound_master_backend_mock::MockAudioBackend;
    use sound_master_core::ChannelKind;

    #[tokio::test]
    async fn global_undo_redo_covers_volume_mute_routing_and_custom_channels() {
        let mut backend = MockAudioBackend::new();
        backend.start().await.unwrap();
        let backend_arc: Arc<dyn AudioBackend> = Arc::from(backend);
        let mut state = DaemonState::initialize(backend_arc, AppConfig::default())
            .await
            .unwrap();

        // 1. Mute Game
        let _ = state
            .handle_request(IpcRequest::SetChannelMute {
                channel_id: ChannelId::new("game"),
                muted: true,
            })
            .await;
        assert!(state.snapshot().channels[0].muted);

        // 2. Add Custom Channel
        let _ = state
            .handle_request(IpcRequest::AddChannel {
                name: "Stream".into(),
                kind: ChannelKind::Custom,
            })
            .await;
        assert_eq!(state.snapshot().channels.len(), 6);

        // 3. Route Firefox -> Aux
        let _ = state
            .handle_request(IpcRequest::RouteApp {
                app_id: AppStreamId::new("mock-app-firefox"),
                channel_id: ChannelId::new("aux"),
                persist_rule: true,
            })
            .await;
        let ff_ch = state
            .snapshot()
            .apps
            .into_iter()
            .find(|a| a.binary_name == "firefox")
            .unwrap()
            .assigned_channel;
        assert_eq!(ff_ch, Some(ChannelId::new("aux")));

        // Undo routing
        let _ = state.handle_request(IpcRequest::Undo).await;
        let ff_ch = state
            .snapshot()
            .apps
            .into_iter()
            .find(|a| a.binary_name == "firefox")
            .unwrap()
            .assigned_channel;
        assert_eq!(ff_ch, Some(ChannelId::new("media")));

        // Undo custom channel creation
        let _ = state.handle_request(IpcRequest::Undo).await;
        assert_eq!(state.snapshot().channels.len(), 5);

        // Undo mute
        let _ = state.handle_request(IpcRequest::Undo).await;
        assert!(!state.snapshot().channels[0].muted);

        // Redo mute
        let _ = state.handle_request(IpcRequest::Redo).await;
        assert!(state.snapshot().channels[0].muted);
    }

    #[tokio::test]
    async fn auto_profile_switches_on_app_launch_and_reverts_on_exit() {
        let mut backend = MockAudioBackend::new();
        backend.start().await.unwrap();
        let backend_arc: Arc<dyn AudioBackend> = Arc::from(backend);
        let mut state = DaemonState::initialize(backend_arc, AppConfig::default())
            .await
            .unwrap();

        // Save an "FPS" profile and return to "Default"
        let _ = state
            .handle_request(IpcRequest::SaveProfile {
                name: "FPS".into(),
            })
            .await;
        let _ = state
            .handle_request(IpcRequest::SwitchProfile {
                name: "Default".into(),
            })
            .await;
        assert_eq!(state.snapshot().active_profile, "Default");

        // Add Auto-Profile rule: cs2 -> FPS
        let _ = state
            .handle_request(IpcRequest::AddAutoProfileRule(AutoProfileRule {
                binary_match: "cs2".into(),
                profile_name: "FPS".into(),
                enabled: true,
            }))
            .await;

        // Simulate cs2 launching
        let cs2 = AudioApp {
            id: AppStreamId::new("stream-99"),
            name: "Counter-Strike 2".into(),
            binary_name: "cs2".into(),
            assigned_channel: None,
            volume: 1.0,
            muted: false,
        };
        let _ = state.handle_backend_event(BackendEvent::AppAdded(cs2)).await;
        assert_eq!(state.snapshot().active_profile, "FPS");

        // Simulate cs2 exiting -> reverts cleanly to Default
        let _ = state
            .handle_backend_event(BackendEvent::AppRemoved(AppStreamId::new("stream-99")))
            .await;
        assert_eq!(state.snapshot().active_profile, "Default");
    }
}
