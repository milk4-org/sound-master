use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::size_of;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use pipewire as pw;
use pipewire::metadata::Metadata;
use pipewire::node::{Node, NodeListener};
use pipewire::properties::properties;
use pipewire::spa::param::audio::{AudioFormat, AudioInfoRaw};
use pipewire::spa::param::ParamType;
use pipewire::spa::pod::deserialize::PodDeserializer;
use pipewire::spa::pod::serialize::PodSerializer;
use pipewire::spa::pod::Pod;
use pipewire::spa::utils::Direction;
use pipewire::stream::{StreamFlags, StreamListener, StreamRc};
use pipewire::types::ObjectType;
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use sound_master_core::{
    AppStreamId, AudioApp, AudioDevice, BackendEvent, ChannelDspConfig, ChannelId, DeviceDirection,
    DeviceId, VirtualChannel,
};
use sound_master_dsp::{ChannelStrip, DeepFilterDenoiser};
use tokio::sync::broadcast;
use tracing::{debug, error, info, warn};

const VIRTUAL_NODE_PREFIX: &str = "sound-master.";
const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: u32 = 2;
const RINGBUF_SAMPLES: usize = 16_384; // ~170ms capacity at 48kHz stereo; actual latency is 1 quantum

#[derive(Debug, Default)]
pub struct SharedPwState {
    pub devices: HashMap<u32, AudioDevice>,
    pub apps: HashMap<u32, AudioApp>,
}

pub enum PwCommand {
    CreateChannel(VirtualChannel),
    RemoveChannel(ChannelId),
    RouteApp {
        app_id: AppStreamId,
        channel_id: ChannelId,
    },
    SetChannelTarget {
        channel_id: ChannelId,
        device_id: DeviceId,
    },
    SetChannelVolume {
        channel_id: ChannelId,
        volume_db: f32,
    },
    SetChannelMute {
        channel_id: ChannelId,
        muted: bool,
    },
    UpdateChannelDsp {
        channel_id: ChannelId,
        dsp: ChannelDspConfig,
    },
    Shutdown,
}

#[allow(dead_code)]
struct VirtualChannelBridge {
    node_name: String,
    is_input: bool,
    target_device: Option<DeviceId>,
    muted: bool,
    null_sink: Option<Node>,
    capture_stream: StreamRc,
    _capture_listener: StreamListener<()>,
    playback_stream: StreamRc,
    _playback_listener: StreamListener<()>,
    _monitor_stream: Option<StreamRc>,
    _monitor_listener: Option<StreamListener<()>>,
    mic_monitor_enabled: Arc<AtomicBool>,
    dsp_strip: Arc<Mutex<ChannelStrip>>,
}

struct BoundSourceNode {
    node_name: String,
    is_virtual: bool,
    node: Node,
    _listener: NodeListener,
    last_mute: Option<bool>,
}

#[derive(Default)]
struct LocalPwState {
    bridges: HashMap<ChannelId, VirtualChannelBridge>,
    source_nodes: HashMap<u32, BoundSourceNode>,
    default_metadata: Option<Metadata>,
}

fn channel_node_name(id: &ChannelId) -> String {
    format!("{VIRTUAL_NODE_PREFIX}{}", id.0)
}

fn build_mute_pod(muted: bool) -> Vec<u8> {
    let obj = pw::spa::pod::Object {
        type_: pw::spa::sys::SPA_TYPE_OBJECT_Props,
        id: ParamType::Props.as_raw(),
        properties: vec![pw::spa::pod::Property {
            key: pw::spa::sys::SPA_PROP_mute,
            flags: pw::spa::pod::PropertyFlags::empty(),
            value: pw::spa::pod::Value::Bool(muted),
        }],
    };
    let mut buf = Vec::new();
    let _ = PodSerializer::serialize(
        std::io::Cursor::new(&mut buf),
        &pw::spa::pod::Value::Object(obj),
    );
    buf
}

fn parse_mute_from_props_pod(pod: &Pod) -> Option<bool> {
    let (_, value) = PodDeserializer::deserialize_from::<pw::spa::pod::Value>(pod.as_bytes()).ok()?;
    if let pw::spa::pod::Value::Object(obj) = value {
        for prop in obj.properties {
            if prop.key == pw::spa::sys::SPA_PROP_mute
                && let pw::spa::pod::Value::Bool(muted) = prop.value
            {
                return Some(muted);
            }
        }
    }
    None
}

fn source_matches_bridge(
    target_device: Option<&DeviceId>,
    virtual_node_name: &str,
    src_name: &str,
    src_is_virtual: bool,
) -> bool {
    if src_name == virtual_node_name {
        return true;
    }
    match target_device {
        Some(d) => d.0 == src_name,
        None => !src_is_virtual,
    }
}

fn apply_mute_to_source_nodes(
    local: &mut LocalPwState,
    target_device: Option<&DeviceId>,
    virtual_node_name: &str,
    muted: bool,
) {
    let pod_bytes = build_mute_pod(muted);
    let Some(pod) = Pod::from_bytes(&pod_bytes) else {
        return;
    };
    for src in local.source_nodes.values_mut() {
        if source_matches_bridge(target_device, virtual_node_name, &src.node_name, src.is_virtual)
            && src.last_mute != Some(muted)
        {
            src.last_mute = Some(muted);
            src.node.set_param(ParamType::Props, 0, pod);
        }
    }
}

fn build_audio_format_pod() -> Vec<u8> {
    let mut info = AudioInfoRaw::new();
    info.set_format(AudioFormat::F32LE);
    info.set_rate(SAMPLE_RATE);
    info.set_channels(CHANNELS);

    let obj = pw::spa::pod::Object {
        type_: pw::spa::sys::SPA_TYPE_OBJECT_Format,
        id: ParamType::EnumFormat.as_raw(),
        properties: info.into(),
    };
    let mut buf = Vec::new();
    let _ = PodSerializer::serialize(
        std::io::Cursor::new(&mut buf),
        &pw::spa::pod::Value::Object(obj),
    );
    buf
}

fn spawn_channel_bridge(
    core: &pw::core::CoreRc,
    channel: &VirtualChannel,
    events_tx: &broadcast::Sender<BackendEvent>,
) -> std::result::Result<VirtualChannelBridge, String> {
    let node_name = channel_node_name(&channel.id);
    let description = format!("Sound Master - {}", channel.name);
    let is_input = channel.kind.is_input();

    let mut strip = if is_input {
        info!("loading embedded DeepFilterNet3 AI denoiser for '{}'", channel.name);
        ChannelStrip::with_denoiser(
            SAMPLE_RATE as f32,
            &channel.dsp,
            Box::new(DeepFilterDenoiser::new()),
        )
    } else {
        ChannelStrip::new(SAMPLE_RATE as f32, &channel.dsp)
    };
    strip.set_volume_db(channel.volume_db);
    strip.set_mute(channel.muted);
    let dsp_strip = Arc::new(Mutex::new(strip));

    let rb = HeapRb::<f32>::new(RINGBUF_SAMPLES);
    let (mut rb_prod, mut rb_cons) = rb.split();

    let mic_monitor_enabled = Arc::new(AtomicBool::new(channel.dsp.mic_monitor));
    let (mut mon_prod, mon_cons) = if is_input {
        let mrb = HeapRb::<f32>::new(RINGBUF_SAMPLES);
        let (p, c) = mrb.split();
        (Some(p), Some(c))
    } else {
        (None, None)
    };

    // 1. For output channels, create the virtual Audio/Sink that apps route into.
    let null_sink = if !is_input {
        let props = properties! {
            "factory.name" => "support.null-audio-sink",
            "node.name" => node_name.as_str(),
            "node.description" => description.as_str(),
            "media.class" => "Audio/Sink",
            "audio.position" => "FL,FR",
            "object.linger" => "false",
            "node.always-process" => "true",
            "monitor.channel-volumes" => "true",
        };
        let node = core
            .create_object::<Node>("adapter", &props)
            .map_err(|e| format!("failed to create virtual sink '{node_name}': {e}"))?;
        Some(node)
    } else {
        None
    };

    // 2. Capture stream: reads from virtual sink monitor (outputs) or physical mic (Mic channel).
    let cap_name = format!("{node_name}.capture");
    let cap_props = if is_input {
        if let Some(dev) = &channel.target_device {
            properties! {
                "media.type" => "Audio",
                "media.category" => "Capture",
                "media.role" => "Communication",
                "node.name" => cap_name.as_str(),
                "target.object" => dev.0.as_str(),
            }
        } else {
            properties! {
                "media.type" => "Audio",
                "media.category" => "Capture",
                "media.role" => "Communication",
                "node.name" => cap_name.as_str(),
            }
        }
    } else {
        properties! {
            "media.type" => "Audio",
            "media.category" => "Capture",
            "media.role" => "DSP",
            "node.name" => cap_name.as_str(),
            "target.object" => node_name.as_str(),
            "stream.capture.sink" => "true",
            "node.passive" => "true",
        }
    };

    let capture_stream = StreamRc::new(core.clone(), &cap_name, cap_props)
        .map_err(|e| format!("failed to create capture stream '{cap_name}': {e}"))?;

    let strip_cap = Arc::clone(&dsp_strip);
    let ch_id_cap = channel.id.clone();
    let events_cap = events_tx.clone();
    let mon_flag_cap = Arc::clone(&mic_monitor_enabled);
    // Pre-allocated fixed-capacity scratch buffer — zero heap allocation on the RT audio thread.
    let mut scratch = vec![0.0_f32; 8192];
    let mut last_meter_emit = Instant::now();

    let capture_listener = capture_stream
        .add_local_listener_with_user_data(())
        .process(move |stream, _| {
            let Some(mut pw_buf) = stream.dequeue_buffer() else {
                return;
            };
            let datas = pw_buf.datas_mut();
            if datas.is_empty() {
                return;
            }
            let chunk_size = datas[0].chunk().size() as usize;
            let chunk_offset = datas[0].chunk().offset() as usize;
            let Some(raw) = datas[0].data() else {
                return;
            };
            let end = (chunk_offset + chunk_size).min(raw.len());
            if end <= chunk_offset {
                return;
            }
            let slice = &raw[chunk_offset..end];
            let sample_count = (slice.len() / size_of::<f32>()).min(scratch.len());
            if sample_count == 0 {
                return;
            }

            let buf = &mut scratch[..sample_count];
            for (dst, &chunk) in buf.iter_mut().zip(slice.as_chunks::<4>().0.iter()) {
                *dst = f32::from_le_bytes(chunk);
            }

            let meter = if let Ok(mut strip) = strip_cap.try_lock() {
                Some(strip.process_and_meter(buf))
            } else {
                None
            };

            let _ = rb_prod.push_slice(buf);
            if mon_flag_cap.load(Ordering::Relaxed)
                && let Some(mp) = mon_prod.as_mut()
            {
                let _ = mp.push_slice(buf);
            }

            if let Some(m) = meter
                && last_meter_emit.elapsed().as_millis() >= 33
            {
                last_meter_emit = Instant::now();
                let _ = events_cap.send(BackendEvent::MeterUpdate {
                    channel_id: ch_id_cap.clone(),
                    meter: m,
                });
            }
        })
        .register()
        .map_err(|e| format!("failed to register capture listener: {e}"))?;

    // 3. Playback stream: writes processed PCM to physical speakers (outputs) or Virtual Mic source.
    let pb_name = if is_input {
        node_name.clone()
    } else {
        format!("{node_name}.playback")
    };

    let pb_props = if is_input {
        properties! {
            "media.type" => "Audio",
            "media.category" => "Playback",
            "media.class" => "Audio/Source/Virtual",
            "node.name" => pb_name.as_str(),
            "node.description" => description.as_str(),
            "audio.position" => "FL,FR",
            "node.virtual" => "true",
        }
    } else if let Some(dev) = &channel.target_device {
        properties! {
            "media.type" => "Audio",
            "media.category" => "Playback",
            "media.role" => "Music",
            "node.name" => pb_name.as_str(),
            "target.object" => dev.0.as_str(),
        }
    } else {
        properties! {
            "media.type" => "Audio",
            "media.category" => "Playback",
            "media.role" => "Music",
            "node.name" => pb_name.as_str(),
        }
    };

    let playback_stream = StreamRc::new(core.clone(), &pb_name, pb_props)
        .map_err(|e| format!("failed to create playback stream '{pb_name}': {e}"))?;

    let playback_listener = playback_stream
        .add_local_listener_with_user_data(())
        .process(move |stream, _| {
            let Some(mut pw_buf) = stream.dequeue_buffer() else {
                return;
            };
            let stride = size_of::<f32>() * CHANNELS as usize;
            let requested = pw_buf.requested() as usize;
            let datas = pw_buf.datas_mut();
            if datas.is_empty() {
                return;
            }
            let Some(raw) = datas[0].data() else {
                return;
            };
            let max_frames = raw.len() / stride;
            let frames = if requested > 0 {
                requested.min(max_frames)
            } else {
                256.min(max_frames)
            };
            let samples = frames * CHANNELS as usize;

            // Keep latency tight: if ringbuffer drifted far ahead, drop excess old frames.
            let max_buffered = samples * 4;
            let avail = rb_cons.occupied_len();
            if avail > max_buffered {
                rb_cons.skip(avail - samples * 2);
            }

            let out_bytes = &mut raw[..samples * size_of::<f32>()];
            for chunk in out_bytes.as_chunks_mut::<4>().0 {
                let s = rb_cons.try_pop().unwrap_or(0.0);
                *chunk = s.to_le_bytes();
            }

            let chunk_meta = datas[0].chunk_mut();
            *chunk_meta.offset_mut() = 0;
            *chunk_meta.stride_mut() = stride as i32;
            *chunk_meta.size_mut() = (samples * size_of::<f32>()) as u32;
        })
        .register()
        .map_err(|e| format!("failed to register playback listener: {e}"))?;

    // Connect both streams with F32LE 48kHz stereo format.
    let fmt_pod_bytes = build_audio_format_pod();
    let fmt_pod = Pod::from_bytes(&fmt_pod_bytes).ok_or("failed to build format pod")?;

    let flags = StreamFlags::AUTOCONNECT | StreamFlags::MAP_BUFFERS | StreamFlags::RT_PROCESS;
    capture_stream
        .connect(Direction::Input, None, flags, &mut [fmt_pod])
        .map_err(|e| format!("capture stream connect failed: {e}"))?;
    playback_stream
        .connect(Direction::Output, None, flags, &mut [fmt_pod])
        .map_err(|e| format!("playback stream connect failed: {e}"))?;

    // Optional Sidetone / Mic Monitor stream for input channels ("Listen to Myself").
    let (monitor_stream, monitor_listener) = if let Some(mut mc) = mon_cons {
        let mon_name = format!("{node_name}.monitor");
        let mon_props = properties! {
            "media.type" => "Audio",
            "media.category" => "Playback",
            "media.role" => "Music",
            "node.name" => mon_name.as_str(),
        };
        let ms = StreamRc::new(core.clone(), &mon_name, mon_props)
            .map_err(|e| format!("failed to create mic monitor stream: {e}"))?;
        let mon_flag_pb = Arc::clone(&mic_monitor_enabled);
        let ml = ms
            .add_local_listener_with_user_data(())
            .process(move |stream, _| {
                let Some(mut pw_buf) = stream.dequeue_buffer() else {
                    return;
                };
                let stride = size_of::<f32>() * CHANNELS as usize;
                let requested = pw_buf.requested() as usize;
                let datas = pw_buf.datas_mut();
                if datas.is_empty() {
                    return;
                }
                let Some(raw) = datas[0].data() else {
                    return;
                };
                let max_frames = raw.len() / stride;
                let frames = if requested > 0 {
                    requested.min(max_frames)
                } else {
                    256.min(max_frames)
                };
                let samples = frames * CHANNELS as usize;
                let enabled = mon_flag_pb.load(Ordering::Relaxed);
                if !enabled {
                    mc.skip(mc.occupied_len());
                } else {
                    let avail = mc.occupied_len();
                    if avail > samples * 4 {
                        mc.skip(avail - samples * 2);
                    }
                }
                let out_bytes = &mut raw[..samples * size_of::<f32>()];
                for chunk in out_bytes.as_chunks_mut::<4>().0 {
                    let s = if enabled {
                        mc.try_pop().unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    *chunk = s.to_le_bytes();
                }
                let chunk_meta = datas[0].chunk_mut();
                *chunk_meta.offset_mut() = 0;
                *chunk_meta.stride_mut() = stride as i32;
                *chunk_meta.size_mut() = (samples * size_of::<f32>()) as u32;
            })
            .register()
            .map_err(|e| format!("failed to register mic monitor listener: {e}"))?;
        let mon_pod = Pod::from_bytes(&fmt_pod_bytes).ok_or("failed to build monitor pod")?;
        ms.connect(Direction::Output, None, flags, &mut [mon_pod])
            .map_err(|e| format!("mic monitor stream connect failed: {e}"))?;
        (Some(ms), Some(ml))
    } else {
        (None, None)
    };

    info!(
        "started PipeWire real-time DSP bridge for '{}' ({})",
        channel.name,
        if is_input {
            "Virtual Mic + DeepFilterNet3"
        } else {
            "Virtual Sink -> Output"
        }
    );

    Ok(VirtualChannelBridge {
        node_name,
        is_input,
        target_device: channel.target_device.clone(),
        muted: channel.muted,
        null_sink,
        capture_stream,
        _capture_listener: capture_listener,
        playback_stream,
        _playback_listener: playback_listener,
        _monitor_stream: monitor_stream,
        _monitor_listener: monitor_listener,
        mic_monitor_enabled,
        dsp_strip,
    })
}

pub fn run_pipewire_loop(
    cmd_rx: pw::channel::Receiver<PwCommand>,
    shared: Arc<RwLock<SharedPwState>>,
    events_tx: broadcast::Sender<BackendEvent>,
    ready_tx: tokio::sync::oneshot::Sender<std::result::Result<(), String>>,
) {
    pw::init();

    let mainloop = match pw::main_loop::MainLoopRc::new(None) {
        Ok(ml) => ml,
        Err(e) => {
            let _ = ready_tx.send(Err(format!("MainLoop::new failed: {e}")));
            return;
        }
    };

    let context = match pw::context::ContextRc::new(&mainloop, None) {
        Ok(ctx) => ctx,
        Err(e) => {
            let _ = ready_tx.send(Err(format!("Context::new failed: {e}")));
            return;
        }
    };

    let core = match context.connect_rc(None) {
        Ok(core) => core,
        Err(e) => {
            let _ = ready_tx.send(Err(format!("Core connect failed: {e}")));
            return;
        }
    };

    let registry = match core.get_registry_rc() {
        Ok(reg) => reg,
        Err(e) => {
            let _ = ready_tx.send(Err(format!("get_registry failed: {e}")));
            return;
        }
    };

    let local_state = Rc::new(RefCell::new(LocalPwState::default()));

    let shared_add = Arc::clone(&shared);
    let events_add = events_tx.clone();
    let local_add = Rc::clone(&local_state);
    let registry_for_bind = registry.clone();

    let shared_rem = Arc::clone(&shared);
    let events_rem = events_tx.clone();
    let local_rem = Rc::clone(&local_state);

    let _registry_listener = registry
        .add_listener_local()
        .global(move |global| {
            let Some(props) = global.props else {
                return;
            };

            if global.type_ == ObjectType::Metadata {
                if props.get("metadata.name") == Some("default") {
                    match registry_for_bind.bind::<Metadata, _>(global) {
                        Ok(meta) => {
                            debug!("bound PipeWire default metadata (id={})", global.id);
                            local_add.borrow_mut().default_metadata = Some(meta);
                        }
                        Err(e) => warn!("failed to bind default metadata: {e}"),
                    }
                }
                return;
            }

            if global.type_ != ObjectType::Node {
                return;
            }

            let media_class = props.get("media.class").unwrap_or_default();
            let node_name = props.get("node.name").unwrap_or_default();

            // Bind Audio/Source and Audio/Source/Virtual nodes (both physical mics and our
            // virtual Mic source) for distro- and desktop-agnostic 2-way OS mute synchronization.
            if (media_class == "Audio/Source" || media_class == "Audio/Source/Virtual")
                && let Ok(node) = registry_for_bind.bind::<Node, _>(global)
            {
                let global_id = global.id;
                let bound_name = node_name.to_string();
                let is_virtual_src =
                    media_class == "Audio/Source/Virtual" || bound_name.starts_with(VIRTUAL_NODE_PREFIX);
                let local_param = Rc::clone(&local_add);
                let events_param = events_add.clone();

                let listener = node
                    .add_listener_local()
                    .param(move |_seq, id, _index, _next, param| {
                        if id != ParamType::Props {
                            return;
                        }
                        let Some(pod) = param else {
                            return;
                        };
                        let Some(muted) = parse_mute_from_props_pod(pod) else {
                            return;
                        };

                        let mut synced_channels: Vec<(ChannelId, Option<DeviceId>, String)> =
                            Vec::new();
                        {
                            let mut local = local_param.borrow_mut();
                            let Some(src) = local.source_nodes.get_mut(&global_id) else {
                                return;
                            };
                            if src.last_mute == Some(muted) {
                                return;
                            }
                            src.last_mute = Some(muted);

                            for (ch_id, bridge) in &mut local.bridges {
                                if !bridge.is_input {
                                    continue;
                                }
                                if source_matches_bridge(
                                    bridge.target_device.as_ref(),
                                    &bridge.node_name,
                                    &bound_name,
                                    is_virtual_src,
                                ) && bridge.muted != muted
                                {
                                    bridge.muted = muted;
                                    if let Ok(mut strip) = bridge.dsp_strip.lock() {
                                        strip.set_mute(muted);
                                    }
                                    synced_channels.push((
                                        ch_id.clone(),
                                        bridge.target_device.clone(),
                                        bridge.node_name.clone(),
                                    ));
                                }
                            }

                            for (_, target_dev, virt_name) in &synced_channels {
                                apply_mute_to_source_nodes(
                                    &mut local,
                                    target_dev.as_ref(),
                                    virt_name,
                                    muted,
                                );
                            }
                        }

                        for (channel_id, _, _) in synced_channels {
                            info!(
                                "synced OS mic mute ({muted}) from '{bound_name}' -> channel '{channel_id}'"
                            );
                            let _ = events_param.send(BackendEvent::ChannelMuteChanged {
                                channel_id,
                                muted,
                            });
                        }
                    })
                    .register();

                node.subscribe_params(&[ParamType::Props]);
                node.enum_params(0, Some(ParamType::Props), 0, u32::MAX);

                local_add.borrow_mut().source_nodes.insert(
                    global.id,
                    BoundSourceNode {
                        node_name: node_name.to_string(),
                        is_virtual: is_virtual_src,
                        node,
                        _listener: listener,
                        last_mute: None,
                    },
                );
            }

            // Exclude our own virtual channels and internal DSP bridge streams from device/app lists.
            if node_name.starts_with(VIRTUAL_NODE_PREFIX) {
                return;
            }

            match media_class {
                "Audio/Sink" | "Audio/Source" => {
                    let direction = if media_class == "Audio/Sink" {
                        DeviceDirection::Output
                    } else {
                        DeviceDirection::Input
                    };
                    let description = props
                        .get("node.description")
                        .or_else(|| props.get("node.nick"))
                        .unwrap_or(node_name)
                        .to_string();

                    let device = AudioDevice {
                        id: DeviceId::new(node_name.to_string()),
                        name: node_name.to_string(),
                        description,
                        direction,
                        is_default: false,
                    };

                    if let Ok(mut guard) = shared_add.write() {
                        guard.devices.insert(global.id, device.clone());
                    }
                    let _ = events_add.send(BackendEvent::DeviceAdded(device));
                }
                "Stream/Output/Audio" => {
                    let app_name = props
                        .get("application.name")
                        .or_else(|| props.get("node.name"))
                        .unwrap_or("Unknown App")
                        .to_string();
                    let binary = props
                        .get("application.process.binary")
                        .unwrap_or(node_name)
                        .to_string();

                    let app = AudioApp {
                        id: AppStreamId::new(global.id.to_string()),
                        name: app_name,
                        binary_name: binary,
                        assigned_channel: None,
                        volume: 1.0,
                        muted: false,
                    };

                    if let Ok(mut guard) = shared_add.write() {
                        guard.apps.insert(global.id, app.clone());
                    }
                    let _ = events_add.send(BackendEvent::AppAdded(app));
                }
                _ => {}
            }
        })
        .global_remove(move |id| {
            local_rem.borrow_mut().source_nodes.remove(&id);
            if let Ok(mut guard) = shared_rem.write() {
                if let Some(dev) = guard.devices.remove(&id) {
                    let _ = events_rem.send(BackendEvent::DeviceRemoved(dev.id));
                }
                if let Some(app) = guard.apps.remove(&id) {
                    let _ = events_rem.send(BackendEvent::AppRemoved(app.id));
                }
            }
        })
        .register();

    let mainloop_cmd = mainloop.clone();
    let core_cmd = core.clone();
    let local_cmd = Rc::clone(&local_state);
    let shared_cmd = Arc::clone(&shared);
    let events_cmd = events_tx.clone();

    let _cmd_receiver = cmd_rx.attach(mainloop.loop_(), move |cmd| match cmd {
        PwCommand::CreateChannel(channel) => {
            match spawn_channel_bridge(&core_cmd, &channel, &events_cmd) {
                Ok(mut bridge) => {
                    let mut initial_sync: Option<bool> = None;
                    {
                        let mut local = local_cmd.borrow_mut();
                        if bridge.is_input {
                            let existing_os_mute = local
                                .source_nodes
                                .values()
                                .find(|s| {
                                    !s.is_virtual
                                        && source_matches_bridge(
                                            bridge.target_device.as_ref(),
                                            &bridge.node_name,
                                            &s.node_name,
                                            s.is_virtual,
                                        )
                                })
                                .and_then(|s| s.last_mute);
                            if let Some(m) = existing_os_mute
                                && bridge.muted != m
                            {
                                bridge.muted = m;
                                if let Ok(mut strip) = bridge.dsp_strip.lock() {
                                    strip.set_mute(m);
                                }
                                initial_sync = Some(m);
                            }
                        }
                        local.bridges.insert(channel.id.clone(), bridge);
                    }
                    if let Some(muted) = initial_sync {
                        let _ = events_cmd.send(BackendEvent::ChannelMuteChanged {
                            channel_id: channel.id,
                            muted,
                        });
                    }
                }
                Err(e) => {
                    error!("{e}");
                    let _ = events_cmd.send(BackendEvent::Error(e));
                }
            }
        }
        PwCommand::RemoveChannel(id) => {
            if let Some(bridge) = local_cmd.borrow_mut().bridges.remove(&id) {
                info!("removed PipeWire virtual channel '{}'", bridge.node_name);
                drop(bridge);
            }
        }
        PwCommand::RouteApp { app_id, channel_id } => {
            let Ok(pw_node_id) = app_id.0.parse::<u32>() else {
                warn!("invalid PipeWire node id: {}", app_id.0);
                return;
            };
            let target_name = channel_node_name(&channel_id);
            if let Some(meta) = local_cmd.borrow().default_metadata.as_ref() {
                meta.set_property(
                    pw_node_id,
                    "target.object",
                    Some("Spa:String"),
                    Some(&target_name),
                );
                info!("routed PipeWire stream {pw_node_id} -> {target_name}");
                if let Ok(mut guard) = shared_cmd.write()
                    && let Some(app) = guard.apps.get_mut(&pw_node_id)
                {
                    app.assigned_channel = Some(channel_id);
                    let _ = events_cmd.send(BackendEvent::AppUpdated(app.clone()));
                }
            } else {
                warn!("PipeWire default metadata not bound yet; cannot route {pw_node_id}");
            }
        }
        PwCommand::SetChannelTarget {
            channel_id,
            device_id,
        } => {
            let mut synced_mute: Option<bool> = None;
            {
                let mut local = local_cmd.borrow_mut();
                let os_mute = local
                    .source_nodes
                    .values()
                    .find(|s| s.node_name == device_id.0)
                    .and_then(|s| s.last_mute);

                let stream_node_id = if let Some(bridge) = local.bridges.get_mut(&channel_id) {
                    bridge.target_device = Some(device_id.clone());
                    if bridge.is_input
                        && let Some(m) = os_mute
                        && bridge.muted != m
                    {
                        bridge.muted = m;
                        if let Ok(mut strip) = bridge.dsp_strip.lock() {
                            strip.set_mute(m);
                        }
                        synced_mute = Some(m);
                    }
                    let target_stream = if bridge.is_input {
                        &bridge.capture_stream
                    } else {
                        &bridge.playback_stream
                    };
                    Some(target_stream.node_id())
                } else {
                    None
                };

                if let (Some(stream_node_id), Some(meta)) =
                    (stream_node_id, local.default_metadata.as_ref())
                    && stream_node_id != pw::constants::ID_ANY
                {
                    meta.set_property(
                        stream_node_id,
                        "target.object",
                        Some("Spa:String"),
                        Some(&device_id.0),
                    );
                    info!(
                        "retargeted channel '{}' (stream node {}) -> '{}'",
                        channel_id, stream_node_id, device_id
                    );
                }

                if let Some(m) = synced_mute
                    && let Some(virt_name) = local
                        .bridges
                        .get(&channel_id)
                        .map(|b| b.node_name.clone())
                {
                    apply_mute_to_source_nodes(&mut local, Some(&device_id), &virt_name, m);
                }
            }

            if let Some(muted) = synced_mute {
                let _ = events_cmd.send(BackendEvent::ChannelMuteChanged { channel_id, muted });
            }
        }
        PwCommand::SetChannelVolume {
            channel_id,
            volume_db,
        } => {
            if let Some(bridge) = local_cmd.borrow().bridges.get(&channel_id)
                && let Ok(mut strip) = bridge.dsp_strip.lock()
            {
                strip.set_volume_db(volume_db);
            }
        }
        PwCommand::SetChannelMute { channel_id, muted } => {
            let mut local = local_cmd.borrow_mut();
            let sync_target = if let Some(bridge) = local.bridges.get_mut(&channel_id) {
                bridge.muted = muted;
                if let Ok(mut strip) = bridge.dsp_strip.lock() {
                    strip.set_mute(muted);
                }
                bridge
                    .is_input
                    .then(|| (bridge.target_device.clone(), bridge.node_name.clone()))
            } else {
                None
            };
            if let Some((target_dev, virt_name)) = sync_target {
                apply_mute_to_source_nodes(&mut local, target_dev.as_ref(), &virt_name, muted);
            }
        }
        PwCommand::UpdateChannelDsp { channel_id, dsp } => {
            if let Some(bridge) = local_cmd.borrow().bridges.get(&channel_id) {
                bridge
                    .mic_monitor_enabled
                    .store(dsp.mic_monitor, Ordering::Relaxed);
                if let Ok(mut strip) = bridge.dsp_strip.lock() {
                    strip.update_dsp(&dsp);
                }
            }
        }
        PwCommand::Shutdown => {
            info!("shutting down PipeWire mainloop");
            let mut local = local_cmd.borrow_mut();
            local.bridges.clear();
            local.source_nodes.clear();
            mainloop_cmd.quit();
        }
    });

    let _ = ready_tx.send(Ok(()));
    mainloop.run();
}
