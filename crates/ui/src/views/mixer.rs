use iced::widget::{
    button, column, container, mouse_area, progress_bar, row, scrollable, slider, text, Space,
};
use iced::{Alignment, Element, Length, Padding};
use sound_master_core::{AppStateSnapshot, DeviceDirection, VirtualChannel};

use crate::message::{ConfirmAction, Message};
use crate::theme::{
    banner_container, channel_card, chip_container, danger_button, nordic_meter, nordic_slider,
    subtle_button, ACCENT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::views::{eq, mic};
use crate::widgets::{confirm_delete_btn, nordic_dropdown};
use crate::SoundMasterApp;

pub fn view_mixer_dashboard<'a>(
    app: &'a SoundMasterApp,
    snap: &'a AppStateSnapshot,
) -> Element<'a, Message> {
    let strips = view_channel_strips(app, snap);
    let stacked = app.window_size.width < 1020.0;
    let lower: Element<'a, Message> = if stacked {
        column![
            container(eq::view_eq_module(app, snap, 220.0, false))
                .width(Length::Fill)
                .height(Length::FillPortion(6)),
            container(mic::view_mic_card(app, snap))
                .width(Length::Fill)
                .height(Length::FillPortion(4)),
        ]
        .spacing(10)
        .height(Length::Fill)
        .into()
    } else {
        row![
            container(eq::view_eq_module(app, snap, 220.0, false))
                .width(Length::FillPortion(7))
                .height(Length::Fill),
            container(mic::view_mic_card(app, snap))
                .width(Length::FillPortion(3))
                .height(Length::Fill),
        ]
        .spacing(12)
        .height(Length::Fill)
        .into()
    };

    let mut layout = column![strips].spacing(10).height(Length::Fill);

    if let Some(drag) = &app.dragging_app {
        let drag_bar = container(
            row![
                text(format!(
                    "Dragging '{}' — release over any output channel card to route (Esc to cancel)",
                    drag.name
                ))
                .size(12)
                .color(TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                button(text("Cancel").size(11))
                    .on_press(Message::CancelDrag)
                    .style(subtle_button),
            ]
            .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .style(banner_container(false));
        layout = layout.push(drag_bar);
    }

    layout.push(lower).into()
}

fn view_channel_strips<'a>(
    app: &'a SoundMasterApp,
    snap: &'a AppStateSnapshot,
) -> Element<'a, Message> {
    let mut strips = row![].spacing(10);
    for ch in &snap.channels {
        strips = strips.push(view_channel_card(app, snap, ch));
    }

    let padded = container(strips).padding(Padding {
        top: 0.0,
        right: 4.0,
        bottom: 14.0,
        left: 0.0,
    });

    scrollable(padded)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new()
                .width(6)
                .scroller_width(6)
                .margin(2),
        ))
        .width(Length::Fill)
        .into()
}

fn view_channel_card<'a>(
    app: &'a SoundMasterApp,
    snap: &'a AppStateSnapshot,
    ch: &'a VirtualChannel,
) -> Element<'a, Message> {
    let is_selected = app.selected_channel.as_ref() == Some(&ch.id);
    let is_hovered_drop = app.dragging_app.is_some()
        && !ch.kind.is_input()
        && app.hovered_channel.as_ref() == Some(&ch.id);

    let meter = app.meters.get(&ch.id).copied().unwrap_or_default();
    let meter_norm = ((meter.peak_l_db.max(meter.peak_r_db) + 60.0) / 60.0).clamp(0.0, 1.0);

    let matching_dir = if ch.kind.is_input() {
        DeviceDirection::Input
    } else {
        DeviceDirection::Output
    };
    let device_options: Vec<String> = snap
        .devices
        .iter()
        .filter(|d| d.direction == matching_dir)
        .map(|d| d.description.clone())
        .collect();
    let selected_dev = ch
        .target_device
        .as_ref()
        .and_then(|id| snap.devices.iter().find(|d| &d.id == id))
        .map(|d| d.description.clone());

    let preset_tag = ch.dsp.active_preset.as_deref().unwrap_or("Custom EQ");

    let mut header_row = row![
        column![
            text(&ch.name)
                .size(15)
                .color(if is_selected { ACCENT } else { TEXT_PRIMARY }),
            text(preset_tag).size(10).color(TEXT_MUTED),
        ]
        .spacing(1),
        Space::new().width(Length::Fill),
    ]
    .align_y(Alignment::Center);

    if ch.kind.is_removable() {
        let confirming = app.pending_confirm == Some(ConfirmAction::RemoveChannel(ch.id.clone()));
        header_row = header_row.push(confirm_delete_btn(
            confirming,
            Message::RequestRemoveChannel(ch.id.clone()),
        ));
    }

    let ch_vol = ch.id.clone();
    let ch_commit = ch.id.clone();
    let ch_mute = ch.id.clone();
    let ch_dev = ch.id.clone();

    let mute_btn = button(text(if ch.muted { "Muted" } else { "Mute" }).size(11))
        .padding([4, 9])
        .on_press(Message::ToggleMute(ch_mute, !ch.muted))
        .style(if ch.muted {
            danger_button
        } else {
            subtle_button
        });

    let mut apps_row = row![].spacing(6);
    let assigned: Vec<_> = snap
        .apps
        .iter()
        .filter(|a| a.assigned_channel.as_ref() == Some(&ch.id))
        .collect();

    if assigned.is_empty() {
        let hint = if is_hovered_drop {
            "Drop app here"
        } else if ch.kind.is_input() {
            "Input channel"
        } else {
            "No apps routed"
        };
        apps_row = apps_row.push(
            text(hint)
                .size(11)
                .color(if is_hovered_drop { ACCENT } else { TEXT_MUTED }),
        );
    } else {
        for a in assigned.into_iter().take(3) {
            let is_dragging_this = app.dragging_app.as_ref().is_some_and(|d| d.id == a.id);
            let chip = mouse_area(
                container(text(&a.name).size(11).color(TEXT_PRIMARY))
                    .padding([3, 7])
                    .style(chip_container(is_dragging_this)),
            )
            .on_press(Message::StartDragApp(a.id.clone(), a.name.clone()));
            apps_row = apps_row.push(chip);
        }
    }

    let content = column![
        header_row,
        row![
            text(format!("{:+.1} dB", ch.volume_db))
                .size(12)
                .color(TEXT_SECONDARY),
            Space::new().width(Length::Fill),
            mute_btn,
        ]
        .align_y(Alignment::Center),
        slider(-60.0..=12.0, ch.volume_db, move |v| {
            Message::SetVolume(ch_vol.clone(), v)
        })
        .on_release(Message::CommitVolume(ch_commit))
        .step(0.5_f32)
        .style(nordic_slider),
        progress_bar(0.0..=1.0, meter_norm)
            .girth(6)
            .style(nordic_meter),
        nordic_dropdown(
            device_options,
            selected_dev,
            "Select device...",
            Length::Fill,
            11.0,
            move |d| Message::SetTargetDevice(ch_dev.clone(), d),
        ),
        scrollable(apps_row).direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::hidden(),
        )),
    ]
    .spacing(8);

    let card = container(content)
        .width(214)
        .padding(12)
        .style(channel_card(is_selected, is_hovered_drop));

    let select_id = ch.id.clone();
    if !ch.kind.is_input() {
        let enter_id = ch.id.clone();
        let drop_id = ch.id.clone();
        mouse_area(card)
            .on_press(Message::SelectChannel(select_id))
            .on_enter(Message::HoverChannel(Some(enter_id)))
            .on_exit(Message::HoverChannel(None))
            .on_release(Message::DropOnChannel(drop_id))
            .into()
    } else {
        mouse_area(card)
            .on_press(Message::SelectChannel(select_id))
            .into()
    }
}
