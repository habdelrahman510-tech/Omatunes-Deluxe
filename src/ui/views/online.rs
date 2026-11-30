use iced::widget::{button, column, container, row, scrollable, text_input, Space};
use iced::{Alignment, Element, Length};

use crate::app::{AppState, Message, ViewMode};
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
    let title_size = if compact { 12 } else { 13 };
    let body = row![
        column![
            text(result.title.clone())
                .size(title_size)
                .font(crate::ui::icons::UI_FONT_BOLD)
                .color(if selected {
                    theme::accent()
                } else {
                    theme::text()
                }),
            text(result.artist.clone()).size(11).color(theme::subtext()),
        ]
        .spacing(3)
        .width(Length::Fill),
        text(duration_text(result.duration.as_secs()))
            .size(11)
            .color(theme::overlay0()),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    button(body)
        .on_press(Message::OnlineSelect(index))
        .width(Length::Fill)
        .padding([8, 10])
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
        })
        .into()
}

fn search_row(state: &AppState) -> Element<'_, Message> {
    row![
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
    .align_y(Alignment::Center)
    .into()
}

fn import_row(state: &AppState) -> Element<'_, Message> {
    row![
        text_input("Paste a YouTube URL", &state.online_import_query)
            .on_input(Message::OnlineImportChanged)
            .on_submit(Message::OnlineImport)
            .padding([6, 9])
            .size(12)
            .width(Length::Fill),
        pill("Import", Message::OnlineImport, false),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn mode_row(state: &AppState, with_more: bool) -> Element<'_, Message> {
    let mut controls = row![
        pill(
            "History",
            Message::OnlineHistory,
            state.online_mode == crate::app::online::OnlineMode::History
        ),
        pill("Clear", Message::OnlineClear, false),
    ]
    .spacing(6);
    if with_more && state.online_continuation.is_some() {
        controls = controls.push(pill("More", Message::OnlineMore, false));
    }
    controls.into()
}

fn collection_list(state: &AppState, compact: bool) -> Option<Element<'_, Message>> {
    if state.online_collections.is_empty() {
        return None;
    }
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
                        .size(if compact { 12 } else { 13 })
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
    Some(collections.into())
}

/// Minimal main-area launcher. The far-right panel owns the result list.
fn launcher(state: &AppState) -> Element<'_, Message> {
    let header = row![
        text("\u{f0ac}")
            .font(crate::ui::icons::NERD_FONT_MONO)
            .size(24)
            .color(theme::accent()),
        text("Webby")
            .size(24)
            .font(crate::ui::icons::UI_FONT_BOLD)
            .color(theme::text()),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let actions = row![
        pill(
            "Open panel",
            Message::SelectViewMode(ViewMode::Online),
            true
        ),
        pill("History", Message::OnlineHistory, false),
    ]
    .spacing(6);

    let card = container(
        column![
            header,
            text(state.online_status.clone())
                .size(12)
                .color(if state.online_busy {
                    theme::accent()
                } else {
                    theme::subtext()
                }),
            Space::with_height(6),
            search_row(state),
            import_row(state),
            actions,
            text("Double-click a result in the far-right panel to play.")
                .size(11)
                .color(theme::overlay0()),
        ]
        .spacing(10)
        .padding(24),
    )
    .max_width(620.0)
    .style(|_| iced::widget::container::Style {
        background: Some(iced::Background::Color(theme::mantle())),
        border: iced::Border {
            color: theme::surface0(),
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    });

    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(24)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

/// Far-right Webby panel with the full result list.
fn panel(state: &AppState) -> Element<'_, Message> {
    let header = row![
        text("\u{f0ac}")
            .font(crate::ui::icons::NERD_FONT_MONO)
            .size(18)
            .color(theme::accent()),
        column![
            text("Webby")
                .size(14)
                .font(crate::ui::icons::UI_FONT_BOLD)
                .color(theme::text()),
            text(state.online_status.clone())
                .size(11)
                .color(if state.online_busy {
                    theme::accent()
                } else {
                    theme::subtext()
                }),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut content = column![
        header,
        search_row(state),
        import_row(state),
        mode_row(state, true),
    ]
    .spacing(8)
    .padding([10, 10]);

    if let Some(collections) = collection_list(state, true) {
        content = content.push(collections);
    }

    let mut rows = column![].spacing(3);
    for index in 0..state.online_results.len() {
        rows = rows.push(result_row(state, index, true));
    }
    if state.online_results.is_empty() {
        rows = rows.push(
            container(
                text("Search above, or open History. Double-click a result to play.")
                    .size(11)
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
            .id(scrollable::Id::new("online_panel_scroll")),
    );

    let selected = state.online_selected.unwrap_or(0);
    let primary_actions = row![
        pill("＋ Queue", Message::OnlineQueueSelected(selected), false),
        pill("Next", Message::OnlinePlayNextSelected(selected), false),
        pill("Save", Message::OnlineSaveSelected(selected), false),
        pill(
            "↓ Download",
            Message::OnlineDownloadSelected(selected),
            false
        ),
    ]
    .spacing(6);
    let secondary_actions = row![
        pill("Radio", Message::OnlineRadioSelected(selected), false),
        pill("Artist", Message::OnlineArtistSelected(selected), false),
    ]
    .spacing(6);
    content = content.push(column![primary_actions, secondary_actions].spacing(6));

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| iced::widget::container::Style {
            background: Some(iced::Background::Color(theme::base())),
            ..Default::default()
        })
        .into()
}

/// `compact` is the far-right panel; the main view is a minimal launcher.
pub fn view(state: &AppState, compact: bool) -> Element<'_, Message> {
    if compact {
        panel(state)
    } else {
        launcher(state)
    }
}
