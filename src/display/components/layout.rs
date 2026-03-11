use ratatui::{
    layout::{Constraint, Direction, Rect},
    style::{Color, Style},
    widgets::Block,
    Frame,
};

use crate::display::{HeaderDetails, HelpText, Table};

const FIRST_HEIGHT_BREAKPOINT: u16 = 30;
const FIRST_WIDTH_BREAKPOINT: u16 = 120;

fn top_app_and_bottom_split(rect: Rect) -> (Rect, Rect, Rect) {
    let parts = ratatui::layout::Layout::default()
        .direction(Direction::Vertical)
        .margin(0)
        .constraints(
            [
                Constraint::Length(2),
                Constraint::Min(1),
                Constraint::Length(1),
            ]
            .as_ref(),
        )
        .split(rect);
    (parts[0], parts[1], parts[2])
}

pub struct Layout<'a> {
    pub header: HeaderDetails<'a>,
    pub children: Vec<Table>,
    pub footer: HelpText,
}

impl Layout<'_> {
    fn build_layout(&self, rect: Rect) -> Vec<Rect> {
        if self.children.len() == 1 {
            vec![rect]
        } else if self.children.len() == 2 {
            self.build_two_children_layout(rect)
        } else {
            self.build_three_children_layout(rect)
        }
    }

    fn build_two_children_layout(&self, rect: Rect) -> Vec<Rect> {
        if rect.height < FIRST_HEIGHT_BREAKPOINT && rect.width < FIRST_WIDTH_BREAKPOINT {
            vec![rect]
        } else if rect.width < FIRST_WIDTH_BREAKPOINT {
            // stack vertically, top gets 60%
            let parts = ratatui::layout::Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(60), Constraint::Percentage(40)].as_ref())
                .split(rect);
            vec![parts[0], parts[1]]
        } else {
            // side by side
            let parts = ratatui::layout::Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)].as_ref())
                .split(rect);
            vec![parts[0], parts[1]]
        }
    }

    fn build_three_children_layout(&self, rect: Rect) -> Vec<Rect> {
        if rect.height < FIRST_HEIGHT_BREAKPOINT && rect.width < FIRST_WIDTH_BREAKPOINT {
            // too small, show only first
            vec![rect]
        } else if rect.height < FIRST_HEIGHT_BREAKPOINT {
            // not enough height, show 2 side by side
            let parts = ratatui::layout::Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)].as_ref())
                .split(rect);
            vec![parts[0], parts[1]]
        } else if rect.width < FIRST_WIDTH_BREAKPOINT {
            // not enough width, stack vertically with processes getting more space
            let parts = ratatui::layout::Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Percentage(45),
                    Constraint::Percentage(30),
                    Constraint::Percentage(25),
                ].as_ref())
                .split(rect);
            vec![parts[0], parts[1], parts[2]]
        } else {
            // full layout: processes on top (55%), connections + remotes split bottom
            let vert = ratatui::layout::Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(55), Constraint::Percentage(45)].as_ref())
                .split(rect);
            let bottom = ratatui::layout::Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(55), Constraint::Percentage(45)].as_ref())
                .split(vert[1]);

            vec![vert[0], bottom[0], bottom[1]]
        }
    }

    pub fn render(&self, frame: &mut Frame, rect: Rect, table_cycle_offset: usize) {
        // dark background
        let bg = Block::default().style(Style::default().bg(Color::Rgb(24, 24, 37)));
        frame.render_widget(bg, rect);

        let (top, app, bottom) = top_app_and_bottom_split(rect);
        let layout_slots = self.build_layout(app);
        for i in 0..layout_slots.len() {
            if let Some(rect) = layout_slots.get(i) {
                if let Some(child) = self
                    .children
                    .get((i + table_cycle_offset) % self.children.len())
                {
                    child.render(frame, *rect);
                }
            }
        }
        self.header.render(frame, top);
        self.footer.render(frame, bottom);
    }
}
