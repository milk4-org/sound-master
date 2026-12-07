use std::time::Instant;

use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Event, Point, Rectangle, Renderer, Size, Theme};
use sound_master_core::{EqBandConfig, EqFilterType, SPECTRUM_BANDS};
use sound_master_dsp::Biquad;

use crate::theme::{ACCENT, BG_BASE, BORDER_STRONG, BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, WARN};

const MIN_FREQ: f32 = 20.0;
const MAX_FREQ: f32 = 20_000.0;
const MIN_DB: f32 = -15.0;
const MAX_DB: f32 = 15.0;
const PAD_LEFT: f32 = 42.0;
const PAD_RIGHT: f32 = 16.0;
const PAD_TOP: f32 = 16.0;
const PAD_BOTTOM: f32 = 26.0;
const HIT_RADIUS: f32 = 13.0;
const SAMPLE_RATE: f32 = 48_000.0;

#[derive(Debug, Clone)]
pub enum EqCanvasEvent {
    SelectBand(usize),
    DragBand {
        index: usize,
        freq_hz: f32,
        gain_db: f32,
        commit: bool,
    },
    AdjustQ {
        index: usize,
        delta: f32,
    },
    AddBand {
        freq_hz: f32,
        gain_db: f32,
    },
    RemoveOrResetBand(usize),
}

#[derive(Debug, Default)]
pub struct EqCanvasState {
    dragging_band: Option<usize>,
    hovered_band: Option<usize>,
    last_click: Option<(Instant, Point)>,
}

pub struct EqCanvasProgram<'a> {
    pub bands: &'a [EqBandConfig],
    pub enabled: bool,
    pub preamp_db: f32,
    pub selected_band: usize,
    pub spectrum_db: Option<[f32; SPECTRUM_BANDS]>,
}

fn plot_rect(bounds: Size) -> Rectangle {
    Rectangle {
        x: PAD_LEFT,
        y: PAD_TOP,
        width: (bounds.width - PAD_LEFT - PAD_RIGHT).max(40.0),
        height: (bounds.height - PAD_TOP - PAD_BOTTOM).max(40.0),
    }
}

fn freq_to_x(freq: f32, plot: Rectangle) -> f32 {
    let f = freq.clamp(MIN_FREQ, MAX_FREQ);
    let t = (f / MIN_FREQ).ln() / (MAX_FREQ / MIN_FREQ).ln();
    plot.x + t * plot.width
}

fn x_to_freq(x: f32, plot: Rectangle) -> f32 {
    let t = ((x - plot.x) / plot.width).clamp(0.0, 1.0);
    MIN_FREQ * (MAX_FREQ / MIN_FREQ).powf(t)
}

fn db_to_y(db: f32, plot: Rectangle) -> f32 {
    let clamped = db.clamp(MIN_DB, MAX_DB);
    let t = (MAX_DB - clamped) / (MAX_DB - MIN_DB);
    plot.y + t * plot.height
}

fn y_to_db(y: f32, plot: Rectangle) -> f32 {
    let t = ((y - plot.y) / plot.height).clamp(0.0, 1.0);
    MAX_DB - t * (MAX_DB - MIN_DB)
}

impl<'a> EqCanvasProgram<'a> {
    fn hit_test(&self, pos: Point, plot: Rectangle) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (idx, b) in self.bands.iter().enumerate() {
            let cx = freq_to_x(b.freq_hz, plot);
            let cy = db_to_y(b.gain_db, plot);
            let dist = ((pos.x - cx).powi(2) + (pos.y - cy).powi(2)).sqrt();
            if dist <= HIT_RADIUS && best.is_none_or(|(_, d)| dist < d) {
                best = Some((idx, dist));
            }
        }
        best.map(|(i, _)| i)
    }
}

impl<'a> canvas::Program<EqCanvasEvent> for EqCanvasProgram<'a> {
    type State = EqCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<EqCanvasEvent>> {
        let plot = plot_rect(bounds.size());
        let cursor_pos = cursor.position_in(bounds);

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pos) = cursor_pos {
                    if let Some(idx) = state.dragging_band {
                        let freq_hz = x_to_freq(pos.x, plot);
                        let gain_db = (y_to_db(pos.y, plot) * 2.0).round() / 2.0;
                        return Some(
                            canvas::Action::publish(EqCanvasEvent::DragBand {
                                index: idx,
                                freq_hz,
                                gain_db,
                                commit: false,
                            })
                            .and_capture(),
                        );
                    }
                    let hovered = self.hit_test(pos, plot);
                    if hovered != state.hovered_band {
                        state.hovered_band = hovered;
                        return Some(canvas::Action::request_redraw());
                    }
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor_pos?;
                if let Some(idx) = self.hit_test(pos, plot) {
                    state.dragging_band = Some(idx);
                    state.last_click = None;
                    return Some(
                        canvas::Action::publish(EqCanvasEvent::SelectBand(idx)).and_capture(),
                    );
                }

                // Double-click on empty plot space adds a new band.
                if plot.contains(pos) {
                    let now = Instant::now();
                    if let Some((prev_time, prev_pos)) = state.last_click {
                        let dt = now.duration_since(prev_time).as_millis();
                        let dist = ((pos.x - prev_pos.x).powi(2) + (pos.y - prev_pos.y).powi(2))
                            .sqrt();
                        if dt < 350 && dist < 12.0 {
                            state.last_click = None;
                            let freq_hz = x_to_freq(pos.x, plot);
                            let gain_db = (y_to_db(pos.y, plot) * 2.0).round() / 2.0;
                            return Some(
                                canvas::Action::publish(EqCanvasEvent::AddBand {
                                    freq_hz,
                                    gain_db,
                                })
                                .and_capture(),
                            );
                        }
                    }
                    state.last_click = Some((now, pos));
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(idx) = state.dragging_band.take() {
                    let (freq_hz, gain_db) = if let Some(pos) = cursor_pos {
                        (
                            x_to_freq(pos.x, plot),
                            (y_to_db(pos.y, plot) * 2.0).round() / 2.0,
                        )
                    } else {
                        let b = self.bands.get(idx)?;
                        (b.freq_hz, b.gain_db)
                    };
                    return Some(
                        canvas::Action::publish(EqCanvasEvent::DragBand {
                            index: idx,
                            freq_hz,
                            gain_db,
                            commit: true,
                        })
                        .and_capture(),
                    );
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let pos = cursor_pos?;
                if let Some(idx) = self.hit_test(pos, plot) {
                    return Some(
                        canvas::Action::publish(EqCanvasEvent::RemoveOrResetBand(idx))
                            .and_capture(),
                    );
                }
                None
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let pos = cursor_pos?;
                let target = self
                    .hit_test(pos, plot)
                    .or_else(|| plot.contains(pos).then_some(self.selected_band))?;
                let dy = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 24.0,
                };
                if dy.abs() > 0.001 && target < self.bands.len() {
                    return Some(
                        canvas::Action::publish(EqCanvasEvent::AdjustQ {
                            index: target,
                            delta: dy * 0.15,
                        })
                        .and_capture(),
                    );
                }
                None
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let plot = plot_rect(bounds.size());

        // Background
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), BG_BASE);
        frame.stroke(
            &Path::rectangle(Point::new(plot.x, plot.y), plot.size()),
            Stroke::default().with_color(BORDER_SUBTLE).with_width(1.0),
        );

        // Horizontal dB grid lines
        for db in [-15.0_f32, -10.0, -5.0, 0.0, 5.0, 10.0, 15.0] {
            let y = db_to_y(db, plot);
            let is_zero = db.abs() < 0.01;
            let line = Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y));
            frame.stroke(
                &line,
                Stroke::default()
                    .with_color(if is_zero { BORDER_STRONG } else { BORDER_SUBTLE })
                    .with_width(if is_zero { 1.25 } else { 0.75 }),
            );
            frame.fill_text(Text {
                content: if db > 0.0 {
                    format!("+{db:.0}")
                } else {
                    format!("{db:.0}")
                },
                position: Point::new(8.0, y - 6.0),
                color: TEXT_MUTED,
                size: 10.5.into(),
                ..Default::default()
            });
        }

        // Vertical logarithmic frequency grid lines
        let freq_ticks = [
            (20.0, "20"),
            (50.0, "50"),
            (100.0, "100"),
            (200.0, "200"),
            (500.0, "500"),
            (1000.0, "1k"),
            (2000.0, "2k"),
            (5000.0, "5k"),
            (10000.0, "10k"),
            (20000.0, "20k"),
        ];
        for (freq, label) in freq_ticks {
            let x = freq_to_x(freq, plot);
            let line = Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height));
            frame.stroke(
                &line,
                Stroke::default().with_color(BORDER_SUBTLE).with_width(0.75),
            );
            frame.fill_text(Text {
                content: label.to_string(),
                position: Point::new(x - 10.0, plot.y + plot.height + 6.0),
                color: TEXT_MUTED,
                size: 10.5.into(),
                ..Default::default()
            });
        }

        // Live 24-band logarithmic FFT spectrum backdrop (subtle Nordic bars)
        if let Some(spec) = self.spectrum_db {
            let bar_w = plot.width / SPECTRUM_BANDS as f32;
            let bar_color = Color {
                a: 0.14,
                ..ACCENT
            };
            for (i, &db) in spec.iter().enumerate() {
                let norm = ((db + 72.0) / 72.0).clamp(0.0, 1.0);
                if norm > 0.01 {
                    let h = norm * plot.height;
                    let bx = plot.x + i as f32 * bar_w + 1.5;
                    let by = plot.y + plot.height - h;
                    frame.fill_rectangle(
                        Point::new(bx, by),
                        Size::new((bar_w - 3.0).max(2.0), h),
                        bar_color,
                    );
                }
            }
        }

        // Precompute biquad filters once for curve sampling
        let active_filters: Vec<Biquad> = if self.enabled {
            self.bands
                .iter()
                .filter(|b| b.enabled)
                .map(|b| Biquad::design(b.filter_type, SAMPLE_RATE, b.freq_hz, b.gain_db, b.q))
                .collect()
        } else {
            Vec::new()
        };

        let samples = 180_usize;
        let zero_y = db_to_y(0.0, plot);
        let mut points = Vec::with_capacity(samples + 1);
        for i in 0..=samples {
            let t = i as f32 / samples as f32;
            let x = plot.x + t * plot.width;
            let freq = x_to_freq(x, plot);
            let db = if self.enabled {
                let sum: f32 = active_filters
                    .iter()
                    .map(|f| f.magnitude_db(freq, SAMPLE_RATE))
                    .sum();
                sum + self.preamp_db
            } else {
                0.0
            };
            points.push(Point::new(x, db_to_y(db, plot)));
        }

        // Subtle single-tone translucent fill under curve
        let fill_color = if self.enabled {
            Color { a: 0.12, ..ACCENT }
        } else {
            Color {
                a: 0.05,
                ..TEXT_MUTED
            }
        };
        let fill_path = Path::new(|builder| {
            if let Some(&first) = points.first() {
                builder.move_to(Point::new(first.x, zero_y));
                for &p in &points {
                    builder.line_to(p);
                }
                if let Some(&last) = points.last() {
                    builder.line_to(Point::new(last.x, zero_y));
                }
                builder.close();
            }
        });
        frame.fill(&fill_path, fill_color);

        // Crisp frequency response stroke
        let curve_color = if self.enabled { ACCENT } else { TEXT_MUTED };
        let curve_path = Path::new(|builder| {
            if let Some(&first) = points.first() {
                builder.move_to(first);
                for &p in &points[1..] {
                    builder.line_to(p);
                }
            }
        });
        frame.stroke(
            &curve_path,
            Stroke::default().with_color(curve_color).with_width(2.0),
        );

        // Control nodes for each band
        for (idx, b) in self.bands.iter().enumerate() {
            let cx = freq_to_x(b.freq_hz, plot);
            let cy = db_to_y(b.gain_db, plot);
            let center = Point::new(cx, cy);
            let is_selected = idx == self.selected_band;
            let is_hovered = state.hovered_band == Some(idx) || state.dragging_band == Some(idx);

            let node_color = if !self.enabled || !b.enabled {
                TEXT_MUTED
            } else if matches!(b.filter_type, EqFilterType::HighPass | EqFilterType::LowPass) {
                WARN
            } else {
                ACCENT
            };

            if is_selected || is_hovered {
                frame.fill(
                    &Path::circle(center, 12.0),
                    Color {
                        a: 0.18,
                        ..node_color
                    },
                );
            }

            frame.fill(&Path::circle(center, 7.5), BG_BASE);
            frame.stroke(
                &Path::circle(center, 7.5),
                Stroke::default()
                    .with_color(node_color)
                    .with_width(if is_selected { 2.2 } else { 1.5 }),
            );

            frame.fill_text(Text {
                content: format!("{}", idx + 1),
                position: Point::new(cx - 3.2, cy - 5.5),
                color: TEXT_PRIMARY,
                size: 9.5.into(),
                ..Default::default()
            });

            if is_selected || is_hovered {
                let freq_str = if b.freq_hz >= 1000.0 {
                    format!("{:.2}kHz", b.freq_hz / 1000.0)
                } else {
                    format!("{:.0}Hz", b.freq_hz)
                };
                let label = format!("{freq_str}  {:+.1}dB  Q {:.2}", b.gain_db, b.q);
                let tx = (cx + 12.0).min(plot.x + plot.width - 135.0);
                let ty = (cy - 18.0).max(plot.y + 4.0);
                frame.fill_text(Text {
                    content: label,
                    position: Point::new(tx, ty),
                    color: TEXT_PRIMARY,
                    size: 10.5.into(),
                    ..Default::default()
                });
            }
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging_band.is_some() {
            return mouse::Interaction::Grabbing;
        }
        if let Some(pos) = cursor.position_in(bounds) {
            let plot = plot_rect(bounds.size());
            if self.hit_test(pos, plot).is_some() {
                return mouse::Interaction::Grab;
            }
        }
        mouse::Interaction::default()
    }
}
