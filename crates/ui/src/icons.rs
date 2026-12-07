use iced::widget::svg::{self, Handle, Svg};
use iced::{Color, Theme};

const LOGO_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="2" y1="12" x2="22" y2="12" stroke-opacity="0.3"/><path d="M2 12c2.5 0 3.5-5.5 6.5-5.5S12.5 17.5 15.5 17.5 19.5 12 22 12"/><circle cx="8.5" cy="6.5" r="2" fill="#101218" stroke="#E8ECF3" stroke-width="1.6"/><circle cx="15.5" cy="17.5" r="2" fill="#101218" stroke="#E8ECF3" stroke-width="1.6"/></svg>"##;

const MIXER_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="2" y1="14" x2="6" y2="14"/><line x1="10" y1="8" x2="14" y2="8"/><line x1="18" y1="16" x2="22" y2="16"/></svg>"#;

const EQ_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12c2.5 0 3.5-6 6-6s3.5 12 6 12 3.5-6 6-6h2"/><circle cx="8" cy="6" r="1.5" fill="currentColor"/><circle cx="14" cy="18" r="1.5" fill="currentColor"/></svg>"#;

const ROUTING_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="6" r="2.5"/><circle cx="18" cy="18" r="2.5"/><path d="M8.5 6H15.5"/><path d="M6 8.5V14a4 4 0 0 0 4 4h5.5"/></svg>"#;

const SETTINGS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 1 1 0 4h-.09c-.66 0-1.25.4-1.51 1z"/></svg>"#;

const SUPPORT_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M19 14c1.49-1.46 3-3.21 3-5.5A5.5 5.5 0 0 0 16.5 3c-1.76 0-3 .5-4.5 2-1.5-1.5-2.74-2-4.5-2A5.5 5.5 0 0 0 2 8.5c0 2.3 1.5 4.05 3 5.5l7 7Z"/></svg>"#;

const GITHUB_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12"/></svg>"#;

const MILK4_GLASS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 26 34" fill="none"><path d="M4 8h18l-2 22H6L4 8Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/><path d="M6 18c4-5 10 5 14 0M8 4h10M10 1h6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="13" cy="24" r="1.4" fill="currentColor"/></svg>"#;

const MILK4_RULE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 86 6" fill="none"><circle cx="3" cy="3" r="2.6" fill="#E8ECF3"/><rect x="11" y="2" width="33" height="2" rx="1" fill="#E8ECF3"/><rect x="50" y="2" width="33" height="2" rx="1" fill="#384052"/></svg>"##;

fn make_icon(bytes: &'static [u8], size: f32, color: Color) -> Svg<'static> {
    svg::Svg::new(Handle::from_memory(bytes))
        .width(size)
        .height(size)
        .style(move |_theme: &Theme, _status| svg::Style { color: Some(color) })
}

pub fn logo(size: f32, color: Color) -> Svg<'static> {
    make_icon(LOGO_SVG, size, color)
}

pub fn mixer(size: f32, color: Color) -> Svg<'static> {
    make_icon(MIXER_SVG, size, color)
}

pub fn eq(size: f32, color: Color) -> Svg<'static> {
    make_icon(EQ_SVG, size, color)
}

pub fn routing(size: f32, color: Color) -> Svg<'static> {
    make_icon(ROUTING_SVG, size, color)
}

pub fn settings(size: f32, color: Color) -> Svg<'static> {
    make_icon(SETTINGS_SVG, size, color)
}

pub fn support(size: f32, color: Color) -> Svg<'static> {
    make_icon(SUPPORT_SVG, size, color)
}

pub fn github(size: f32, color: Color) -> Svg<'static> {
    make_icon(GITHUB_SVG, size, color)
}

pub fn milk4_glass(width: f32, height: f32, color: Color) -> Svg<'static> {
    svg::Svg::new(Handle::from_memory(MILK4_GLASS_SVG))
        .width(width)
        .height(height)
        .style(move |_theme: &Theme, _status| svg::Style { color: Some(color) })
}

pub fn milk4_rule(width: f32, height: f32) -> Svg<'static> {
    svg::Svg::new(Handle::from_memory(MILK4_RULE_SVG))
        .width(width)
        .height(height)
        .style(|_theme: &Theme, _status| svg::Style { color: None })
}
