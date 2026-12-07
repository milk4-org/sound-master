use iced::widget::{button, column, container, row, rule, scrollable, text, Space};
use iced::{Alignment, Element, Length};
use sound_master_core::AppStateSnapshot;

use crate::message::Message;
use crate::theme::{subtle_button, surface_card, TEXT_MUTED, TEXT_PRIMARY};
use crate::widgets::dynamics_controls;
use crate::SoundMasterApp;

pub fn view_mic_card<'a>(
    app: &'a SoundMasterApp,
    snap: &'a AppStateSnapshot,
) -> Element<'a, Message> {
    let Some(ch) = app
        .selected_channel_ref()
        .or_else(|| snap.channels.iter().find(|c| c.kind.is_input()))
    else {
        return container(text("No channel selected.").color(TEXT_MUTED))
            .padding(14)
            .style(surface_card)
            .into();
    };

    container(
        column![
            row![
                text(&ch.name).size(15).color(TEXT_PRIMARY),
                Space::new().width(Length::Fill),
                button(text("Reset").size(11))
                    .padding([3, 8])
                    .on_press(Message::ResetDynamics)
                    .style(subtle_button),
            ]
            .align_y(Alignment::Center),
            rule::horizontal(1),
            scrollable(dynamics_controls(ch, false)).height(Length::Fill),
        ]
        .spacing(8),
    )
    .padding(14)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(surface_card)
    .into()
}
