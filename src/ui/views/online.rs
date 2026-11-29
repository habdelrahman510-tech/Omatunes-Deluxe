use iced::widget::{button, column, container, row, scrollable, text_input, Space};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message};
use crate::online::SearchKind;
use crate::ui::theme;
use crate::ui::txt::text;

fn pill<'a>(label: impl Into<String>, message: Message, active: bool) -> Element<'a, Message> {
    let label = label.into();
    button(text(label).size(12).font(crate::ui::icons::UI_FONT))
        .on_press(message)
        .padding([5, 10])
        .style(move |_theme, status| {
            let hovered = matches!(
                status,
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
            );
            iced::widget::button::Style {
                background: Some(iced::Background::Color(if active || hovered {
                    theme::surface0()
                } else {
                    theme::mantle()
                })),
                text_color: if active {
                    theme::accent()
                } else {
                    theme::text()
                },
                border: iced::Border {
                    color: if active {
                        theme::accent()
                    } else {
                        theme::surface0()
                    },
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

fn duration_text(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn result_row<'a>(state: &AppState, index: usize, compact: bool) -> Element<'a, Message> {
    let Some(result) = state.online_results.get(index) else {
        return Space::new(Length::Fill, Length::Fixed(0.0)).into();
    };
    let selected = state.online_selected == Some(index);
    let title_size = if compact { 12 } else { 14 };
    let main = button(
        column![
            text(result.title.clone())
                .size(title_size)
                .font(crate::ui::icons::UI_FONT_BOLD)
                .color(if selected {
                    theme::accent()
                } else {
                    theme::text()
                }),
            row![
                text(result.artist.clone()).size(11).color(theme::subtext()),
                Space::with_width(8),
                text(duration_text(result.duration.as_secs()))
                    .size(11)
                    .color(theme::overlay0()),
            ]
            .spacing(2),
        ]
        .spacing(2),
    )
    .on_press(Message::OnlineSelect(index))
    .width(Length::Fill)
    .padding([7, 9])
    .style(move |_theme, status| {
        let hovered = matches!(
            status,
            iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
        );
        iced::widget::button::Style {
            background: Some(iced::Background::Color(if selected {
                theme::lerp_color(theme::surface0(), theme::accent(), 0.12)
            } else if hovered {
                theme::surface0()
            } else {
                iced::Color::TRANSPARENT
            })),
            text_color: theme::text(),
            border: iced::Border {
                color: if selected {
                    theme::accent()
                } else {
                    iced::Color::TRANSPARENT
                },
                width: if selected { 1.0 } else { 0.0 },
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    });

    let actions = row![
        pill("Play", Message::OnlinePlaySelected(index), selected),
        pill("Queue", Message::OnlineQueueSelected(index), false),
        pill("Next", Message::OnlinePlayNextSelected(index), false),
        pill("Radio", Message::OnlineRadioSelected(index), false),
        pill("Artist", Message::OnlineArtistSelected(index), false),
        pill("Save", Message::OnlineSaveSelected(index), false),
        pill("↓", Message::OnlineDownloadSelected(index), false),
    ]
    .spacing(5);

    let body: Element<'a, Message> = if compact {
        column![main, actions].into()
    } else {
        row![
            main.width(Length::FillPortion(3)),
            actions.width(Length::FillPortion(2))
        ]
        .align_y(Alignment::Center)
        .into()
    };

    container(body)
        .width(Length::Fill)
        .padding([0, 2])
        .style(|_| iced::widget::container::Style {
            background: None,
            border: iced::Border {
                color: theme::surface0(),
                width: 0.5,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Shared Online view. `compact` is the right-panel flavour; the main tab uses
/// the same state and messages with more breathing room.
pub fn view(state: &AppState, compact: bool) -> Element<'_, Message> {
    let header = column![
        row![
            text("\u{f0ac}")
                .font(crate::ui::icons::NERD_FONT_MONO)
                .size(if compact { 16 } else { 22 })
                .color(theme::accent()),
            text(if compact {
                "Online"
            } else {
                "Online · YouTube Music"
            })
            .size(if compact { 14 } else { 22 })
            .font(crate::ui::icons::UI_FONT_BOLD)
            .color(theme::text()),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        text(if state.online_busy {
            state.online_status.clone()
        } else {
            format!(
                "{} · {}",
                state.online_status,
                if state.online_kind == SearchKind::Songs && !state.online_results.is_empty() {
                    "no sign-in required"
                } else {
                    "public material only"
                }
            )
        },)
        .size(if compact { 11 } else { 12 })
        .color(if state.online_busy {
            theme::accent()
        } else {
            theme::subtext()
        }),
    ]
    .spacing(4);

    let search_row = row![
        text_input(
            "Search songs, albums, playlists, artists…",
            &state.online_query
        )
        .on_input(Message::OnlineQueryChanged)
        .on_submit(Message::OnlineSearch)
        .padding([6, 9])
        .size(13)
        .width(Length::Fill),
        pill(state.online_kind.label(), Message::OnlineKindNext, true),
        pill("Go", Message::OnlineSearch, false),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let import_row = row![
        text_input(
            "Paste a YouTube playlist or track URL",
            &state.online_import_query
        )
        .on_input(Message::OnlineImportChanged)
        .on_submit(Message::OnlineImport)
        .padding([6, 9])
        .size(13)
        .width(Length::Fill),
        pill("Import", Message::OnlineImport, false),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mode_row = row![
        pill(
            "History",
            Message::OnlineHistory,
            state.online_mode == crate::app::online::OnlineMode::History
        ),
        pill("Clear", Message::OnlineClear, false),
        if state.online_continuation.is_some() {
            pill("More", Message::OnlineMore, false)
        } else {
            Space::new(Length::Fixed(0.0), Length::Fixed(0.0)).into()
        },
    ]
    .spacing(6);

    let mut content = column![header, search_row, import_row, mode_row]
        .spacing(if compact { 8 } else { 14 })
        .padding(if compact { 10 } else { 20 });

    if !state.online_collections.is_empty() {
        let mut collections = column![].spacing(5);
        for collection in state
            .online_collections
            .iter()
            .take(if compact { 8 } else { 20 })
        {
            let label = if collection.subtitle.is_empty() {
                collection.title.clone()
            } else {
                format!("{} · {}", collection.title, collection.subtitle)
            };
            collections = collections.push(
                button(
                    row![
                        text("\u{f07b}")
                            .font(crate::ui::icons::NERD_FONT_MONO)
                            .size(12)
                            .color(theme::accent()),
                        text(label)
                            .size(if compact { 12 } else { 14 })
                            .color(theme::text()),
                    ]
                    .spacing(8),
                )
                .on_press(Message::OnlineOpenCollection(collection.clone()))
                .width(Length::Fill)
                .padding([6, 8])
                .style(|_theme, status| iced::widget::button::Style {
                    background: Some(iced::Background::Color(
                        if matches!(
                            status,
                            iced::widget::button::Status::Hovered
                                | iced::widget::button::Status::Pressed
                        ) {
                            theme::surface0()
                        } else {
                            theme::mantle()
                        },
                    )),
                    text_color: theme::text(),
                    border: iced::Border {
                        color: theme::surface0(),
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    ..Default::default()
                }),
            );
        }
        content = content.push(collections);
    }

    let mut rows = column![].spacing(3);
    for index in 0..state.online_results.len() {
        rows = rows.push(result_row(state, index, compact));
    }
    if state.online_results.is_empty() {
        rows = rows.push(
            container(
                text(
                    "Search above, or open History. Playback downloads into Omatunes' cache first.",
                )
                .size(12)
                .color(theme::overlay0()),
            )
            .width(Length::Fill)
            .padding(12),
        );
    }

    content = content.push(
        scrollable(rows)
            .width(Length::Fill)
            .height(Length::Fill)
            .id(scrollable::Id::new(if compact {
                "online_panel_scroll"
            } else {
                "online_main_scroll"
            })),
    );

    let selected = state.online_selected.unwrap_or(0);
    let footer = row![
        pill("▶ Play", Message::OnlinePlaySelected(selected), false),
        pill("＋ Queue", Message::OnlineQueueSelected(selected), false),
        pill("Save", Message::OnlineSaveSelected(selected), false),
        pill(
            "↓ Download",
            Message::OnlineDownloadSelected(selected),
            false
        ),
    ]
    .spacing(6);
    content = content.push(footer);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| iced::widget::container::Style {
            background: Some(iced::Background::Color(theme::base())),
            ..Default::default()
        })
        .into()
}
