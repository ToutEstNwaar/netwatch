use std::time::{Duration, Instant};

use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
    Frame,
};
use crate::display::{table::format_bandwidth_spans, UIState};

// btop-inspired colors
const COLOR_TITLE: Color = Color::Rgb(166, 209, 137);
const COLOR_BORDER: Color = Color::Rgb(98, 114, 164);
const COLOR_ACCENT: Color = Color::Rgb(137, 180, 250);
const COLOR_PAUSED: Color = Color::Rgb(249, 226, 175);

pub fn elapsed_time(last_start_time: Instant, cumulative_time: Duration, paused: bool) -> Duration {
    if paused {
        cumulative_time
    } else {
        cumulative_time + last_start_time.elapsed()
    }
}

fn format_duration(d: Duration) -> String {
    let s = d.as_secs();
    let days = match s / 86400 {
        0 => "".to_string(),
        1 => "1d ".to_string(),
        n => format!("{n}d "),
    };
    format!(
        "{days}{:02}:{:02}:{:02}",
        (s / 3600) % 24,
        (s / 60) % 60,
        s % 60,
    )
}

pub struct HeaderDetails<'a> {
    pub state: &'a UIState,
    pub elapsed_time: Duration,
    pub paused: bool,
}

impl HeaderDetails<'_> {
    pub fn render(&self, frame: &mut Frame, rect: Rect) {
        let intrf = self.state.interface_name.as_deref().unwrap_or("all");
        let unit_family = self.state.unit_family;

        let mut spans = vec![
            Span::styled(
                " 󰖟 netwatch ",
                Style::default()
                    .fg(COLOR_TITLE)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("│ ", Style::default().fg(COLOR_BORDER)),
            Span::styled("IF: ", Style::default().fg(Color::Rgb(108, 112, 134))),
            Span::styled(
                format!("{intrf} "),
                Style::default().fg(COLOR_ACCENT).add_modifier(Modifier::BOLD),
            ),
            Span::styled("│ ", Style::default().fg(COLOR_BORDER)),
        ];

        // bandwidth with colored arrows
        let bw_spans = format_bandwidth_spans(
            self.state.total_bytes_uploaded as f64,
            self.state.total_bytes_downloaded as f64,
            unit_family,
        );
        spans.extend(bw_spans);

        if self.paused {
            spans.push(Span::styled(" │ ", Style::default().fg(COLOR_BORDER)));
            spans.push(Span::styled(
                " PAUSED ",
                Style::default()
                    .fg(COLOR_PAUSED)
                    .add_modifier(Modifier::BOLD),
            ));
        }

        if cfg!(not(test)) && self.state.cumulative_mode {
            let elapsed = format_duration(self.elapsed_time);
            spans.push(Span::styled(" │ ", Style::default().fg(COLOR_BORDER)));
            spans.push(Span::styled(
                format!(" {elapsed} "),
                Style::default().fg(Color::Rgb(108, 112, 134)),
            ));
        }

        let line = Line::from(spans);
        let block = Block::default()
            .borders(Borders::BOTTOM)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(COLOR_BORDER));

        let paragraph = Paragraph::new(line).block(block);
        frame.render_widget(paragraph, rect);
    }
}
