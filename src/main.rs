mod compressor;

use compressor::{
    normalize_path_input, process_file, CompressionLevel, OperationMode, ProcessResult,
};
use iced::futures::channel::oneshot;
use iced::theme;
use iced::widget::{
    button, column, container, horizontal_rule, radio, row, scrollable, text, text_input, Space,
};
use iced::{
    alignment, executor, subscription, window, Alignment, Application, Color, Command, Element,
    Event, Length, Settings, Subscription, Theme,
};
use std::collections::VecDeque;
use std::path::PathBuf;

fn main() -> iced::Result {
    let settings = Settings {
        window: window::Settings {
            size: (680, 580),
            min_size: Some((500, 440)),
            ..window::Settings::default()
        },
        antialiasing: true,
        ..Settings::default()
    };

    FileCompressor::run(settings)
}

#[derive(Debug, Clone)]
enum StatusBanner {
    Idle(String),
    Processing(String),
    Success(String),
    Error(String),
}

#[derive(Debug, Clone)]
enum HistoryEntry {
    Success(ProcessResult),
    Failure { path: PathBuf, error: String },
}

struct FileCompressor {
    status: StatusBanner,
    mode: OperationMode,
    level: CompressionLevel,
    manual_path: String,
    is_hovering: bool,
    is_processing: bool,
    queue: VecDeque<PathBuf>,
    history: Vec<HistoryEntry>,
    dark_mode: bool,
}

#[derive(Debug, Clone)]
enum Message {
    FileHovered,
    FilesHoveredLeft,
    FileDropped(PathBuf),
    ManualPathChanged(String),
    SubmitManualPath,
    ModeSelected(OperationMode),
    LevelSelected(CompressionLevel),
    ProcessCompleted(PathBuf, Result<ProcessResult, String>),
    ClearHistory,
    ToggleTheme,
}

impl FileCompressor {
    fn enqueue_and_maybe_start(&mut self, path: PathBuf) -> Command<Message> {
        self.queue.push_back(path);
        self.start_next_if_idle()
    }

    fn start_next_if_idle(&mut self) -> Command<Message> {
        if self.is_processing {
            return Command::none();
        }

        let Some(next_path) = self.queue.pop_front() else {
            return Command::none();
        };

        self.is_processing = true;
        let file_label = next_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| next_path.display().to_string());

        let remaining = self.queue.len();
        self.status = if remaining > 0 {
            StatusBanner::Processing(format!("Processing {file_label} ({remaining} queued)..."))
        } else {
            StatusBanner::Processing(format!("Processing {file_label}..."))
        };

        let mode = self.mode;
        let level = self.level;

        Command::perform(run_process_async(next_path.clone(), mode, level), move |res| {
            Message::ProcessCompleted(next_path, res)
        })
    }
}

async fn run_process_async(
    path: PathBuf,
    mode: OperationMode,
    level: CompressionLevel,
) -> Result<ProcessResult, String> {
    let (tx, rx) = oneshot::channel();
    std::thread::spawn(move || {
        let result = process_file(&path, mode, level);
        let _ = tx.send(result);
    });

    rx.await
        .unwrap_or_else(|_| Err("Worker thread terminated unexpectedly.".to_string()))
}

impl Application for FileCompressor {
    type Executor = executor::Default;
    type Message = Message;
    type Theme = Theme;
    type Flags = ();

    fn new(_flags: ()) -> (Self, Command<Message>) {
        (
            Self {
                status: StatusBanner::Idle(
                    "Drag & drop any file here, or enter a path below.".to_string(),
                ),
                mode: OperationMode::Auto,
                level: CompressionLevel::Default,
                manual_path: String::new(),
                is_hovering: false,
                is_processing: false,
                queue: VecDeque::new(),
                history: Vec::new(),
                dark_mode: true,
            },
            Command::none(),
        )
    }

    fn title(&self) -> String {
        String::from("File Compressor")
    }

    fn theme(&self) -> Theme {
        if self.dark_mode {
            Theme::Dark
        } else {
            Theme::Light
        }
    }

    fn update(&mut self, message: Message) -> Command<Message> {
        match message {
            Message::FileHovered => {
                self.is_hovering = true;
                Command::none()
            }
            Message::FilesHoveredLeft => {
                self.is_hovering = false;
                Command::none()
            }
            Message::FileDropped(path) => {
                self.is_hovering = false;
                self.enqueue_and_maybe_start(path)
            }
            Message::ManualPathChanged(value) => {
                self.manual_path = value;
                Command::none()
            }
            Message::SubmitManualPath => {
                let path = normalize_path_input(&self.manual_path);
                if path.as_os_str().is_empty() {
                    self.status =
                        StatusBanner::Error("Please enter a valid file path first.".to_string());
                    return Command::none();
                }
                self.manual_path.clear();
                self.enqueue_and_maybe_start(path)
            }
            Message::ModeSelected(mode) => {
                self.mode = mode;
                Command::none()
            }
            Message::LevelSelected(level) => {
                self.level = level;
                Command::none()
            }
            Message::ProcessCompleted(path, result) => {
                self.is_processing = false;

                match result {
                    Ok(info) => {
                        self.status = StatusBanner::Success(info.summary());
                        self.history.insert(0, HistoryEntry::Success(info));
                    }
                    Err(err) => {
                        self.status = StatusBanner::Error(err.clone());
                        self.history.insert(0, HistoryEntry::Failure { path, error: err });
                    }
                }

                self.start_next_if_idle()
            }
            Message::ClearHistory => {
                self.history.clear();
                if !self.is_processing {
                    self.status = StatusBanner::Idle(
                        "History cleared. Drag & drop a file to continue.".to_string(),
                    );
                }
                Command::none()
            }
            Message::ToggleTheme => {
                self.dark_mode = !self.dark_mode;
                Command::none()
            }
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        subscription::events_with(|event, _status| match event {
            Event::Window(window::Event::FileHovered(_)) => Some(Message::FileHovered),
            Event::Window(window::Event::FilesHoveredLeft) => Some(Message::FilesHoveredLeft),
            Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
            _ => None,
        })
    }

    fn view(&self) -> Element<'_, Message> {
        let theme_label = if self.dark_mode { "Light Mode" } else { "Dark Mode" };

        let header = row![
            column![
                text("File Compressor").size(26),
                text("Gzip (.gz) compression & decompression").size(13),
            ]
            .spacing(2),
            Space::with_width(Length::Fill),
            button(text(theme_label).size(13))
                .style(theme::Button::Secondary)
                .padding([6, 12])
                .on_press(Message::ToggleTheme),
        ]
        .align_items(Alignment::Center);

        let mode_row = row![
            text("Mode:").size(14).width(Length::Fixed(60.0)),
            row(OperationMode::ALL
                .iter()
                .map(|&m| radio(m.to_string(), m, Some(self.mode), Message::ModeSelected).into())
                .collect())
            .spacing(16),
        ]
        .spacing(12)
        .align_items(Alignment::Center);

        let level_row = row![
            text("Level:").size(14).width(Length::Fixed(60.0)),
            row(CompressionLevel::ALL
                .iter()
                .map(|&lvl| {
                    radio(
                        lvl.to_string(),
                        lvl,
                        Some(self.level),
                        Message::LevelSelected,
                    )
                    .into()
                })
                .collect())
            .spacing(16),
        ]
        .spacing(12)
        .align_items(Alignment::Center);

        let controls_card = container(column![mode_row, level_row].spacing(10))
            .padding(14)
            .width(Length::Fill)
            .style(theme::Container::Box);

        let drop_title = if self.is_hovering {
            "Release to process file"
        } else if self.is_processing {
            "Working in background..."
        } else {
            "Drop a file here"
        };

        let drop_subtitle = match self.mode {
            OperationMode::Auto => "Regular files -> .gz | .gz files -> extracted",
            OperationMode::Compress => "Creates a compressed .gz file next to the original",
            OperationMode::Decompress => "Extracts a .gz archive next to the original",
        };

        let is_hovering = self.is_hovering;
        let is_processing = self.is_processing;
        let drop_zone = container(
            column![
                text(drop_title).size(20),
                text(drop_subtitle).size(13),
            ]
            .spacing(6)
            .align_items(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(120.0))
        .center_x()
        .center_y()
        .style(theme::Container::from(move |theme: &Theme| {
            let palette = theme.extended_palette();
            let (border_color, bg_color) = if is_hovering {
                (palette.primary.strong.color, palette.primary.weak.color)
            } else if is_processing {
                (palette.secondary.strong.color, palette.background.weak.color)
            } else {
                (palette.background.strong.color, palette.background.weak.color)
            };

            iced::widget::container::Appearance {
                background: Some(bg_color.into()),
                border_radius: 10.0.into(),
                border_width: 2.0,
                border_color,
                text_color: Some(palette.background.base.text),
            }
        }));

        let action_button_label = match self.mode {
            OperationMode::Auto => "Run",
            OperationMode::Compress => "Compress",
            OperationMode::Decompress => "Decompress",
        };

        let manual_row = row![
            text_input("Or paste a file path...", &self.manual_path)
                .on_input(Message::ManualPathChanged)
                .on_submit(Message::SubmitManualPath)
                .padding(10)
                .width(Length::Fill),
            button(
                text(action_button_label)
                    .horizontal_alignment(alignment::Horizontal::Center),
            )
            .padding([10, 18])
            .style(theme::Button::Primary)
            .on_press(Message::SubmitManualPath),
        ]
        .spacing(10)
        .align_items(Alignment::Center);

        let (status_text, status_color) = match &self.status {
            StatusBanner::Idle(msg) => (msg.as_str(), None),
            StatusBanner::Processing(msg) => (msg.as_str(), Some(Color::from_rgb(0.35, 0.70, 1.0))),
            StatusBanner::Success(msg) => (msg.as_str(), Some(Color::from_rgb(0.25, 0.80, 0.45))),
            StatusBanner::Error(msg) => (msg.as_str(), Some(Color::from_rgb(0.95, 0.35, 0.35))),
        };

        let status_label = match status_color {
            Some(color) => text(status_text).size(14).style(color),
            None => text(status_text).size(14),
        };

        let status_bar = container(status_label)
            .padding(12)
            .width(Length::Fill)
            .style(theme::Container::Box);

        let history_header = row![
            text(format!("Recent Activity ({})", self.history.len())).size(15),
            Space::with_width(Length::Fill),
            button(text("Clear").size(12))
                .style(theme::Button::Secondary)
                .padding([4, 10])
                .on_press(Message::ClearHistory),
        ]
        .align_items(Alignment::Center);

        let history_content: Element<'_, Message> = if self.history.is_empty() {
            container(text("No files processed yet.").size(13))
                .padding(12)
                .center_x()
                .width(Length::Fill)
                .into()
        } else {
            let items = self
                .history
                .iter()
                .map(|entry| match entry {
                    HistoryEntry::Success(res) => container(
                        column![
                            text(res.summary())
                                .size(13)
                                .style(Color::from_rgb(0.25, 0.80, 0.45)),
                            text(format!("Saved: {}", res.output_path.display())).size(12),
                        ]
                        .spacing(2),
                    )
                    .padding(10)
                    .width(Length::Fill)
                    .style(theme::Container::Box)
                    .into(),
                    HistoryEntry::Failure { path, error } => container(
                        column![
                            text(format!("Failed: {}", path.display()))
                                .size(13)
                                .style(Color::from_rgb(0.95, 0.35, 0.35)),
                            text(error).size(12),
                        ]
                        .spacing(2),
                    )
                    .padding(10)
                    .width(Length::Fill)
                    .style(theme::Container::Box)
                    .into(),
                })
                .collect();

            scrollable(column(items).spacing(8))
                .height(Length::Fill)
                .into()
        };

        let content = column![
            header,
            horizontal_rule(1),
            controls_card,
            drop_zone,
            manual_row,
            status_bar,
            history_header,
            history_content,
        ]
        .spacing(12)
        .padding(20)
        .width(Length::Fill)
        .height(Length::Fill);

        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
