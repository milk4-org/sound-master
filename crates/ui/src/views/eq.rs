use iced::widget::{button, canvas, column, container, row, scrollable, slider, text, Space};
use iced::{Alignment, Element, Length};
use sound_master_core::{AppStateSnapshot, ChannelKind, EqFilterType};
use sound_master_dsp::ParametricEq;

use crate::eq_canvas::{EqCanvasEvent, EqCanvasProgram};
use crate::message::{ConfirmAction, Message};
use crate::theme::{
    nordic_slider, preset_chip_button, primary_button, subtle_button, surface_card, ACCENT,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WARN,
};
use crate::widgets::{confirm_delete_btn, nordic_dropdown, nordic_input, nordic_toggle};
use crate::SoundMasterApp;

const FILTER_TYPES: [EqFilterType; 5] = [
    EqFilterType::Peak,
    EqFilterType::LowShelf,
    EqFilterType::HighShelf,
    EqFilterType::HighPass,
    EqFilterType::LowPass,
];

pub fn filter_label(ft: EqFilterType) -> &'static str {
    match ft {
        EqFilterType::Peak => "Peak",
        EqFilterType::LowShelf => "Low Shelf",
        EqFilterType::HighShelf => "High Shelf",
        EqFilterType::HighPass => "High Pass",
        EqFilterType::LowPass => "Low Pass",
    }
}

pub fn parse_filter_label(label: &str) -> EqFilterType {
    match label {
        "Low Shelf" => EqFilterType::LowShelf,
        "High Shelf" => EqFilterType::HighShelf,
        "High Pass" => EqFilterType::HighPass,
        "Low Pass" => EqFilterType::LowPass,
        _ => EqFilterType::Peak,
    }
}

pub fn view_eq_focus<'a>(
    app: &'a SoundMasterApp,
    snap: &'a AppStateSnapshot,
) -> Element<'a, Message> {
    let mut ch_tabs = row![text("Channel:").size(12).color(TEXT_SECONDARY)].spacing(8);
    for ch in &snap.channels {
        let active = app.selected_channel.as_ref() == Some(&ch.id);
        ch_tabs = ch_tabs.push(
            button(text(&ch.name).size(12))
                .on_press(Message::SelectChannel(ch.id.clone()))
                .style(preset_chip_button(active)),
        );
    }

    column![
        scrollable(ch_tabs.align_y(Alignment::Center)).direction(
            scrollable::Direction::Horizontal(scrollable::Scrollbar::hidden()),
        ),
        view_eq_module(app, snap, 340.0, true),
    ]
    .spacing(12)
    .height(Length::Fill)
    .into()
}

pub fn view_eq_module<'a>(
    app: &'a SoundMasterApp,
    snap: &'a AppStateSnapshot,
    canvas_height: f32,
    show_import_export: bool,
) -> Element<'a, Message> {
    let Some(ch) = app.selected_channel_ref() else {
        return container(text("Select a channel to edit EQ.").color(TEXT_SECONDARY))
            .padding(16)
            .style(surface_card)
            .into();
    };

    let max_boost = ParametricEq::max_boost_db(&ch.dsp.eq_bands, 48_000.0);
    let effective_preamp = if ch.dsp.auto_preamp && ch.dsp.eq_enabled {
        -max_boost
    } else {
        ch.dsp.preamp_db
    };
    let net_peak = max_boost + effective_preamp;
    let clipping_risk = ch.dsp.eq_enabled && net_peak > 0.5;

    let reset_target = ch
        .dsp
        .active_preset
        .as_deref()
        .or_else(|| app.last_loaded_preset.get(&ch.id).map(String::as_str))
        .filter(|name| {
            snap.eq_presets
                .iter()
                .any(|p| p.name == *name && p.applies_to_channel(ch.kind))
        });

    let reset_label = match reset_target {
        Some(name) if name != "Flat" => format!("Reset ({name})"),
        _ => "Reset Flat".to_string(),
    };

    let preamp_label: Element<'a, Message> = if clipping_risk {
        text(format!("Clipping risk (+{net_peak:.1} dB)"))
            .size(11)
            .color(WARN)
            .into()
    } else {
        text(format!("Pre-Amp: {effective_preamp:+.1} dB"))
            .size(11)
            .color(TEXT_SECONDARY)
            .into()
    };

    let mut actions = row![
        preamp_label,
        button(text(reset_label).size(11))
            .padding([4, 9])
            .on_press(Message::ResetSelectedPreset)
            .style(subtle_button),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if show_import_export {
        actions = actions
            .push(
                button(text("Import AutoEQ / JSON").size(11))
                    .padding([4, 9])
                    .on_press(Message::ImportPresetClicked)
                    .style(subtle_button),
            )
            .push(
                button(text("Export").size(11))
                    .padding([4, 9])
                    .on_press(Message::ExportPresetClicked)
                    .style(subtle_button),
            );
    }

    let toggles = row![
        nordic_toggle("Enabled", ch.dsp.eq_enabled, Message::ToggleEqEnabled),
        nordic_toggle(
            "Auto Pre-Amp",
            ch.dsp.auto_preamp,
            Message::ToggleAutoPreamp,
        ),
        nordic_toggle("Spectrum", app.show_spectrum, Message::ToggleSpectrum),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let top_row: Element<'a, Message> = if app.window_size.width < 1220.0 {
        column![
            row![
                text(format!("{} — Parametric EQ", ch.name))
                    .size(15)
                    .color(TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                actions,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            toggles,
        ]
        .spacing(6)
        .into()
    } else {
        row![
            text(format!("{} — Parametric EQ", ch.name))
                .size(15)
                .color(TEXT_PRIMARY),
            Space::new().width(8),
            toggles,
            Space::new().width(Length::Fill),
            actions,
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    };

    let preset_heading = match ch.kind {
        ChannelKind::Mic | ChannelKind::Chat => "Voice Presets:",
        _ => "Presets:",
    };
    let mut preset_row = row![text(preset_heading).size(12).color(TEXT_SECONDARY)].spacing(6);
    for p in snap
        .eq_presets
        .iter()
        .filter(|p| p.applies_to_channel(ch.kind))
    {
        let active = ch.dsp.active_preset.as_deref() == Some(p.name.as_str());
        preset_row = preset_row.push(
            button(text(&p.name).size(11))
                .padding([4, 9])
                .on_press(Message::LoadEqPreset(p.name.clone()))
                .style(preset_chip_button(active)),
        );
        if !p.built_in && show_import_export {
            let confirming = app.pending_confirm == Some(ConfirmAction::DeletePreset(p.name.clone()));
            preset_row = preset_row.push(confirm_delete_btn(
                confirming,
                Message::RequestDeletePreset(p.name.clone()),
            ));
        }
    }

    let preset_bar = row![
        scrollable(
            container(preset_row.align_y(Alignment::Center)).padding(iced::Padding {
                top: 0.0,
                right: 4.0,
                bottom: 10.0,
                left: 0.0,
            }),
        )
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(1),
        ))
        .width(Length::Fill),
        nordic_input(
            "Save preset as...",
            &app.new_preset_name,
            135,
            Message::NewPresetNameChanged,
            Message::SaveEqPreset,
        ),
        button(text("Save Preset").size(11))
            .padding([5, 10])
            .on_press(Message::SaveEqPreset)
            .style(primary_button),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let spectrum_db = app
        .show_spectrum
        .then(|| app.meters.get(&ch.id).map(|m| m.spectrum_db))
        .flatten();

    let eq_widget: Element<'a, EqCanvasEvent> = canvas(EqCanvasProgram {
        bands: &ch.dsp.eq_bands,
        enabled: ch.dsp.eq_enabled,
        preamp_db: effective_preamp,
        selected_band: app.selected_band,
        spectrum_db,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into();
    let eq_widget: Element<'a, Message> = eq_widget.map(Message::EqCanvas);

    let band_controls: Element<'a, Message> = if let Some(b) = ch.dsp.eq_bands.get(app.selected_band) {
        let filter_labels: Vec<String> = FILTER_TYPES
            .iter()
            .map(|f| filter_label(*f).to_string())
            .collect();
        let current_filter = Some(filter_label(b.filter_type).to_string());

        let mut bar = row![
            text(format!("Band {}", app.selected_band + 1))
                .size(12)
                .color(ACCENT),
            nordic_toggle("Active", b.enabled, Message::ToggleSelectedBandEnabled),
            nordic_dropdown(
                filter_labels,
                current_filter,
                "Filter",
                105,
                12.0,
                Message::SetSelectedBandFilter,
            ),
            text(format!("Freq: {:.0} Hz", b.freq_hz))
                .size(11)
                .color(TEXT_SECONDARY),
            slider(20.0..=20_000.0, b.freq_hz, Message::SetSelectedBandFreq)
                .step(10.0_f32)
                .style(nordic_slider)
                .width(105),
            text(format!("Gain: {:+.1} dB", b.gain_db))
                .size(11)
                .color(TEXT_SECONDARY),
            slider(-15.0..=15.0, b.gain_db, Message::SetSelectedBandGain)
                .step(0.5_f32)
                .style(nordic_slider)
                .width(90),
            text(format!("Q: {:.2}", b.q))
                .size(11)
                .color(TEXT_SECONDARY),
            slider(0.2..=12.0, b.q, Message::SetSelectedBandQ)
                .step(0.05_f32)
                .style(nordic_slider)
                .width(80),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        if !ch.dsp.auto_preamp {
            bar = bar
                .push(
                    text(format!("Pre: {:+.1} dB", ch.dsp.preamp_db))
                        .size(11)
                        .color(TEXT_SECONDARY),
                )
                .push(
                    slider(-18.0..=12.0, ch.dsp.preamp_db, Message::SetManualPreamp)
                        .step(0.5_f32)
                        .style(nordic_slider)
                        .width(80),
                );
        }

        scrollable(bar)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::hidden(),
            ))
            .into()
    } else {
        text("Double-click the graph to add an EQ band.")
            .size(12)
            .color(TEXT_MUTED)
            .into()
    };

    let hint = text(
        "Drag nodes for Freq/Gain · Scroll wheel for Q · Double-click to add band · Right-click node to remove",
    )
    .size(10)
    .color(TEXT_MUTED);

    let _ = canvas_height;
    container(
        column![top_row, preset_bar, eq_widget, band_controls, hint]
            .spacing(8)
            .height(Length::Fill),
    )
    .padding(14)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(surface_card)
    .into()
}
