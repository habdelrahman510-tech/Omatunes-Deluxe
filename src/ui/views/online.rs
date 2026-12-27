use iced::widget::{button, column, container, row, scrollable, text_input, tooltip, Space};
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

fn menu_item(label: &'static str, message: Message) -> Element<'static, Message> {
    button(text(label).size(11).font(crate::ui::icons::UI_FONT))
        .on_press(message)
        .width(Length::Fill)
        .padding([5, 9])
        .style(|_theme, status| {
            let hovered = matches!(
                status,
                iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
            );
            iced::widget::button::Style {
                background: Some(iced::Background::Color(if hovered {
                    theme::surface0()
                } else {
                    theme::mantle()
                })),
                text_color: if hovered {
                    theme::accent()
                } else {
                    theme::text()
                },
                border: iced::Border {
                    color: theme::surface0(),
                    width: 1.0,
                    radius: 5.0.into(),
                },
                ..Default::default()
            }
        })
        .into()
}

fn row_menu(index: usize) -> Element<'static, Message> {
    let actions = column![
        menu_item("Play", Message::OnlinePlaySelected(index)),
        menu_item("＋ Queue", Message::OnlineQueueSelected(index)),
        menu_item("Play next", Message::OnlinePlayNextSelected(index)),
        menu_item("Save to Webby", Message::OnlineSaveSelected(index)),
        menu_item("↓ Download", Message::OnlineDownloadSelected(index)),
        menu_item("Radio", Message::OnlineRadioSelected(index)),
        menu_item("Artist page", Message::OnlineArtistSelected(index)),
    ]
    .spacing(3);

    container(actions)
        .width(Length::Fixed(168.0))
        .padding(6)
        .align_x(iced::alignment::Horizontal::Right)
        .style(|_| iced::widget::container::Style {
            background: Some(iced::Background::Color(theme::base())),
            border: iced::Border {
                color: theme::surface0(),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn result_row<'a>(state: &AppState, index: usize, compact: bool) -> Element<'a, Message> {
    let Some(result) = state.online_results.get(index) else {
        return Space::new(Length::Fill, Length::Fixed(0.0)).into();
    };
    let selected = state.online_selected == Some(index);
    let menu_open = state.online_row_menu == Some(index);
    let title_size = if compact { 12 } else { 13 };

    let select_body = row![
        column![
            text(result.title.clone())
                .size(title_size)
                .font(crate::ui::icons::UI_FONT_BOLD)
                .color(if selected {
                    theme::accent()
                } else {
                    theme::text()
                }),
            text(result.artist.clone())
                .size(11)
                .color(theme::subtext()),
        ]
        .spacing(3)
        .width(Length::Fill),
        text(duration_text(result.duration.as_secs()))
            .size(11)
            .color(theme::overlay0()),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let select = button(select_body)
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
        });

    let more_button = button(
        text("\u{f142}")
            .font(crate::ui::icons::NERD_FONT)
            .size(13)
            .color(if menu_open || selected {
                theme::accent()
            } else {
                theme::subtext()
            }),
    )
    .on_press(Message::OnlineRowMenu(index))
    .padding([7, 9])
    .style(move |_theme, status| {
        let hovered = matches!(
            status,
            iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed
        );
        iced::widget::button::Style {
            background: Some(iced::Background::Color(if hovered || menu_open {
                theme::surface0()
            } else {
                iced::Color::TRANSPARENT
            })),
            text_color: if hovered || menu_open {
                theme::accent()
            } else {
                theme::subtext()
            },
            border: iced::Border {
                color: if menu_open {
                    theme::accent()
                } else {
                    iced::Color::TRANSPARENT
                },
                width: if menu_open { 1.0 } else { 0.0 },
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    });

    let more = tooltip(
        more_button,
        text("More actions").size(11),
        tooltip::Position::Left,
    );

    let downloading = state
        .online_downloading
        .as_ref()
        .is_some_and(|(_, id)| id == &result.video_id);

    let mut line = row![select].spacing(4).align_y(Alignment::Center);
    if downloading {
        // Downloading wears a green arrow pulse and a DL tag, clearly different
        // from the accent search/prepare spinner, and it stays on this row.
        line = line.push(tooltip(
            container(
                row![
                    crate::ui::spinner::download_icon(state.spinner_frame, 12.0),
                    text("DL")
                        .size(10)
                        .font(crate::ui::icons::UI_FONT_BOLD)
                        .color(theme::green()),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding([3, 7])
            .style(|_| iced::widget::container::Style {
                background: Some(iced::Background::Color(theme::mantle())),
                border: iced::Border {
                    color: theme::green(),
                    width: 1.0,
                    radius: 999.0.into(),
                },
                ..Default::default()
            }),
            text("Downloading to your library").size(11),
            tooltip::Position::Left,
        ));
    }
    line = line.push(more);

    let mut item = column![line].spacing(4);
    if menu_open {
        item = item.push(row_menu(index));
    }

    container(item)
        .width(Length::Fill)
        .padding([2, 4])
        .style(|_| iced::widget::container::Style::default())
        .into()
}

fn search_row(state: &AppState) -> Element<'_, Message> {
    // iced's text_input uses Advanced shaping, so Latin stays in the UI font
    // while cosmic-text falls back to the bundled Noto Sans Arabic for Arabic.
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

fn collection_list(state: &AppState, limit: usize) -> Option<Element<'_, Message>> {
    if state.online_collections.is_empty() {
        return None;
    }
    let mut collections = column![].spacing(5);
    for collection in state.online_collections.iter().take(limit) {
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
                    text(label).size(13).color(theme::text()),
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

/// Status line that gains the shared braille pulse while Webby is working.
fn webby_status<'a>(state: &AppState) -> Element<'a, Message> {
    let mut line = row![].spacing(6).align_y(Alignment::Center);
    if state.online_busy {
        line = line.push(crate::ui::spinner::icon(state.spinner_frame, 11.0));
    }
    line = line.push(
        text(state.online_status.clone())
            .size(11)
            .color(if state.online_busy {
                theme::accent()
            } else {
                theme::subtext()
            }),
    );
    line.into()
}

/// A big centered pulse for the large Webby area while a search or preparation
/// would otherwise leave nothing but a status string on screen.
fn busy_body<'a>(state: &AppState) -> iced::widget::Column<'a, Message> {
    let preparing = state.online_preparing.is_some();
    column![
        crate::ui::spinner::icon(state.spinner_frame, 34.0),
        text(if preparing {
            "Preparing audio…".to_string()
        } else {
            state.online_status.clone()
        })
        .size(13)
        .color(theme::subtext()),
    ]
    .spacing(14)
    .align_x(Alignment::Center)
}

fn busy_panel<'a>(state: &AppState) -> Element<'a, Message> {
    container(busy_body(state))
        .width(Length::Fill)
        .padding([40, 20])
        .center_x(Length::Fill)
        .into()
}

/// Same pulse laid over an existing result list, so preparing a track from a
/// populated search still shows it in the middle of the large area.
fn busy_overlay<'a>(state: &AppState) -> Element<'a, Message> {
    container(busy_body(state))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

/// Far-right launcher. The main area owns the large result list.
fn launcher(state: &AppState) -> Element<'_, Message> {
    let header = row![
        text("\u{f0ac}")
            .font(crate::ui::icons::NERD_FONT_MONO)
            .size(18)
            .color(theme::accent()),
        text("Webby")
            .size(14)
            .font(crate::ui::icons::UI_FONT_BOLD)
            .color(theme::text()),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let content = column![
        header,
        webby_status(state),
        search_row(state),
        import_row(state),
        mode_row(state, true),
        pill(
            "Open Webby",
            Message::SelectViewMode(ViewMode::Online),
            true
        ),
    ]
    .spacing(8)
    .padding([10, 10]);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| iced::widget::container::Style {
            background: Some(iced::Background::Color(theme::base())),
            ..Default::default()
        })
        .into()
}

/// Main Webby play area: a large result list with per-row overflow menus.
fn main_view(state: &AppState) -> Element<'_, Message> {
    let header = row![
        text("\u{f0ac}")
            .font(crate::ui::icons::NERD_FONT_MONO)
            .size(24)
            .color(theme::accent()),
        column![
            text("Webby")
                .size(22)
                .font(crate::ui::icons::UI_FONT_BOLD)
                .color(theme::text()),
            webby_status(state),
        ]
        .spacing(2)
        .width(Length::Fill),
        text("↑/↓ navigate · Enter plays · double-click plays")
            .size(10)
            .color(theme::overlay0()),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut content = column![header].spacing(12).padding([18, 20]);
    if let Some(collections) = collection_list(state, 20) {
        content = content.push(collections);
    }

    let mut rows = column![].spacing(2);
    for index in 0..state.online_results.len() {
        rows = rows.push(result_row(state, index, false));
    }
    if state.online_results.is_empty() {
        if state.online_busy || state.online_preparing.is_some() {
            // Searching or preparing: the large area shows the pulse rather
            // than a dead list with a status line buried in the header.
            rows = rows.push(busy_panel(state));
        } else {
            rows = rows.push(
                container(
                    text(
                        "Use the Webby launcher on the right to search, import a URL, or open History.",
                    )
                    .size(12)
                    .color(theme::overlay0()),
                )
                .width(Length::Fill)
                .padding(20),
            );
        }
    }

    let list: Element<'_, Message> = scrollable(rows)
        .width(Length::Fill)
        .height(Length::Fill)
        .id(scrollable::Id::new("online_results_scroll"))
        .into();

    // Preparing from a populated search keeps the rows and lays the pulse over
    // them; an empty area shows the pulse directly.
    let list = if state.online_preparing.is_some() && !state.online_results.is_empty() {
        iced::widget::stack![list, busy_overlay(state)].into()
    } else {
        list
    };
    content = content.push(list);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| iced::widget::container::Style {
            background: Some(iced::Background::Color(theme::base())),
            ..Default::default()
        })
        .into()
}

/// `compact` is the far-right launcher; the main view is the full play area.
pub fn view(state: &AppState, compact: bool) -> Element<'_, Message> {
    if compact {
        launcher(state)
    } else {
        main_view(state)
    }
}
