use iced::widget::{button, column, container, row, rule, scrollable, text, Space};
use iced::{Alignment, Element, Length};
use sound_master_core::{AppConfig, AppStateSnapshot, DeviceDirection};
use sound_master_ipc::default_socket_path;

use crate::message::{ConfirmAction, Message};
use crate::theme::{
    chip_container, danger_button, primary_button, subtle_button, surface_card, ACCENT, SUCCESS,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WARN,
};
use crate::widgets::{nordic_dropdown, nordic_toggle};
use crate::SoundMasterApp;

fn setting_row<'a>(
    title: &'a str,
    subtitle: &'a str,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    row![
        column![
            text(title).size(13).color(TEXT_PRIMARY),
            text(subtitle).size(11.5).color(TEXT_SECONDARY),
        ]
        .spacing(3)
        .width(Length::Fill),
        control,
    ]
    .spacing(16)
    .align_y(Alignment::Center)
    .into()
}

fn shortcut_row<'a>(desc: &'a str, keys: &'a str) -> Element<'a, Message> {
    row![
        text(desc)
            .size(12)
            .color(TEXT_SECONDARY)
            .width(Length::Fill),
        container(text(keys).size(11).color(ACCENT))
            .padding([3, 9])
            .style(chip_container(false)),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

pub fn view_settings<'a>(
    app: &'a SoundMasterApp,
    snap: &'a AppStateSnapshot,
) -> Element<'a, Message> {
    let output_devices: Vec<String> = snap
        .devices
        .iter()
        .filter(|d| d.direction == DeviceDirection::Output)
        .map(|d| d.description.clone())
        .collect();
    let input_devices: Vec<String> = snap
        .devices
        .iter()
        .filter(|d| d.direction == DeviceDirection::Input)
        .map(|d| d.description.clone())
        .collect();

    let current_out = snap
        .channels
        .iter()
        .find(|c| !c.kind.is_input())
        .and_then(|c| c.target_device.as_ref())
        .and_then(|id| snap.devices.iter().find(|d| &d.id == id))
        .map(|d| d.description.clone());

    let current_in = snap
        .channels
        .iter()
        .find(|c| c.kind.is_input())
        .and_then(|c| c.target_device.as_ref())
        .and_then(|id| snap.devices.iter().find(|d| &d.id == id))
        .map(|d| d.description.clone());

    let all_auto_preamp = !snap.channels.is_empty()
        && snap.channels.iter().all(|c| c.dsp.auto_preamp);
    let any_muted = snap.channels.iter().any(|c| c.muted);

    // Card 1: Audio & Devices
    let audio_card = container(
        column![
            text("Audio & Devices").size(15).color(TEXT_PRIMARY),
            rule::horizontal(1),
            setting_row(
                "Default Output Device",
                "Speakers or headphones used by all output channels (Game, Chat, Media, Aux).",
                nordic_dropdown(
                    output_devices,
                    current_out,
                    "Select output...",
                    240,
                    12.0,
                    Message::ApplyOutputDeviceAll,
                ),
            ),
            setting_row(
                "Microphone",
                "Input device used by the Mic channel and AI Noise Cancellation.",
                nordic_dropdown(
                    input_devices,
                    current_in,
                    "Select microphone...",
                    240,
                    12.0,
                    Message::ApplyInputDeviceMic,
                ),
            ),
            setting_row(
                "Prevent EQ Clipping (Auto Pre-Amp)",
                "Automatically lowers gain when EQ bands are boosted to prevent distortion.",
                nordic_toggle(
                    if all_auto_preamp { "On" } else { "Off" },
                    all_auto_preamp,
                    Message::SetAllAutoPreamp,
                ),
            ),
            setting_row(
                "Muted Channels",
                "Unmute all channels at once if audio is accidentally silenced.",
                if any_muted {
                    button(text("Unmute All").size(12))
                        .padding([6, 12])
                        .on_press(Message::UnmuteAllChannels)
                        .style(primary_button)
                        .into()
                } else {
                    text("All channels active")
                        .size(12)
                        .color(SUCCESS)
                        .into()
                },
            ),
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(surface_card);

    // Card 2: Startup & Interface
    let in_flatpak = crate::autostart::is_flatpak();
    let ui_card = container(
        column![
            text("Startup & Interface").size(15).color(TEXT_PRIMARY),
            rule::horizontal(1),
            setting_row(
                "Run Audio Service at Login",
                if in_flatpak {
                    "Started automatically inside the Flatpak sandbox whenever Sound Master launches."
                } else {
                    "Starts the background audio engine automatically so channels, EQ, and mic filtering are always ready."
                },
                if in_flatpak {
                    text("Managed by Flatpak")
                        .size(12)
                        .color(TEXT_MUTED)
                        .into()
                } else {
                    nordic_toggle(
                        if app.daemon_autostart { "On" } else { "Off" },
                        app.daemon_autostart,
                        Message::ToggleDaemonAutostart,
                    )
                },
            ),
            setting_row(
                "Open Window & Tray Icon at Login",
                if in_flatpak {
                    "Configure login autostart in your desktop environment's Startup Applications settings."
                } else {
                    "Automatically launches the Sound Master app and system tray icon when you sign in."
                },
                if in_flatpak {
                    text("System Settings")
                        .size(12)
                        .color(TEXT_MUTED)
                        .into()
                } else {
                    nordic_toggle(
                        if app.tray_autostart { "On" } else { "Off" },
                        app.tray_autostart,
                        Message::ToggleTrayAutostart,
                    )
                },
            ),
            setting_row(
                "EQ Spectrum Overlay",
                "Show real-time 24-band frequency bars behind the Parametric EQ curve.",
                nordic_toggle(
                    if app.show_spectrum { "Visible" } else { "Hidden" },
                    app.show_spectrum,
                    Message::ToggleSpectrum,
                ),
            ),
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(surface_card);

    // Card 3: Configuration & Recovery
    let config_path = AppConfig::default_path();
    let confirming_reset = app.pending_confirm == Some(ConfirmAction::ResetAllDefaults);
    let config_card = container(
        column![
            text("Configuration & Recovery").size(15).color(TEXT_PRIMARY),
            rule::horizontal(1),
            setting_row(
                "Settings & Presets Folder",
                "Where your profiles, custom EQ presets, and app routing rules are stored.",
                row![
                    text(config_path.display().to_string())
                        .size(11)
                        .color(TEXT_MUTED),
                    button(text("Open Folder").size(11))
                        .padding([5, 10])
                        .on_press(Message::OpenConfigFolder)
                        .style(subtle_button),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .into(),
            ),
            setting_row(
                "Reset to Defaults",
                "Restore default channels, EQ presets, and routing rules (undoable with Ctrl+Z).",
                button(
                    text(if confirming_reset {
                        "Confirm Reset?"
                    } else {
                        "Reset All Defaults"
                    })
                    .size(12),
                )
                .padding([6, 12])
                .on_press(Message::RequestResetAllDefaults)
                .style(if confirming_reset {
                    danger_button
                } else {
                    subtle_button
                })
                .into(),
            ),
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(surface_card);

    // Card 4 (Bottom split): Audio Service + Keyboard Shortcuts
    let sock = default_socket_path();
    let daemon_card = container(
        column![
            row![
                text("Audio Service").size(14).color(TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                button(text("Sync State").size(11))
                    .padding([4, 9])
                    .on_press(Message::RefreshDaemonState)
                    .style(subtle_button),
            ]
            .align_y(Alignment::Center),
            rule::horizontal(1),
            text(format!(
                "Status: {} ({})",
                if app.connected { "Connected" } else { "Offline" },
                snap.backend_name
            ))
            .size(12)
            .color(if app.connected { SUCCESS } else { WARN }),
            text(format!("IPC Socket: {}", sock.display()))
                .size(11)
                .color(TEXT_SECONDARY),
            text(format!(
                "{} channels · {} devices · {} EQ presets",
                snap.channels.len(),
                snap.devices.len(),
                snap.eq_presets.len()
            ))
            .size(11)
            .color(TEXT_MUTED),
        ]
        .spacing(8),
    )
    .padding(14)
    .width(Length::FillPortion(4))
    .style(surface_card);

    let shortcuts_card = container(
        column![
            text("Keyboard Shortcuts").size(14).color(TEXT_PRIMARY),
            rule::horizontal(1),
            shortcut_row("Undo last change", "Ctrl+Z"),
            shortcut_row("Redo change", "Ctrl+Y / Ctrl+Shift+Z"),
            shortcut_row("Switch views (Mixer, EQ, Routing, Settings)", "Ctrl+1 – Ctrl+4"),
            shortcut_row("Cancel drag or confirmation", "Esc"),
        ]
        .spacing(8),
    )
    .padding(14)
    .width(Length::FillPortion(6))
    .style(surface_card);

    let stacked = app.window_size.width < 1020.0;
    let bottom_cards: Element<'a, Message> = if stacked {
        column![
            daemon_card.width(Length::Fill),
            shortcuts_card.width(Length::Fill),
        ]
        .spacing(12)
        .into()
    } else {
        row![
            daemon_card.width(Length::FillPortion(4)),
            shortcuts_card.width(Length::FillPortion(6)),
        ]
        .spacing(12)
        .into()
    };

    scrollable(
        column![audio_card, ui_card, config_card, bottom_cards].spacing(10),
    )
    .height(Length::Fill)
    .into()
}
