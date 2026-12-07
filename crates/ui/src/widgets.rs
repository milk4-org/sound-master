use std::ops::RangeInclusive;

use iced::widget::{button, checkbox, column, pick_list, row, rule, slider, text, text_input, Space};
use iced::{Alignment, Element, Length};
use sound_master_core::VirtualChannel;

use crate::message::Message;
use crate::theme::{
    danger_button, nordic_checkbox, nordic_menu, nordic_pick_list, nordic_slider,
    nordic_text_input, subtle_button, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub fn nordic_dropdown<'a>(
    options: Vec<String>,
    selected: Option<String>,
    placeholder: &'a str,
    width: impl Into<Length>,
    text_size: f32,
    on_select: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    pick_list(options, selected, on_select)
        .placeholder(placeholder)
        .text_size(text_size)
        .padding([5, 8])
        .style(nordic_pick_list)
        .menu_style(nordic_menu)
        .width(width)
        .into()
}

pub fn nordic_input<'a>(
    placeholder: &'a str,
    value: &'a str,
    width: impl Into<Length>,
    on_input: impl Fn(String) -> Message + 'a,
    on_submit: Message,
) -> Element<'a, Message> {
    text_input(placeholder, value)
        .on_input(on_input)
        .on_submit(on_submit)
        .size(12)
        .padding([6, 10])
        .style(nordic_text_input)
        .width(width)
        .into()
}

pub fn nordic_toggle<'a>(
    label: &'a str,
    checked: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    checkbox(checked)
        .label(label)
        .size(15)
        .text_size(12)
        .style(nordic_checkbox)
        .on_toggle(on_toggle)
        .into()
}

pub fn labeled_slider<'a>(
    label: &'a str,
    value_text: String,
    range: RangeInclusive<f32>,
    value: f32,
    step: f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    column![
        row![
            text(label).size(12).color(TEXT_SECONDARY),
            Space::new().width(Length::Fill),
            text(value_text).size(12).color(TEXT_PRIMARY),
        ],
        slider(range, value, on_change)
            .step(step)
            .style(nordic_slider),
    ]
    .spacing(4)
    .into()
}

pub fn confirm_delete_btn<'a>(
    confirming: bool,
    on_press: Message,
) -> Element<'a, Message> {
    button(text(if confirming { "Confirm?" } else { "×" }).size(11))
        .padding([3, 7])
        .on_press(on_press)
        .style(if confirming {
            danger_button
        } else {
            subtle_button
        })
        .into()
}

/// Shared AI Noise Cancellation, Noise Gate, Compressor, and Mic Monitor controls.
pub fn dynamics_controls<'a>(ch: &'a VirtualChannel, compact: bool) -> Element<'a, Message> {
    let mut col = column![
        nordic_toggle(
            "AI Noise Cancellation",
            ch.dsp.ai_denoiser.enabled,
            Message::ToggleAiDenoiser,
        ),
        labeled_slider(
            "Strength",
            format!("{:.0}%", ch.dsp.ai_denoiser.strength * 100.0),
            0.0..=1.0,
            ch.dsp.ai_denoiser.strength,
            0.05,
            Message::SetAiDenoiserStrength,
        ),
    ]
    .spacing(8);

    if ch.kind.is_input() {
        col = col.push(nordic_toggle(
            "Monitor Mic (Listen to Myself)",
            ch.dsp.mic_monitor,
            Message::ToggleMicMonitor,
        ));
    }

    col = col
        .push(rule::horizontal(1))
        .push(nordic_toggle(
            "Noise Gate",
            ch.dsp.gate.enabled,
            Message::ToggleGate,
        ))
        .push(labeled_slider(
            "Gate Threshold",
            format!("{:.0} dB", ch.dsp.gate.threshold_db),
            -70.0..=-10.0,
            ch.dsp.gate.threshold_db,
            1.0,
            Message::SetGateThreshold,
        ));

    if !compact {
        col = col.push(labeled_slider(
            "Gate Release",
            format!("{:.0} ms", ch.dsp.gate.release_ms),
            20.0..=500.0,
            ch.dsp.gate.release_ms,
            5.0,
            Message::SetGateRelease,
        ));
    }

    col = col
        .push(rule::horizontal(1))
        .push(nordic_toggle(
            "Compressor",
            ch.dsp.compressor.enabled,
            Message::ToggleCompressor,
        ))
        .push(labeled_slider(
            "Compressor Threshold",
            format!("{:.0} dB", ch.dsp.compressor.threshold_db),
            -40.0..=0.0,
            ch.dsp.compressor.threshold_db,
            1.0,
            Message::SetCompressorThreshold,
        ));

    if !compact {
        col = col.push(labeled_slider(
            "Compressor Ratio",
            format!("{:.1}:1", ch.dsp.compressor.ratio),
            1.0..=12.0,
            ch.dsp.compressor.ratio,
            0.5,
            Message::SetCompressorRatio,
        ));
    }

    col.align_x(Alignment::Start).into()
}
