use iced::widget::{button, column, container, row, rule, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Font, Length};

use crate::icons;
use crate::message::{ConfirmAction, Message, NavSection};
use crate::theme::{
    brand_link_button, primary_button, rail_button, rail_container, subtle_button, support_button,
    ACCENT, SUCCESS, TEXT_PRIMARY, TEXT_SECONDARY, WARN,
};
use crate::widgets::{confirm_delete_btn, nordic_dropdown, nordic_input};
use crate::SoundMasterApp;

const MILK4_URL: &str = "https://milk4.org/";
const GITHUB_URL: &str = "https://github.com/milk4-org/sound-master";
const SUPPORT_HEART_COLOR: Color = Color::from_rgb(0.859, 0.380, 0.635); // #DB61A2

pub fn view_nav_rail(app: &SoundMasterApp) -> Element<'_, Message> {
    let compact = app.window_size.width < 1040.0;
    let items: [(NavSection, &str); 4] = [
        (NavSection::Mixer, "Mixer"),
        (NavSection::Eq, "Parametric EQ"),
        (NavSection::Routing, "App Routing"),
        (NavSection::Settings, "Settings"),
    ];

    let backend_name = app
        .snapshot
        .as_ref()
        .map(|s| s.backend_name.as_str())
        .unwrap_or("Offline");
    let status_color = if app.connected { SUCCESS } else { WARN };

    let brand: Element<'_, Message> = if compact {
        container(
            column![
                icons::logo(22.0, ACCENT),
                text(if app.connected { "ON" } else { "OFF" })
                    .size(9)
                    .color(status_color),
            ]
            .spacing(4)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding([6, 0])
        .into()
    } else {
        let status_dot = container(Space::new())
            .width(6)
            .height(6)
            .style(move |_theme| container::Style {
                background: Some(Background::Color(status_color)),
                border: Border {
                    radius: 3.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        let status_pill = container(
            row![
                status_dot,
                text(backend_name)
                    .size(11)
                    .color(if app.connected { TEXT_SECONDARY } else { WARN }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding([4, 8])
        .style(|_theme| container::Style {
            background: Some(Background::Color(crate::theme::BG_SURFACE)),
            border: Border {
                color: crate::theme::BORDER_SUBTLE,
                width: 1.0,
                radius: crate::theme::RADIUS_CONTROL.into(),
            },
            ..Default::default()
        });

        container(
            column![
                row![
                    icons::logo(20.0, ACCENT),
                    text("Sound Master").size(14).color(TEXT_PRIMARY),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                status_pill,
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([6, 2])
        .into()
    };

    let mut col = column![brand, rule::horizontal(1)].spacing(6);

    for (sec, label) in items {
        let active = app.nav == sec;
        let icon_color = if active { ACCENT } else { TEXT_SECONDARY };
        let icon = match sec {
            NavSection::Mixer => icons::mixer(16.0, icon_color),
            NavSection::Eq => icons::eq(16.0, icon_color),
            NavSection::Routing => icons::routing(16.0, icon_color),
            NavSection::Settings => icons::settings(16.0, icon_color),
        };
        let btn_content: Element<'_, Message> = if compact {
            container(icon)
                .width(Length::Fill)
                .center_x(Length::Fill)
                .into()
        } else {
            row![
                icon,
                text(label)
                    .size(13)
                    .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .into()
        };
        col = col.push(
            button(btn_content)
                .width(Length::Fill)
                .padding(if compact { [10, 0] } else { [9, 10] })
                .on_press(Message::Navigate(sec))
                .style(rail_button(active)),
        );
    }

    let community_actions: Element<'_, Message> = if compact {
        let github_btn = button(
            container(icons::github(16.0, TEXT_PRIMARY))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 0])
        .on_press(Message::OpenExternalUrl(GITHUB_URL))
        .style(support_button);

        let support_btn = button(
            container(icons::support(16.0, SUPPORT_HEART_COLOR))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .width(Length::Fill)
        .padding([10, 0])
        .on_press(Message::SupportClicked)
        .style(support_button);

        column![github_btn, support_btn].spacing(6).into()
    } else {
        let github_btn = button(
            container(
                row![
                    icons::github(13.0, TEXT_PRIMARY),
                    text("GitHub").size(11).color(TEXT_PRIMARY),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .center_x(Length::Fill),
        )
        .width(Length::FillPortion(1))
        .padding([7, 4])
        .on_press(Message::OpenExternalUrl(GITHUB_URL))
        .style(support_button);

        let support_btn = button(
            container(
                row![
                    icons::support(13.0, SUPPORT_HEART_COLOR),
                    text("Support").size(11).color(TEXT_PRIMARY),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .center_x(Length::Fill),
        )
        .width(Length::FillPortion(1))
        .padding([7, 4])
        .on_press(Message::SupportClicked)
        .style(support_button);

        row![github_btn, support_btn]
            .spacing(6)
            .width(Length::Fill)
            .into()
    };

    let milk4_footer: Element<'_, Message> = if compact {
        button(
            container(icons::milk4_glass(18.0, 24.0, TEXT_PRIMARY))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .width(Length::Fill)
        .padding([8, 0])
        .on_press(Message::OpenExternalUrl(MILK4_URL))
        .style(brand_link_button)
        .into()
    } else {
        let milk4_word = row![
            text("milk4")
                .size(17)
                .font(Font {
                    weight: iced::font::Weight::Semibold,
                    ..Font::with_name("Inter")
                })
                .color(TEXT_PRIMARY),
            text(".org").size(17).color(TEXT_SECONDARY),
        ]
        .spacing(0)
        .align_y(Alignment::Center);

        let milk4_logo = row![
            icons::milk4_glass(20.0, 26.0, TEXT_PRIMARY),
            column![icons::milk4_rule(76.0, 6.0), milk4_word].spacing(2),
        ]
        .spacing(9)
        .align_y(Alignment::Center);

        button(milk4_logo)
            .width(Length::Fill)
            .padding([8, 8])
            .on_press(Message::OpenExternalUrl(MILK4_URL))
            .style(brand_link_button)
            .into()
    };

    col = col
        .push(Space::new().height(4))
        .push(rule::horizontal(1))
        .push(Space::new().height(4))
        .push(community_actions)
        .push(Space::new().height(Length::Fill))
        .push(rule::horizontal(1))
        .push(milk4_footer);

    container(col)
        .width(if compact { 58 } else { 176 })
        .height(Length::Fill)
        .padding(if compact { [12, 6] } else { [12, 10] })
        .style(rail_container)
        .into()
}

pub fn view_header(app: &SoundMasterApp) -> Element<'_, Message> {
    let section_title = match app.nav {
        NavSection::Mixer => "Audio Mixer",
        NavSection::Eq => "Parametric Equalizer",
        NavSection::Routing => "Application Routing",
        NavSection::Settings => "System Settings",
    };

    let Some(snap) = &app.snapshot else {
        return row![text(section_title).size(17).color(TEXT_PRIMARY)]
            .align_y(Alignment::Center)
            .into();
    };

    let divider = || container(rule::vertical(1)).height(22).padding([0, 4]);

    // Group 1: Global History (Undo / Redo)
    let undo_btn = if snap.can_undo {
        button(text("Undo").size(11))
            .padding([5, 10])
            .on_press(Message::Undo)
            .style(subtle_button)
    } else {
        button(text("Undo").size(11))
            .padding([5, 10])
            .style(subtle_button)
    };
    let redo_btn = if snap.can_redo {
        button(text("Redo").size(11))
            .padding([5, 10])
            .on_press(Message::Redo)
            .style(subtle_button)
    } else {
        button(text("Redo").size(11))
            .padding([5, 10])
            .style(subtle_button)
    };
    let history_group = row![undo_btn, redo_btn]
        .spacing(4)
        .align_y(Alignment::Center);

    // Group 2: Profiles
    let mut profile_group = row![
        text("Profile").size(11).color(TEXT_SECONDARY),
        nordic_dropdown(
            snap.profile_names.clone(),
            Some(snap.active_profile.clone()),
            "Profile",
            120,
            12.0,
            Message::SwitchProfile,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if snap.active_profile != "Default" && snap.profile_names.len() > 1 {
        let confirming =
            app.pending_confirm == Some(ConfirmAction::DeleteProfile(snap.active_profile.clone()));
        profile_group = profile_group.push(confirm_delete_btn(
            confirming,
            Message::RequestDeleteProfile(snap.active_profile.clone()),
        ));
    }

    profile_group = profile_group
        .push(nordic_input(
            "New profile...",
            &app.new_profile_name,
            105,
            Message::NewProfileNameChanged,
            Message::SaveProfile,
        ))
        .push(
            button(text("Save").size(11))
                .padding([6, 10])
                .on_press(Message::SaveProfile)
                .style(subtle_button),
        );

    // Group 3: Custom Channel creation (contextual to Mixer view)
    let channel_group = (app.nav == NavSection::Mixer).then(|| {
        row![
            nordic_input(
                "Channel name...",
                &app.new_channel_name,
                110,
                Message::NewChannelNameChanged,
                Message::AddCustomChannel,
            ),
            button(text("+ Channel").size(11))
                .padding([6, 10])
                .on_press(Message::AddCustomChannel)
                .style(primary_button),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
    });

    if app.window_size.width < 1200.0 {
        let row1 = row![
            text(section_title).size(17).color(TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            history_group,
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut row2 = row![profile_group].spacing(8).align_y(Alignment::Center);
        if let Some(ch_group) = channel_group {
            row2 = row2.push(Space::new().width(Length::Fill)).push(ch_group);
        }

        column![row1, row2].spacing(8).into()
    } else {
        let mut bar = row![
            text(section_title).size(17).color(TEXT_PRIMARY),
            Space::new().width(Length::Fill),
            history_group,
            divider(),
            profile_group,
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        if let Some(ch_group) = channel_group {
            bar = bar.push(divider()).push(ch_group);
        }

        bar.into()
    }
}
