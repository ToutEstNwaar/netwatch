use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

// btop-inspired colors
const COLOR_KEY: Color = Color::Rgb(137, 180, 250);
const COLOR_DESC: Color = Color::Rgb(108, 112, 134);
const COLOR_BORDER: Color = Color::Rgb(98, 114, 164);
const COLOR_FILTER: Color = Color::Rgb(249, 226, 175); // warm yellow for active filter

pub struct HelpText {
    pub paused: bool,
    pub show_dns: bool,
    pub search_active: bool,
    pub search_query: String,
}

impl HelpText {
    pub fn render(&self, frame: &mut Frame, rect: Rect) {
        if self.search_active {
            let spans = vec![
                Span::styled(" / ", Style::default().fg(COLOR_KEY).add_modifier(Modifier::BOLD)),
                Span::styled("Search: ", Style::default().fg(COLOR_DESC)),
                Span::styled(
                    &self.search_query,
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                ),
                Span::styled("█", Style::default().fg(COLOR_KEY)),
                Span::styled("  (", Style::default().fg(COLOR_DESC)),
                Span::styled("Esc", Style::default().fg(COLOR_KEY)),
                Span::styled(" cancel │ ", Style::default().fg(COLOR_DESC)),
                Span::styled("Enter", Style::default().fg(COLOR_KEY)),
                Span::styled(" apply)", Style::default().fg(COLOR_DESC)),
            ];
            let paragraph = Paragraph::new(Line::from(spans)).alignment(Alignment::Left);
            frame.render_widget(paragraph, rect);
            return;
        }

        let mut spans = vec![];

        // show active filter badge if filtering
        if !self.search_query.is_empty() {
            spans.push(Span::styled(" 󰈲 ", Style::default().fg(COLOR_FILTER).add_modifier(Modifier::BOLD)));
            spans.push(Span::styled(
                format!("\"{}\" ", &self.search_query),
                Style::default().fg(COLOR_FILTER).add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled("(", Style::default().fg(COLOR_DESC)));
            spans.push(Span::styled("Esc", Style::default().fg(COLOR_KEY)));
            spans.push(Span::styled(" clear) ", Style::default().fg(COLOR_DESC)));
            spans.push(Span::styled("│", Style::default().fg(COLOR_BORDER)));
        }

        let add_hint = |spans: &mut Vec<Span>, key: &'static str, desc: &'static str| {
            spans.push(Span::styled(
                format!(" {key}"),
                Style::default().fg(COLOR_KEY).add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(
                format!(" {desc} "),
                Style::default().fg(COLOR_DESC),
            ));
            spans.push(Span::styled("│", Style::default().fg(COLOR_BORDER)));
        };

        add_hint(&mut spans, "q", "Quit");
        add_hint(
            &mut spans,
            "Space",
            if self.paused { "Resume" } else { "Pause" },
        );
        add_hint(&mut spans, "Tab", "Cycle");
        add_hint(&mut spans, "/", "Search");

        if rect.width > 76 {
            let dns_text = if self.show_dns {
                "DNS: shown"
            } else {
                "DNS: hidden"
            };
            spans.push(Span::styled(
                format!(" {dns_text} "),
                Style::default().fg(COLOR_DESC),
            ));
        }

        let line = Line::from(spans);
        let paragraph = Paragraph::new(line).alignment(Alignment::Left);
        frame.render_widget(paragraph, rect);
    }
}
