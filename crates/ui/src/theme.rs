use iced::overlay::menu;
use iced::widget::{button, checkbox, container, pick_list, progress_bar, slider, text_input};
use iced::{Background, Border, Color, Theme};

// Refined Nordic palette — understated, flat surfaces, single primary accent, sharp 6-8px radii.
pub const BG_BASE: Color = Color::from_rgb(0.063, 0.071, 0.094); // #101218
pub const BG_RAIL: Color = Color::from_rgb(0.051, 0.059, 0.078); // #0D0F14
pub const BG_SURFACE: Color = Color::from_rgb(0.086, 0.098, 0.133); // #161922
pub const BG_ELEVATED: Color = Color::from_rgb(0.110, 0.125, 0.173); // #1C202C
pub const BORDER_SUBTLE: Color = Color::from_rgb(0.145, 0.165, 0.212); // #252A36
pub const BORDER_STRONG: Color = Color::from_rgb(0.220, 0.251, 0.322); // #384052

pub const ACCENT: Color = Color::from_rgb(0.369, 0.612, 0.941); // #5E9CF0
pub const ACCENT_MUTED: Color = Color::from_rgb(0.220, 0.365, 0.565);

pub const TEXT_PRIMARY: Color = Color::from_rgb(0.910, 0.925, 0.953); // #E8ECF3
pub const TEXT_SECONDARY: Color = Color::from_rgb(0.580, 0.620, 0.690); // #949EB0
pub const TEXT_MUTED: Color = Color::from_rgb(0.420, 0.455, 0.525); // #6B7486

pub const SUCCESS: Color = Color::from_rgb(0.275, 0.722, 0.478); // #46B87A
pub const WARN: Color = Color::from_rgb(0.878, 0.659, 0.294); // #E0A84B
pub const DANGER: Color = Color::from_rgb(0.878, 0.353, 0.353); // #E05A5A

pub const RADIUS_CARD: f32 = 8.0;
pub const RADIUS_CONTROL: f32 = 6.0;

pub fn root_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_BASE)),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn rail_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_RAIL)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn surface_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: RADIUS_CARD.into(),
        },
        ..Default::default()
    }
}

pub fn channel_card(selected: bool, drop_target: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let (border_color, border_width, bg) = if drop_target {
            (ACCENT, 2.0, BG_ELEVATED)
        } else if selected {
            (ACCENT_MUTED, 1.5, BG_SURFACE)
        } else {
            (BORDER_SUBTLE, 1.0, BG_SURFACE)
        };
        container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                color: border_color,
                width: border_width,
                radius: RADIUS_CARD.into(),
            },
            ..Default::default()
        }
    }
}

pub fn chip_container(dragging: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(if dragging {
            ACCENT_MUTED
        } else {
            BG_ELEVATED
        })),
        border: Border {
            color: if dragging { ACCENT } else { BORDER_STRONG },
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..Default::default()
    }
}

pub fn banner_container(is_error: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(BG_ELEVATED)),
        border: Border {
            color: if is_error { DANGER } else { ACCENT_MUTED },
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..Default::default()
    }
}

pub fn rail_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status| {
        let bg = if active {
            BG_ELEVATED
        } else if matches!(status, button::Status::Hovered) {
            BG_SURFACE
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { ACCENT } else { TEXT_SECONDARY },
            border: Border {
                color: if active { BORDER_STRONG } else { Color::TRANSPARENT },
                width: 1.0,
                radius: RADIUS_CONTROL.into(),
            },
            ..Default::default()
        }
    }
}

pub fn support_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered => (BG_ELEVATED, ACCENT_MUTED),
        button::Status::Pressed => (BG_ELEVATED, ACCENT),
        _ => (BG_SURFACE, BORDER_SUBTLE),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..Default::default()
    }
}

pub fn brand_link_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (bg, border_color) = match status {
        button::Status::Hovered => (BG_SURFACE, BORDER_SUBTLE),
        button::Status::Pressed => (BG_ELEVATED, BORDER_STRONG),
        _ => (Color::TRANSPARENT, Color::TRANSPARENT),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..Default::default()
    }
}

pub fn preset_chip_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status| {
        let bg = if active {
            ACCENT_MUTED
        } else if matches!(status, button::Status::Hovered) {
            BG_ELEVATED
        } else {
            BG_SURFACE
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
            border: Border {
                color: if active { ACCENT } else { BORDER_SUBTLE },
                width: 1.0,
                radius: RADIUS_CONTROL.into(),
            },
            ..Default::default()
        }
    }
}

pub fn subtle_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => BG_ELEVATED,
        _ => BG_SURFACE,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: BORDER_STRONG,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..Default::default()
    }
}

pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgb(0.43, 0.66, 0.96),
        button::Status::Pressed => ACCENT_MUTED,
        _ => ACCENT,
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: BG_BASE,
        border: Border {
            color: ACCENT,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..Default::default()
    }
}

pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered => Color::from_rgb(0.92, 0.42, 0.42),
        _ => Color::from_rgb(0.32, 0.14, 0.16),
    };
    button::Style {
        background: Some(Background::Color(bg)),
        text_color: TEXT_PRIMARY,
        border: Border {
            color: DANGER,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        ..Default::default()
    }
}

pub fn nordic_pick_list(_theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let (bg, border_color) = match status {
        pick_list::Status::Hovered => (BG_ELEVATED, BORDER_STRONG),
        pick_list::Status::Opened { .. } => (BG_ELEVATED, ACCENT),
        pick_list::Status::Active => (BG_BASE, BORDER_SUBTLE),
    };
    pick_list::Style {
        text_color: TEXT_PRIMARY,
        placeholder_color: TEXT_MUTED,
        handle_color: TEXT_SECONDARY,
        background: Background::Color(bg),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
    }
}

pub fn nordic_menu(_theme: &Theme) -> menu::Style {
    menu::Style {
        background: Background::Color(BG_SURFACE),
        border: Border {
            color: BORDER_STRONG,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        text_color: TEXT_PRIMARY,
        selected_text_color: TEXT_PRIMARY,
        selected_background: Background::Color(ACCENT_MUTED),
        shadow: Default::default(),
    }
}

pub fn nordic_text_input(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => ACCENT,
        text_input::Status::Hovered => BORDER_STRONG,
        _ => BORDER_SUBTLE,
    };
    text_input::Style {
        background: Background::Color(BG_BASE),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: RADIUS_CONTROL.into(),
        },
        icon: TEXT_SECONDARY,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: ACCENT_MUTED,
    }
}

pub fn nordic_slider(_theme: &Theme, status: slider::Status) -> slider::Style {
    let handle_bg = match status {
        slider::Status::Hovered | slider::Status::Dragged => TEXT_PRIMARY,
        slider::Status::Active => Color::from_rgb(0.82, 0.85, 0.90),
    };
    slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(ACCENT), Background::Color(BORDER_SUBTLE)),
            width: 4.0,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 2.0.into(),
            },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 6.5 },
            background: Background::Color(handle_bg),
            border_width: 1.5,
            border_color: ACCENT,
        },
    }
}

pub fn nordic_meter(_theme: &Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: Background::Color(BG_BASE),
        bar: Background::Color(ACCENT),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 3.0.into(),
        },
    }
}

pub fn nordic_checkbox(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let (is_checked, hovered) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, true),
        checkbox::Status::Disabled { is_checked } => (is_checked, false),
    };
    checkbox::Style {
        background: Background::Color(if is_checked { ACCENT } else { BG_BASE }),
        icon_color: BG_BASE,
        border: Border {
            color: if is_checked || hovered {
                ACCENT
            } else {
                BORDER_STRONG
            },
            width: 1.0,
            radius: 4.0.into(),
        },
        text_color: Some(TEXT_SECONDARY),
    }
}
