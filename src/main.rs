use bevy_ecs::prelude::*;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use rand::Rng;
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, Paragraph},
};
use std::{
    collections::{HashSet, VecDeque},
    io,
    time::Duration,
};

// --- APP ARCHITECTURE ---

#[derive(Clone, Copy, PartialEq)]
enum AppScreen {
    Menu,
    Options,
    Game,
    Exiting,
}

#[derive(Clone, Copy, PartialEq)]
enum Difficulty {
    Easy,
    Medium,
    Hard,
    Expert,
}

struct AppState {
    screen: AppScreen,
    menu_index: usize,
    options_index: usize,
    difficulty: Difficulty,
}

// --- ECS COMPONENTS ---

#[derive(Component, Clone, Copy, PartialEq, Debug)]
struct Position {
    x: i32,
    y: i32,
}

#[derive(Component, Clone, Copy, PartialEq)]
enum TileStatus {
    Hidden,
    Revealed,
    Flagged,
}

#[derive(Component, Clone, Copy)]
struct Tile {
    is_mine: bool,
    neighbor_mines: u8,
    status: TileStatus,
}

// --- ECS RESOURCES ---

#[derive(Resource)]
struct GameConfig {
    width: i32,
    height: i32,
    mine_count: usize,
}

#[derive(Resource)]
struct GameSession {
    cursor: Position,
    game_over: bool,
    victory: bool,
    first_move: bool,
}

// --- MAIN ---

fn main() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app_state = AppState {
        screen: AppScreen::Menu,
        menu_index: 0,
        options_index: 0,
        difficulty: Difficulty::Medium,
    };

    let mut world = World::new();

    // ... inside main() ...

    // 4. Main Loop
    let mut should_render = true; // Flag to track if we need to draw

    loop {
        // A. RENDER (Only if the state changed)
        if should_render {
            terminal.draw(|frame| {
                let area = frame.area();
                match app_state.screen {
                    AppScreen::Menu => render_menu(frame, area, &app_state),
                    AppScreen::Options => render_options(frame, area, &app_state),
                    AppScreen::Game => render_game(frame, area, &mut world),
                    _ => {}
                }
            })?;
            should_render = false;
        }

        // B. INPUT POLLING
        // We utilize a longer poll timeout. Since we don't have animations (yet),
        // we can actually block longer. 50ms-100ms is snappy enough.
        // If you want 0% CPU, you can actually set this to effectively infinite,
        // but 100ms allows for future timers/animations.
        if event::poll(Duration::from_millis(100))? {
            let event = event::read()?;

            match event {
                Event::Resize(_, _) => {
                    terminal.autoresize()?;
                    should_render = true; // Resize always requires redraw
                }
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    // We only care about Key Press, not Release
                    match app_state.screen {
                        AppScreen::Menu => handle_menu_input(&mut world, &mut app_state, key.code),
                        AppScreen::Options => handle_options_input(&mut app_state, key.code),
                        AppScreen::Game => handle_game_input(&mut world, &mut app_state, key.code),
                        _ => {}
                    }
                    should_render = true; // Input happened, so we must redraw
                }
                _ => {}
            }
        }

        if app_state.screen == AppScreen::Exiting {
            break;
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

// --- RENDERING HELPERS ---

fn render_menu(frame: &mut ratatui::Frame, area: Rect, state: &AppState) {
    let vertical = Layout::vertical([
        Constraint::Percentage(30),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Min(0),
    ])
    .split(area);

    let title_text = vec![
        "  __  __ _                                                      ",
        " |  \\/  (_)                                                     ",
        " | \\  / |_ _ __   ___ _____      _____  ___ _ __   ___ _ __     ",
        " | |\\/| | | '_ \\ / _ \\ __\\ \\ /\\ / / _ \\/ _ \\ '_ \\ / _ \\ '__|    ",
        " | |  | | | | | |  __/\\__ \\ V  V /  __/  __/ |_) |  __/ |       ",
        " |_|  |_|_|_| |_|\\___||___/\\_/\\_/ \\___|\\___| .__/ \\___|_|       ",
        "                                           | |                  ",
        "                                           |_|                  ",
    ];
    let title_para = Paragraph::new(title_text.join("\n"))
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .alignment(Alignment::Center);
    frame.render_widget(title_para, vertical[1]);

    let menu_items = vec!["Start Game", "Options", "Quit"];
    let items: Vec<ListItem> = menu_items
        .iter()
        .enumerate()
        .map(|(i, &text)| {
            let style = if i == state.menu_index {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Gray)
            };
            let prefix = if i == state.menu_index { "> " } else { "  " };
            ListItem::new(format!("{}{}", prefix, text)).style(style)
        })
        .collect();

    let menu_layout = Layout::horizontal([
        Constraint::Percentage(40),
        Constraint::Percentage(20),
        Constraint::Percentage(40),
    ])
    .split(vertical[2]);

    frame.render_widget(
        List::new(items).block(Block::default().borders(Borders::NONE)),
        menu_layout[1],
    );
}

fn render_options(frame: &mut ratatui::Frame, area: Rect, state: &AppState) {
    let area = center_rect(area, 60, 50);

    let block = Block::default()
        .title(" Options ")
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::White).bg(Color::Black));

    frame.render_widget(Clear, area);
    frame.render_widget(block.clone(), area);

    let inner = block.inner(area);
    let layout = Layout::vertical([Constraint::Length(3), Constraint::Length(3)])
        .margin(2)
        .split(inner);

    let diff_text = match state.difficulty {
        Difficulty::Easy => "Easy (10x10 - 10 Mines)",
        Difficulty::Medium => "Medium (20x12 - 30 Mines)",
        Difficulty::Hard => "Hard (30x16 - 60 Mines)",
        Difficulty::Expert => "Expert (30x16 - 99 Mines)",
    };

    let diff_style = if state.options_index == 0 {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    };

    frame.render_widget(
        Paragraph::new(format!("Difficulty:\n< {} >", diff_text))
            .alignment(Alignment::Center)
            .style(diff_style),
        layout[0],
    );

    let back_style = if state.options_index == 1 {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    };
    frame.render_widget(
        Paragraph::new("Back to Menu")
            .alignment(Alignment::Center)
            .style(back_style),
        layout[1],
    );
}

fn render_game(frame: &mut ratatui::Frame, area: Rect, world: &mut World) {
    if !world.contains_resource::<GameConfig>() {
        return;
    }

    let (w, h, mines) = {
        let c = world.resource::<GameConfig>();
        (c.width, c.height, c.mine_count)
    };

    let (cursor_x, cursor_y, game_over, victory) = {
        let s = world.resource::<GameSession>();
        (s.cursor.x, s.cursor.y, s.game_over, s.victory)
    };

    let layout = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .split(area);

    let status = if game_over {
        Line::from("💥 GAME OVER 💥 - Press 'R' to Restart".red().bold())
    } else if victory {
        Line::from("🏆 VICTORY! 🏆 - Press 'R' to Restart".green().bold())
    } else {
        Line::from(vec![
            Span::raw("Mines: "),
            Span::styled(format!("{}", mines), Style::default().fg(Color::Red)),
            Span::raw(" | Cursor: "),
            Span::raw(format!("{},{}", cursor_x, cursor_y)),
        ])
    };

    frame.render_widget(
        Paragraph::new(status)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Minesweeper "),
            )
            .alignment(Alignment::Center),
        layout[0],
    );

    let board_block = Block::default().borders(Borders::ALL);
    let inner_area = board_block.inner(layout[1]);
    frame.render_widget(board_block, layout[1]);

    let grid_w = (w * 3) as u16;
    let grid_h = h as u16;
    let offset_x = inner_area.x + (inner_area.width.saturating_sub(grid_w)) / 2;
    let offset_y = inner_area.y + (inner_area.height.saturating_sub(grid_h)) / 2;

    let mut query = world.query::<(&Position, &Tile)>();
    for (pos, tile) in query.iter(world) {
        let draw_x = offset_x + (pos.x as u16 * 3);
        let draw_y = offset_y + (pos.y as u16);

        if draw_x >= inner_area.right() || draw_y >= inner_area.bottom() {
            continue;
        }

        let is_cursor = pos.x == cursor_x && pos.y == cursor_y;

        let (mut sym, mut style) = match tile.status {
            TileStatus::Hidden => (" · ", Style::default().fg(Color::DarkGray)),
            TileStatus::Flagged => (" 🚩", Style::default().fg(Color::Red)),
            TileStatus::Revealed => {
                if tile.is_mine {
                    (" 💣", Style::default().bg(Color::Red))
                } else {
                    match tile.neighbor_mines {
                        0 => ("   ", Style::default()),
                        1 => (" 1 ", Style::default().fg(Color::Blue)),
                        2 => (" 2 ", Style::default().fg(Color::Green)),
                        3 => (" 3 ", Style::default().fg(Color::Red)),
                        4 => (" 4 ", Style::default().fg(Color::Cyan)),
                        5 => (" 5 ", Style::default().fg(Color::Magenta)),
                        _ => (" ? ", Style::default().fg(Color::Yellow)),
                    }
                }
            }
        };

        if game_over && tile.is_mine && tile.status != TileStatus::Flagged {
            sym = " 💣";
            style = style.fg(Color::Red);
        }

        if is_cursor {
            style = style.bg(Color::White).fg(Color::Black);
        }

        frame.render_widget(
            Paragraph::new(sym).style(style),
            Rect::new(draw_x, draw_y, 3, 1),
        );
    }

    frame.render_widget(
        Paragraph::new("HJKL/Arrows: Move | Space: Reveal | F: Flag | R: Restart | M: Menu")
            .style(Style::default().fg(Color::DarkGray))
            .alignment(Alignment::Center),
        layout[2],
    );
}

// --- LOGIC HELPERS ---

fn reset_game(world: &mut World, difficulty: Difficulty) {
    world.clear_entities();

    let (w, h, mines) = match difficulty {
        Difficulty::Easy => (10, 10, 10),
        Difficulty::Medium => (20, 12, 30),
        Difficulty::Hard => (30, 16, 60),
        Difficulty::Expert => (30, 16, 99),
    };

    world.insert_resource(GameConfig {
        width: w,
        height: h,
        mine_count: mines,
    });
    world.insert_resource(GameSession {
        cursor: Position { x: w / 2, y: h / 2 },
        game_over: false,
        victory: false,
        first_move: true,
    });

    for y in 0..h {
        for x in 0..w {
            world.spawn((
                Position { x, y },
                Tile {
                    is_mine: false,
                    neighbor_mines: 0,
                    status: TileStatus::Hidden,
                },
            ));
        }
    }
}

// FIX 2: Now takes 'world' and calls reset_game immediately on start
fn handle_menu_input(world: &mut World, state: &mut AppState, key: KeyCode) {
    match key {
        KeyCode::Up | KeyCode::Char('k') => {
            if state.menu_index > 0 {
                state.menu_index -= 1;
            }
        }
        KeyCode::Down | KeyCode::Char('j') => {
            if state.menu_index < 2 {
                state.menu_index += 1;
            }
        }
        KeyCode::Enter | KeyCode::Char(' ') => match state.menu_index {
            0 => {
                // Initialize game BEFORE switching screens
                reset_game(world, state.difficulty);
                state.screen = AppScreen::Game;
            }
            1 => state.screen = AppScreen::Options,
            2 => state.screen = AppScreen::Exiting,
            _ => {}
        },
        KeyCode::Char('q') => state.screen = AppScreen::Exiting,
        _ => {}
    }
}

fn handle_options_input(state: &mut AppState, key: KeyCode) {
    match key {
        KeyCode::Up | KeyCode::Char('k') => state.options_index = 0,
        KeyCode::Down | KeyCode::Char('j') => state.options_index = 1,
        KeyCode::Left | KeyCode::Char('h') if state.options_index == 0 => {
            state.difficulty = match state.difficulty {
                Difficulty::Easy => Difficulty::Expert,
                Difficulty::Medium => Difficulty::Easy,
                Difficulty::Hard => Difficulty::Medium,
                Difficulty::Expert => Difficulty::Hard,
            };
        }
        KeyCode::Right | KeyCode::Char('l') if state.options_index == 0 => {
            state.difficulty = match state.difficulty {
                Difficulty::Easy => Difficulty::Medium,
                Difficulty::Medium => Difficulty::Hard,
                Difficulty::Hard => Difficulty::Expert,
                Difficulty::Expert => Difficulty::Easy,
            };
        }
        KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Esc => {
            state.screen = AppScreen::Menu;
        }
        _ => {}
    }
}

fn handle_game_input(world: &mut World, app_state: &mut AppState, key: KeyCode) {
    // Safety check just in case
    if !world.contains_resource::<GameConfig>() {
        reset_game(world, app_state.difficulty);
        return;
    }

    if key == KeyCode::Char('m') {
        app_state.screen = AppScreen::Menu;
        return;
    }
    if key == KeyCode::Char('r') {
        reset_game(world, app_state.difficulty);
        return;
    }
    if key == KeyCode::Char('q') {
        app_state.screen = AppScreen::Menu;
        return;
    }

    let mut action = None;
    {
        let (max_w, max_h) = {
            let config = world.resource::<GameConfig>();
            (config.width, config.height)
        };
        let mut session = world.resource_mut::<GameSession>();
        match key {
            KeyCode::Up | KeyCode::Char('k') => session.cursor.y = (session.cursor.y - 1).max(0),
            KeyCode::Down | KeyCode::Char('j') => {
                session.cursor.y = (session.cursor.y + 1).min(max_h - 1)
            }
            KeyCode::Left | KeyCode::Char('h') => session.cursor.x = (session.cursor.x - 1).max(0),
            KeyCode::Right | KeyCode::Char('l') => {
                session.cursor.x = (session.cursor.x + 1).min(max_w - 1)
            }
            KeyCode::Char(' ') => action = Some("reveal"),
            KeyCode::Char('f') => action = Some("flag"),
            _ => {}
        }
    }

    if let Some(act) = action {
        let cx = world.resource::<GameSession>().cursor.x;
        let cy = world.resource::<GameSession>().cursor.y;
        let game_over = world.resource::<GameSession>().game_over;

        if game_over {
            return;
        }

        if act == "flag" {
            let mut query = world.query::<(&Position, &mut Tile)>();
            for (pos, mut tile) in query.iter_mut(world) {
                if pos.x == cx && pos.y == cy {
                    tile.status = match tile.status {
                        TileStatus::Hidden => TileStatus::Flagged,
                        TileStatus::Flagged => TileStatus::Hidden,
                        s => s,
                    };
                }
            }
        } else if act == "reveal" {
            let first_move = world.resource::<GameSession>().first_move;
            if first_move {
                world.resource_mut::<GameSession>().first_move = false;
                generate_mines(world, cx, cy);
            }

            let mut hit_mine = false;
            let mut is_flagged = false;
            {
                let mut query = world.query::<(&Position, &Tile)>();
                for (pos, tile) in query.iter(world) {
                    if pos.x == cx && pos.y == cy {
                        if tile.status == TileStatus::Flagged {
                            is_flagged = true;
                        }
                        if tile.is_mine {
                            hit_mine = true;
                        }
                    }
                }
            }

            if !is_flagged {
                if hit_mine {
                    world.resource_mut::<GameSession>().game_over = true;
                    let mut query = world.query::<(&Position, &mut Tile)>();
                    for (pos, mut tile) in query.iter_mut(world) {
                        if pos.x == cx && pos.y == cy {
                            tile.status = TileStatus::Revealed;
                        }
                    }
                } else {
                    flood_fill(world, cx, cy);
                    check_victory(world);
                }
            }
        }
    }
}

fn generate_mines(world: &mut World, cx: i32, cy: i32) {
    let (w, h, count) = {
        let c = world.resource::<GameConfig>();
        (c.width, c.height, c.mine_count)
    };

    let mut rng = rand::thread_rng();
    let mut mines = HashSet::new();

    while mines.len() < count {
        let rx = rng.gen_range(0..w);
        let ry = rng.gen_range(0..h);
        if (rx - cx).abs() > 1 || (ry - cy).abs() > 1 {
            mines.insert((rx, ry));
        }
    }

    let mut query = world.query::<(&Position, &mut Tile)>();
    for (pos, mut tile) in query.iter_mut(world) {
        if mines.contains(&(pos.x, pos.y)) {
            tile.is_mine = true;
        }
    }

    let mine_set = mines;
    let mut query = world.query::<(&Position, &mut Tile)>();
    for (pos, mut tile) in query.iter_mut(world) {
        if !tile.is_mine {
            let mut c = 0;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    if mine_set.contains(&(pos.x + dx, pos.y + dy)) {
                        c += 1;
                    }
                }
            }
            tile.neighbor_mines = c;
        }
    }
}

fn flood_fill(world: &mut World, start_x: i32, start_y: i32) {
    let (w, h) = {
        let c = world.resource::<GameConfig>();
        (c.width, c.height)
    };

    let mut queue = VecDeque::new();
    queue.push_back((start_x, start_y));
    let mut visited = HashSet::new();

    while let Some((cx, cy)) = queue.pop_front() {
        if !visited.insert((cx, cy)) {
            continue;
        }

        let mut is_blank = false;
        let mut query = world.query::<(&Position, &mut Tile)>();
        for (pos, mut tile) in query.iter_mut(world) {
            if pos.x == cx && pos.y == cy {
                if tile.status != TileStatus::Flagged && tile.status != TileStatus::Revealed {
                    tile.status = TileStatus::Revealed;
                    if tile.neighbor_mines == 0 {
                        is_blank = true;
                    }
                } else if tile.status == TileStatus::Revealed && tile.neighbor_mines == 0 {
                    is_blank = true;
                }
            }
        }

        if is_blank {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 {
                        continue;
                    }
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx >= 0 && nx < w && ny >= 0 && ny < h {
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
    }
}

fn check_victory(world: &mut World) {
    let mut hidden_safe = 0;
    let mut query = world.query::<&Tile>();
    for tile in query.iter(world) {
        if !tile.is_mine && tile.status != TileStatus::Revealed {
            hidden_safe += 1;
        }
    }
    if hidden_safe == 0 {
        world.resource_mut::<GameSession>().victory = true;
    }
}

fn center_rect(area: Rect, w_percent: u16, h_percent: u16) -> Rect {
    let popup_layout = Layout::vertical([
        Constraint::Percentage((100 - h_percent) / 2),
        Constraint::Percentage(h_percent),
        Constraint::Percentage((100 - h_percent) / 2),
    ])
    .split(area);

    Layout::horizontal([
        Constraint::Percentage((100 - w_percent) / 2),
        Constraint::Percentage(w_percent),
        Constraint::Percentage((100 - w_percent) / 2),
    ])
    .split(popup_layout[1])[1]
}
