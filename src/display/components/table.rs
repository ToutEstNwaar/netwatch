use std::{collections::HashMap, net::IpAddr, ops::Index, rc::Rc};

use derive_more::Debug;
use itertools::Itertools;
use ratatui::{
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Row},
    Frame,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{
    display::{Bandwidth, BandwidthUnitFamily, DisplayBandwidth, UIState},
    network::{display_connection_string, display_ip_or_host},
};

// btop-inspired color palette
const COLOR_TITLE: Color = Color::Rgb(166, 209, 137);     // soft green
const COLOR_BORDER: Color = Color::Rgb(98, 114, 164);     // muted blue-gray
const COLOR_HEADER: Color = Color::Rgb(245, 169, 127);    // warm orange
const COLOR_ROW_EVEN: Color = Color::Rgb(30, 30, 46);     // dark bg
const COLOR_ROW_ODD: Color = Color::Rgb(37, 37, 55);      // slightly lighter
const COLOR_UP: Color = Color::Rgb(243, 139, 168);        // pink/red for upload
const COLOR_DOWN: Color = Color::Rgb(137, 180, 250);      // blue for download
const COLOR_PROCESS: Color = Color::Rgb(203, 166, 247);   // lavender
const COLOR_DIM: Color = Color::Rgb(108, 112, 134);       // dimmed text

// gradient colors for bandwidth bars (low → mid → high)
const BAR_LOW: Color = Color::Rgb(166, 209, 137);         // green
const BAR_MID: Color = Color::Rgb(249, 226, 175);         // yellow
const BAR_HIGH: Color = Color::Rgb(243, 139, 168);        // red/pink

// block chars for bars
const BAR_CHARS: &[char] = &[' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];

#[derive(Copy, Clone, Debug)]
pub enum DisplayLayout {
    C2([u16; 2]),
    C3([u16; 3]),
    C4([u16; 4]),
}

impl Index<usize> for DisplayLayout {
    type Output = u16;

    fn index(&self, i: usize) -> &Self::Output {
        match self {
            Self::C2(arr) => &arr[i],
            Self::C3(arr) => &arr[i],
            Self::C4(arr) => &arr[i],
        }
    }
}

impl DisplayLayout {
    #[inline]
    fn columns_count(&self) -> usize {
        match self {
            Self::C2(_) => 2,
            Self::C3(_) => 3,
            Self::C4(_) => 4,
        }
    }

    #[inline]
    fn iter(&self) -> impl Iterator<Item = &u16> {
        match self {
            Self::C2(ws) => ws.iter(),
            Self::C3(ws) => ws.iter(),
            Self::C4(ws) => ws.iter(),
        }
    }

    #[inline]
    fn widths_sum(&self) -> u16 {
        self.iter().sum()
    }

    fn compute_actual_widths(&self, available: u16) -> (Self, u16) {
        let columns_count = self.columns_count() as u16;
        let desired_min = self.widths_sum();

        let spacer = if available > desired_min {
            ((available - desired_min) / (columns_count - 1)).min(2)
        } else {
            0
        };
        let available_without_spacers = available - spacer * (columns_count - 1);

        let m = available_without_spacers as f64 / desired_min as f64;

        let computed = match *self {
            Self::C2([_w0, w1]) => {
                let w1_new = (w1 as f64 * m).trunc() as u16;
                Self::C2([available_without_spacers - w1_new, w1_new])
            }
            Self::C3([_w0, w1, w2]) => {
                let w1_new = (w1 as f64 * m).trunc() as u16;
                let w2_new = (w2 as f64 * m).trunc() as u16;
                Self::C3([available_without_spacers - w1_new - w2_new, w1_new, w2_new])
            }
            Self::C4([_w0, w1, w2, w3]) => {
                let w1_new = (w1 as f64 * m).trunc() as u16;
                let w2_new = (w2 as f64 * m).trunc() as u16;
                let w3_new = (w3 as f64 * m).trunc() as u16;
                Self::C4([
                    available_without_spacers - w1_new - w2_new - w3_new,
                    w1_new,
                    w2_new,
                    w3_new,
                ])
            }
        };

        (computed, spacer)
    }
}

#[derive(Clone, Debug)]
enum TableData {
    C3(NColsTableData<3>),
    C4(NColsTableData<4>),
}

impl From<NColsTableData<3>> for TableData {
    fn from(data: NColsTableData<3>) -> Self {
        Self::C3(data)
    }
}

impl From<NColsTableData<4>> for TableData {
    fn from(data: NColsTableData<4>) -> Self {
        Self::C4(data)
    }
}

impl TableData {
    fn column_names(&self) -> &[&str] {
        match self {
            Self::C3(inner) => &inner.column_names,
            Self::C4(inner) => &inner.column_names,
        }
    }

    fn rows(&self) -> Vec<&[String]> {
        match self {
            Self::C3(inner) => inner.rows.iter().map(|r| r.as_slice()).collect(),
            Self::C4(inner) => inner.rows.iter().map(|r| r.as_slice()).collect(),
        }
    }

    fn column_selector(&self) -> &dyn Fn(&DisplayLayout) -> Vec<usize> {
        match self {
            Self::C3(inner) => inner.column_selector.as_ref(),
            Self::C4(inner) => inner.column_selector.as_ref(),
        }
    }

    fn bandwidth_values(&self) -> &[(f64, f64)] {
        match self {
            Self::C3(inner) => &inner.bandwidth_values,
            Self::C4(inner) => &inner.bandwidth_values,
        }
    }
}

#[derive(Clone, Debug)]
struct NColsTableData<const C: usize> {
    column_names: [&'static str; C],
    rows: Vec<[String; C]>,
    /// Raw upload/download bytes per row for bar rendering
    bandwidth_values: Vec<(f64, f64)>,
    #[debug("Rc</* function pointer */>")]
    column_selector: Rc<ColumnSelectorFn>,
}

type ColumnSelectorFn = dyn Fn(&DisplayLayout) -> Vec<usize>;

#[derive(Clone, Debug)]
pub struct Table {
    title: &'static str,
    icon: &'static str,
    width_cutoffs: Vec<(u16, DisplayLayout)>,
    data: TableData,
}

/// Build a bandwidth bar with gradient color
fn make_bar(value: f64, max_value: f64, width: u16) -> Vec<Span<'static>> {
    if width < 3 {
        return vec![];
    }
    let bar_width = (width as usize).saturating_sub(1);
    let ratio = if max_value > 0.0 {
        (value / max_value).min(1.0)
    } else {
        0.0
    };

    let filled_exact = ratio * bar_width as f64;
    let filled_full = filled_exact as usize;
    let partial_idx = ((filled_exact - filled_full as f64) * 8.0) as usize;

    let color = if ratio < 0.33 {
        BAR_LOW
    } else if ratio < 0.66 {
        BAR_MID
    } else {
        BAR_HIGH
    };

    let mut filled_part = String::new();
    for _ in 0..filled_full.min(bar_width) {
        filled_part.push('█');
    }
    if filled_full < bar_width && partial_idx > 0 {
        filled_part.push(BAR_CHARS[partial_idx]);
    }

    let filled_chars = filled_part.chars().count();
    let mut empty_part = String::new();
    for _ in filled_chars..bar_width {
        empty_part.push('░');
    }

    vec![
        Span::styled(filled_part, Style::default().fg(color)),
        Span::styled(empty_part, Style::default().fg(Color::Rgb(45, 45, 60))),
    ]
}

impl Table {
    pub fn create_connections_table(state: &UIState, ip_to_host: &HashMap<IpAddr, String>) -> Self {
        use DisplayLayout as D;

        let title = "Connections";
        let icon = "󰛳";
        let width_cutoffs = vec![
            (0, D::C2([32, 18])),
            (80, D::C3([36, 12, 18])),
            (100, D::C3([54, 18, 22])),
            (120, D::C3([72, 24, 22])),
        ];

        let column_names = [
            "Connection",
            "Process",
            if state.cumulative_mode {
                "Data (Up / Down)"
            } else {
                "Rate (Up / Down)"
            },
        ];
        let mut bandwidth_values = Vec::new();
        let rows = state
            .connections
            .iter()
            .map(|(connection, connection_data)| {
                bandwidth_values.push((
                    connection_data.total_bytes_uploaded as f64,
                    connection_data.total_bytes_downloaded as f64,
                ));
                [
                    display_connection_string(
                        connection,
                        ip_to_host,
                        &connection_data.interface_name,
                    ),
                    connection_data.process_name.to_string(),
                    display_upload_and_download(
                        connection_data,
                        state.unit_family,
                        state.cumulative_mode,
                    ),
                ]
            })
            .collect();
        let column_selector = Rc::new(|layout: &D| match layout {
            D::C2(_) => vec![0, 2],
            D::C3(_) => vec![0, 1, 2],
            D::C4(_) => unreachable!(),
        });

        Table {
            title,
            icon,
            width_cutoffs,
            data: NColsTableData {
                column_names,
                rows,
                bandwidth_values,
                column_selector,
            }
            .into(),
        }
    }

    pub fn create_processes_table(state: &UIState) -> Self {
        use DisplayLayout as D;

        let title = "Processes";
        let icon = "󰒓";
        let width_cutoffs = vec![
            (0, D::C2([16, 18])),
            (50, D::C3([16, 12, 20])),
            (60, D::C3([24, 12, 20])),
            (80, D::C4([28, 12, 12, 24])),
        ];

        let column_names = [
            "Process",
            "PID",
            "Connections",
            if state.cumulative_mode {
                "Data (Up / Down)"
            } else {
                "Rate (Up / Down)"
            },
        ];
        let mut bandwidth_values = Vec::new();
        let rows = state
            .processes
            .iter()
            .map(|(proc_info, data_for_process)| {
                bandwidth_values.push((
                    data_for_process.total_bytes_uploaded as f64,
                    data_for_process.total_bytes_downloaded as f64,
                ));
                [
                    proc_info.name.to_string(),
                    proc_info.pid.to_string(),
                    data_for_process.connection_count.to_string(),
                    display_upload_and_download(
                        data_for_process,
                        state.unit_family,
                        state.cumulative_mode,
                    ),
                ]
            })
            .collect();
        let column_selector = Rc::new(|layout: &D| match layout {
            D::C2(_) => vec![0, 3],
            D::C3(_) => vec![0, 2, 3],
            D::C4(_) => vec![0, 1, 2, 3],
        });

        Table {
            title,
            icon,
            width_cutoffs,
            data: NColsTableData {
                column_names,
                rows,
                bandwidth_values,
                column_selector,
            }
            .into(),
        }
    }

    pub fn create_remote_addresses_table(
        state: &UIState,
        ip_to_host: &HashMap<IpAddr, String>,
    ) -> Self {
        use DisplayLayout as D;

        let title = "Remote Addresses";
        let icon = "󰒍";
        let width_cutoffs = vec![
            (0, D::C2([16, 16])),
            (40, D::C2([20, 16])),
            (60, D::C3([24, 10, 20])),
            (100, D::C3([54, 16, 24])),
        ];

        let column_names = [
            "Remote Address",
            "Connections",
            if state.cumulative_mode {
                "Data (Up / Down)"
            } else {
                "Rate (Up / Down)"
            },
        ];
        let mut bandwidth_values = Vec::new();
        let rows = state
            .remote_addresses
            .iter()
            .map(|(remote_address, data_for_remote_address)| {
                bandwidth_values.push((
                    data_for_remote_address.total_bytes_uploaded as f64,
                    data_for_remote_address.total_bytes_downloaded as f64,
                ));
                let remote_address = display_ip_or_host(*remote_address, ip_to_host);
                [
                    remote_address,
                    data_for_remote_address.connection_count.to_string(),
                    display_upload_and_download(
                        data_for_remote_address,
                        state.unit_family,
                        state.cumulative_mode,
                    ),
                ]
            })
            .collect();
        let column_selector = Rc::new(|layout: &D| match layout {
            D::C2(_) => vec![0, 2],
            D::C3(_) => vec![0, 1, 2],
            D::C4(_) => unreachable!(),
        });

        Table {
            title,
            icon,
            width_cutoffs,
            data: NColsTableData {
                column_names,
                rows,
                bandwidth_values,
                column_selector,
            }
            .into(),
        }
    }

    pub fn render(&self, frame: &mut Frame, rect: Rect) {
        let (computed_layout, spacer_width) = {
            let &(_, layout) = self
                .width_cutoffs
                .iter()
                .rev()
                .find(|(cutoff, _)| rect.width > *cutoff)
                .unwrap();
            layout.compute_actual_widths(rect.width.saturating_sub(2))
        };

        let columns_to_show = self.data.column_selector()(&computed_layout);
        let column_names: Vec<_> = columns_to_show
            .iter()
            .copied()
            .map(|i| self.data.column_names()[i])
            .collect();

        let header_cells: Vec<Span> = column_names
            .iter()
            .map(|name| {
                Span::styled(
                    name.to_string(),
                    Style::default()
                        .fg(COLOR_HEADER)
                        .add_modifier(Modifier::BOLD),
                )
            })
            .collect();

        // find max bandwidth for bar scaling
        let max_total: f64 = self
            .data
            .bandwidth_values()
            .iter()
            .map(|(up, down)| up + down)
            .fold(0.0_f64, f64::max)
            .max(1.0); // avoid div by zero

        let last_col_idx = columns_to_show.len() - 1;
        let last_col_width = *computed_layout.iter().last().unwrap_or(&0);

        // fixed-width number region: "▲ XX.XXu ▼ XX.XXu " = ~22 chars max
        // we use a fixed width so bars always align vertically
        let number_region_width: u16 = if last_col_width >= 20 { 22.min(last_col_width * 2 / 3) } else { last_col_width };
        let bar_region_width: u16 = last_col_width.saturating_sub(number_region_width);

        // build rows with bandwidth bars
        let tui_rows: Vec<Row> = self
            .data
            .rows()
            .into_iter()
            .enumerate()
            .map(|(idx, row_data)| {
                let (up, down) = self
                    .data
                    .bandwidth_values()
                    .get(idx)
                    .copied()
                    .unwrap_or((0.0, 0.0));
                let total = up + down;

                let shown_columns_data = columns_to_show.iter().copied().map(|i| &row_data[i]);
                let column_widths = computed_layout.iter().copied();
                let cells: Vec<Line> = shown_columns_data
                    .zip_eq(column_widths)
                    .enumerate()
                    .map(|(col_idx, (text, width))| {
                        if col_idx == last_col_idx && bar_region_width >= 3 {
                            // bandwidth column: fixed-width numbers + aligned bar
                            let parts: Vec<&str> = text.splitn(2, " / ").collect();

                            let number_text = if parts.len() == 2 {
                                format!("▲ {} ▼ {}", parts[0], parts[1])
                            } else {
                                format!("▲ {}", text)
                            };

                            // pad to fixed width so bars align
                            let num_display_width = number_text.width() as u16;
                            let padding = if num_display_width < number_region_width {
                                " ".repeat((number_region_width - num_display_width) as usize)
                            } else {
                                String::new()
                            };

                            let mut spans = vec![];
                            if parts.len() == 2 {
                                spans.push(Span::styled("▲ ", Style::default().fg(COLOR_UP)));
                                spans.push(Span::styled(
                                    parts[0].to_string(),
                                    Style::default().fg(COLOR_UP),
                                ));
                                spans.push(Span::styled(" ▼ ", Style::default().fg(COLOR_DOWN)));
                                spans.push(Span::styled(
                                    parts[1].to_string(),
                                    Style::default().fg(COLOR_DOWN),
                                ));
                            } else {
                                spans.push(Span::styled(
                                    number_text,
                                    Style::default().fg(Color::White),
                                ));
                            }
                            spans.push(Span::raw(padding));
                            spans.extend(make_bar(total, max_total, bar_region_width));
                            Line::from(spans)
                        } else {
                            let truncated = truncate_middle(text, width);
                            let color = if col_idx == 0 {
                                COLOR_PROCESS
                            } else {
                                COLOR_DIM
                            };
                            Line::from(Span::styled(truncated, Style::default().fg(color)))
                        }
                    })
                    .collect();

                let bg = if idx % 2 == 0 {
                    COLOR_ROW_EVEN
                } else {
                    COLOR_ROW_ODD
                };
                Row::new(cells).style(Style::default().bg(bg))
            })
            .collect();

        let widths_constraints: Vec<_> = computed_layout
            .iter()
            .copied()
            .map(Constraint::Length)
            .collect();

        let title_line = Line::from(vec![
            Span::styled(
                format!(" {} ", self.icon),
                Style::default().fg(COLOR_TITLE).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{} ", self.title),
                Style::default().fg(COLOR_TITLE).add_modifier(Modifier::BOLD),
            ),
        ]);

        let block = Block::default()
            .title(title_line)
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(COLOR_BORDER));

        let table = ratatui::widgets::Table::new(tui_rows, widths_constraints)
            .block(block)
            .header(
                Row::new(header_cells)
                    .style(Style::default().bg(Color::Rgb(24, 24, 37)))
                    .bottom_margin(0),
            )
            .flex(ratatui::layout::Flex::Legacy)
            .column_spacing(spacer_width);
        frame.render_widget(table, rect);
    }
}

fn display_upload_and_download(
    bandwidth: &impl Bandwidth,
    unit_family: BandwidthUnitFamily,
    _cumulative: bool,
) -> String {
    let up = DisplayBandwidth {
        bandwidth: bandwidth.get_total_bytes_uploaded() as f64,
        unit_family,
    };
    let down = DisplayBandwidth {
        bandwidth: bandwidth.get_total_bytes_downloaded() as f64,
        unit_family,
    };
    format!("{up} / {down}")
}

/// Format upload/download as colored spans for the header
pub fn format_bandwidth_spans(
    uploaded: f64,
    downloaded: f64,
    unit_family: BandwidthUnitFamily,
) -> Vec<Span<'static>> {
    let up = DisplayBandwidth {
        bandwidth: uploaded,
        unit_family,
    };
    let down = DisplayBandwidth {
        bandwidth: downloaded,
        unit_family,
    };
    vec![
        Span::styled("▲ ", Style::default().fg(COLOR_UP)),
        Span::styled(format!("{up}"), Style::default().fg(COLOR_UP).add_modifier(Modifier::BOLD)),
        Span::styled(" │ ", Style::default().fg(COLOR_BORDER)),
        Span::styled("▼ ", Style::default().fg(COLOR_DOWN)),
        Span::styled(format!("{down}"), Style::default().fg(COLOR_DOWN).add_modifier(Modifier::BOLD)),
    ]
}

fn collect_to_unicode_width<T>(iter: impl Iterator<Item = char>, width: usize) -> T
where
    T: FromIterator<char>,
{
    let mut chunk_width = 0;
    iter.take_while(|ch| {
        chunk_width += ch.width().unwrap_or(0);
        chunk_width <= width
    })
    .collect()
}

fn truncate_middle(row: &str, max_len: u16) -> String {
    const ELLIPSIS: &str = "..";

    if max_len < 6 {
        collect_to_unicode_width(row.chars(), max_len as usize)
    } else if row.width() as u16 > max_len {
        let suffix_len = (max_len as usize - ELLIPSIS.len()) / 2;
        let prefix_len = max_len as usize - ELLIPSIS.len() - suffix_len;

        let prefix: String = collect_to_unicode_width(row.chars(), prefix_len);
        let suffix: String = collect_to_unicode_width::<Vec<_>>(row.chars().rev(), suffix_len)
            .into_iter()
            .rev()
            .collect();
        format!("{prefix}{ELLIPSIS}{suffix}")
    } else {
        row.to_string()
    }
}
