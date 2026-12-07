use iced::widget::{button, column, container, row, rule, scrollable, text, Space};
use iced::{Alignment, Element, Length};
use sound_master_core::AppStateSnapshot;

use crate::message::Message;
use crate::theme::{
    primary_button, subtle_button, surface_card, ACCENT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::widgets::{nordic_dropdown, nordic_input, nordic_toggle};
use crate::SoundMasterApp;

pub fn view_routing_focus<'a>(
    app: &'a SoundMasterApp,
    snap: &'a AppStateSnapshot,
) -> Element<'a, Message> {
    let output_channels: Vec<String> = snap
        .channels
        .iter()
        .filter(|c| !c.kind.is_input())
        .map(|c| c.name.clone())
        .collect();

    let mut active_list = column![
        text("Active Audio Streams").size(16).color(TEXT_PRIMARY),
        text("Assign running applications to virtual channels. Assignments are automatically saved as persistent rules.")
            .size(12)
            .color(TEXT_SECONDARY),
    ]
    .spacing(8);

    if snap.apps.is_empty() {
        active_list = active_list.push(
            text("No active audio applications detected.")
                .size(13)
                .color(TEXT_MUTED),
        );
    } else {
        for a in &snap.apps {
            let current_ch = a
                .assigned_channel
                .as_ref()
                .and_then(|id| snap.channels.iter().find(|c| &c.id == id))
                .map(|c| c.name.clone());
            let app_id = a.id.clone();

            active_list = active_list.push(
                container(
                    row![
                        column![
                            text(&a.name).size(14).color(TEXT_PRIMARY),
                            text(&a.binary_name).size(11).color(TEXT_MUTED),
                        ]
                        .spacing(2),
                        Space::new().width(Length::Fill),
                        nordic_dropdown(
                            output_channels.clone(),
                            current_ch,
                            "Select channel...",
                            170,
                            12.0,
                            move |ch_name| Message::RouteAppDropdown(app_id.clone(), ch_name),
                        ),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(10)
                .style(surface_card),
            );
        }
    }

    let mut rules_list = column![
        text("Persistent Routing Rules").size(16).color(TEXT_PRIMARY),
        row![
            nordic_input(
                "Binary or app name (e.g. obs, vlc)...",
                &app.new_rule_binary,
                Length::Fill,
                Message::NewRuleBinaryChanged,
                Message::AddRoutingRule,
            ),
            nordic_dropdown(
                output_channels,
                app.new_rule_channel.clone(),
                "Channel",
                150,
                12.0,
                Message::NewRuleChannelChanged,
            ),
            button(text("Add Rule").size(12))
                .padding([6, 10])
                .on_press(Message::AddRoutingRule)
                .style(primary_button),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    for r in &snap.routing_rules {
        let ch_label = snap
            .channels
            .iter()
            .find(|c| c.id == r.channel_id)
            .map(|c| c.name.as_str())
            .unwrap_or(&r.channel_id.0);
        rules_list = rules_list.push(
            container(
                row![
                    text(&r.binary_match).size(13).color(TEXT_PRIMARY),
                    text("→").size(13).color(TEXT_MUTED),
                    text(ch_label).size(13).color(ACCENT),
                    Space::new().width(Length::Fill),
                    button(text("Remove").size(11))
                        .padding([4, 9])
                        .on_press(Message::DeleteRoutingRule(r.binary_match.clone()))
                        .style(subtle_button),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .style(surface_card),
        );
    }

    let mut auto_profile_section = column![
        row![
            text("Auto-Profile Rules").size(16).color(TEXT_PRIMARY),
            Space::new().width(12),
            nordic_toggle(
                if snap.auto_profile_enabled {
                    "Enabled"
                } else {
                    "Disabled"
                },
                snap.auto_profile_enabled,
                Message::ToggleAutoProfile,
            ),
        ]
        .align_y(Alignment::Center),
        text("Automatically switch to a target profile when a matching game or app starts playing audio, and revert when it exits.")
            .size(12)
            .color(TEXT_SECONDARY),
        row![
            nordic_input(
                "Game or app binary (e.g. cs2, obs)...",
                &app.new_auto_profile_binary,
                Length::Fill,
                Message::NewAutoProfileBinaryChanged,
                Message::AddAutoProfileRule,
            ),
            nordic_dropdown(
                snap.profile_names.clone(),
                app.new_auto_profile_target.clone(),
                "Profile",
                150,
                12.0,
                Message::NewAutoProfileTargetChanged,
            ),
            button(text("Add Auto-Profile").size(12))
                .padding([6, 10])
                .on_press(Message::AddAutoProfileRule)
                .style(primary_button),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    for r in &snap.auto_profile_rules {
        auto_profile_section = auto_profile_section.push(
            container(
                row![
                    text(&r.binary_match).size(13).color(TEXT_PRIMARY),
                    text("→").size(13).color(TEXT_MUTED),
                    text(&r.profile_name).size(13).color(ACCENT),
                    Space::new().width(Length::Fill),
                    button(text("Remove").size(11))
                        .padding([4, 9])
                        .on_press(Message::DeleteAutoProfileRule(r.binary_match.clone()))
                        .style(subtle_button),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .style(surface_card),
        );
    }

    scrollable(
        column![
            active_list,
            rule::horizontal(1),
            rules_list,
            rule::horizontal(1),
            auto_profile_section,
        ]
        .spacing(16),
    )
    .height(Length::Fill)
    .into()
}
