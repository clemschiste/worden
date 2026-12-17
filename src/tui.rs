use std::io;
use std::time::Duration;

use crossterm::event::{Event, KeyCode, KeyEvent};
use tokio::sync::oneshot;
use uuid::Uuid;

use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
    Frame, Terminal,
};

use crate::{
    challenges::model::{ChallengeKind, ChallengeRequest},
    core::model::{CoreCommand, CoreHandle},
};
use crate::{
    core::error::AppError,
    words::model::{Adjective, Auxiliary, Gender, Noun, Verb, WordParams, WordPost},
};

#[derive(Clone, Copy, PartialEq)]
enum WordType {
    Noun,
    Verb,
    Adjective,
}

impl WordType {
    fn all() -> [WordType; 3] {
        [WordType::Noun, WordType::Verb, WordType::Adjective]
    }

    fn label(&self) -> &'static str {
        match self {
            WordType::Noun => "Noun",
            WordType::Verb => "Verb",
            WordType::Adjective => "Adjective",
        }
    }
}

enum Status {
    Info(String),
    Error(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Zone {
    AddWord,
    Challenge,
    Character,
    Stats,
}

/// Action qu'un gestionnaire de zone peut demander à l'app d'exécuter.
enum AppAction {
    None,
    SwitchZone,
    SwitchZoneBack,
    Quit,
}

struct AddWordState {
    word: String,
    translation: String,
    word_type: WordType,
    noun_gender: Gender,
    noun_plural: String,
    verb_past_participle: String,
    verb_auxiliary: Auxiliary,
    adj_superlative: String,
    adj_comparative: String,
    focus: usize,
    status: Option<Status>,
}

impl AddWordState {
    fn new() -> Self {
        Self {
            word: String::new(),
            translation: String::new(),
            word_type: WordType::Noun,
            noun_gender: Gender::De,
            noun_plural: String::new(),
            verb_past_participle: String::new(),
            verb_auxiliary: Auxiliary::Hebben,
            adj_superlative: String::new(),
            adj_comparative: String::new(),
            focus: 0,
            status: None,
        }
    }

    fn total_fields(&self) -> usize {
        6
    }

    fn dynamic_label_1(&self) -> &'static str {
        match self.word_type {
            WordType::Noun => "Gender",
            WordType::Verb => "Past participle",
            WordType::Adjective => "Superlative",
        }
    }

    fn dynamic_label_2(&self) -> &'static str {
        match self.word_type {
            WordType::Noun => "Plural",
            WordType::Verb => "Auxiliary",
            WordType::Adjective => "Comparative",
        }
    }

    fn dynamic_value_1(&self) -> String {
        match self.word_type {
            WordType::Noun => format!("{:?}", self.noun_gender),
            WordType::Verb => self.verb_past_participle.clone(),
            WordType::Adjective => self.adj_superlative.clone(),
        }
    }

    fn dynamic_value_2(&self) -> String {
        match self.word_type {
            WordType::Noun => self.noun_plural.clone(),
            WordType::Verb => format!("{:?}", self.verb_auxiliary),
            WordType::Adjective => self.adj_comparative.clone(),
        }
    }

    fn build_word_post(&self) -> Result<WordPost, String> {
        let params = match self.word_type {
            WordType::Noun => WordParams::Noun {
                params: Noun {
                    gender: self.noun_gender,
                    plural: self.noun_plural.clone(),
                },
            },
            WordType::Verb => WordParams::Verb {
                params: Verb {
                    past_participle: self.verb_past_participle.clone(),
                    auxiliary: self.verb_auxiliary,
                },
            },
            WordType::Adjective => WordParams::Adjective {
                params: Adjective {
                    superlative: self.adj_superlative.clone(),
                    comparative: self.adj_comparative.clone(),
                },
            },
        };
        WordPost::new(&self.word, &self.translation, params).map_err(|e| e.to_string())
    }
}

struct ChallengeState {
    id: Uuid,
    context: String,
    word: String,
    user_input: String,
    waiting: bool,
    received: bool,
    empty: bool,
    validation: Option<bool>,
    result_rx: Option<oneshot::Receiver<bool>>,
}

impl ChallengeState {
    fn waiting() -> Self {
        Self {
            id: Uuid::nil(),
            context: String::new(),
            word: String::new(),
            user_input: String::new(),
            waiting: true,
            received: false,
            empty: false,
            validation: None,
            result_rx: None,
        }
    }

    fn set_challenge(&mut self, id: Uuid, word: String, context: String) {
        self.id = id;
        self.context = context;
        self.word = word;
        self.user_input = String::new();
        self.waiting = false;
        self.received = true;
        self.empty = false;
        self.validation = None;
        self.result_rx = None;
    }

    fn request(&mut self) {
        self.id = Uuid::nil();
        self.context = String::new();
        self.word = String::new();
        self.user_input = String::new();
        self.waiting = true;
        self.received = false;
        self.empty = false;
        self.validation = None;
        self.result_rx = None;
    }
}

struct CharacterState {
    known_words: u32,
}

impl CharacterState {
    fn new() -> Self {
        Self { known_words: 0 }
    }
}

struct StatsState;

impl StatsState {
    fn new() -> Self {
        Self
    }
}

struct App {
    add_word: AddWordState,
    challenge: ChallengeState,
    character: CharacterState,
    stats: StatsState,
    active_zone: Zone,
    current_challenge_kind: ChallengeKind,
    should_quit: bool,
}

impl App {
    fn new() -> Self {
        Self {
            add_word: AddWordState::new(),
            challenge: ChallengeState::waiting(),
            character: CharacterState::new(),
            stats: StatsState::new(),
            active_zone: Zone::AddWord,
            current_challenge_kind: ChallengeKind::all()[0],
            should_quit: false,
        }
    }

    fn handle_key(&mut self, key: KeyEvent, core_handle: &CoreHandle) {
        // On extrait les champs pour pouvoir les emprunter mutablement séparément.
        match self.active_zone {
            Zone::AddWord => {
                let mut form = std::mem::replace(&mut self.add_word, AddWordState::new());
                match self.handle_add_word_key(key, &mut form, core_handle) {
                    AppAction::SwitchZone => {
                        self.switch_zone();
                        self.add_word = form;
                    }
                    AppAction::SwitchZoneBack => {
                        self.switch_zone_back();
                        self.add_word = form;
                    }
                    AppAction::Quit => {
                        self.should_quit = true;
                        self.add_word = form;
                    }
                    AppAction::None => {
                        self.add_word = form;
                    }
                }
            }
            Zone::Challenge => {
                let mut chall = std::mem::replace(&mut self.challenge, ChallengeState::waiting());
                match self.handle_challenge_key(key, &mut chall, core_handle) {
                    AppAction::SwitchZone => {
                        self.switch_zone();
                        self.challenge = chall;
                    }
                    AppAction::SwitchZoneBack => {
                        self.switch_zone_back();
                        self.challenge = chall;
                    }
                    AppAction::Quit => {
                        self.should_quit = true;
                        self.challenge = chall;
                    }
                    AppAction::None => {
                        self.challenge = chall;
                    }
                }
            }
            Zone::Character => {
                let mut char_state = std::mem::replace(&mut self.character, CharacterState::new());
                match self.handle_character_key(key, &mut char_state) {
                    AppAction::SwitchZone => {
                        self.switch_zone();
                        self.character = char_state;
                    }
                    AppAction::SwitchZoneBack => {
                        self.switch_zone_back();
                        self.character = char_state;
                    }
                    AppAction::Quit => {
                        self.should_quit = true;
                        self.character = char_state;
                    }
                    AppAction::None => {
                        self.character = char_state;
                    }
                }
            }
            Zone::Stats => {
                let mut stats = std::mem::replace(&mut self.stats, StatsState::new());
                match self.handle_stats_key(key, &mut stats) {
                    AppAction::SwitchZone => {
                        self.switch_zone();
                        self.stats = stats;
                    }
                    AppAction::SwitchZoneBack => {
                        self.switch_zone_back();
                        self.stats = stats;
                    }
                    AppAction::Quit => {
                        self.should_quit = true;
                        self.stats = stats;
                    }
                    AppAction::None => {
                        self.stats = stats;
                    }
                }
            }
        }
    }

    // --- Zone switching -----------------------------------------------------

    fn switch_zone(&mut self) {
        self.active_zone = match self.active_zone {
            Zone::AddWord => Zone::Challenge,
            Zone::Challenge => Zone::Character,
            Zone::Character => Zone::Stats,
            Zone::Stats => Zone::AddWord,
        };
    }

    fn switch_zone_back(&mut self) {
        self.active_zone = match self.active_zone {
            Zone::AddWord => Zone::Stats,
            Zone::Challenge => Zone::AddWord,
            Zone::Character => Zone::Challenge,
            Zone::Stats => Zone::Character,
        };
    }

    // --- Add word zone ------------------------------------------------------

    fn handle_add_word_key(
        &mut self,
        key: KeyEvent,
        form: &mut AddWordState,
        core_handle: &CoreHandle,
    ) -> AppAction {
        match key.code {
            KeyCode::Tab => {
                return AppAction::SwitchZone;
            }
            KeyCode::BackTab => {
                return AppAction::SwitchZoneBack;
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                return AppAction::Quit;
            }
            KeyCode::Esc => {
                form.focus = 0;
            }
            KeyCode::Up => {
                form.focus = form.focus.saturating_sub(1);
            }
            KeyCode::Down => {
                form.focus = (form.focus + 1).min(form.total_fields() - 1);
            }
            KeyCode::Enter => {
                if form.focus == form.total_fields() - 1 {
                    Self::submit_word(form, core_handle);
                } else if form.focus == 2 {
                    self.cycle_word_type(form);
                } else if form.focus == 3 {
                    self.cycle_dynamic_1(form);
                } else if form.focus == 4 {
                    self.cycle_dynamic_2(form);
                }
            }
            KeyCode::Left | KeyCode::Right => {
                if form.focus == 2 {
                    match key.code {
                        KeyCode::Right => self.cycle_word_type(form),
                        KeyCode::Left => {
                            let types = WordType::all();
                            let idx = types.iter().position(|t| *t == form.word_type).unwrap_or(0);
                            form.word_type = types[(idx + types.len() - 1) % types.len()];
                        }
                        _ => {}
                    }
                } else if form.focus == 3 {
                    match form.word_type {
                        WordType::Noun => {
                            form.noun_gender = match form.noun_gender {
                                Gender::De => Gender::Het,
                                Gender::Het => Gender::De,
                            };
                        }
                        WordType::Verb => {
                            let aux = [Auxiliary::Zijn, Auxiliary::Hebben, Auxiliary::Both];
                            let idx = aux
                                .iter()
                                .position(|a| *a == form.verb_auxiliary)
                                .unwrap_or(0);
                            match key.code {
                                KeyCode::Right => form.verb_auxiliary = aux[(idx + 1) % aux.len()],
                                KeyCode::Left => {
                                    form.verb_auxiliary = aux[(idx + aux.len() - 1) % aux.len()]
                                }
                                _ => {}
                            }
                        }
                        WordType::Adjective => {}
                    }
                } else if form.focus == 4 && matches!(form.word_type, WordType::Verb) {
                    let aux = [Auxiliary::Zijn, Auxiliary::Hebben, Auxiliary::Both];
                    let idx = aux
                        .iter()
                        .position(|a| *a == form.verb_auxiliary)
                        .unwrap_or(0);
                    match key.code {
                        KeyCode::Right => form.verb_auxiliary = aux[(idx + 1) % aux.len()],
                        KeyCode::Left => {
                            form.verb_auxiliary = aux[(idx + aux.len() - 1) % aux.len()]
                        }
                        _ => {}
                    }
                }
            }
            KeyCode::Backspace => match form.focus {
                0 => {
                    form.word.pop();
                }
                1 => {
                    form.translation.pop();
                }
                3 if is_dynamic_text_1(form) => match form.word_type {
                    WordType::Verb => {
                        form.verb_past_participle.pop();
                    }
                    WordType::Adjective => {
                        form.adj_superlative.pop();
                    }
                    _ => {}
                },
                4 if is_dynamic_text_2(form) => match form.word_type {
                    WordType::Noun => {
                        form.noun_plural.pop();
                    }
                    WordType::Adjective => {
                        form.adj_comparative.pop();
                    }
                    _ => {}
                },
                _ => {}
            },
            KeyCode::Char(c) => match form.focus {
                0 => {
                    form.word.push(c);
                }
                1 => {
                    form.translation.push(c);
                }
                3 if is_dynamic_text_1(form) => match form.word_type {
                    WordType::Verb => {
                        form.verb_past_participle.push(c);
                    }
                    WordType::Adjective => {
                        form.adj_superlative.push(c);
                    }
                    _ => {}
                },
                4 if is_dynamic_text_2(form) => match form.word_type {
                    WordType::Noun => {
                        form.noun_plural.push(c);
                    }
                    WordType::Adjective => {
                        form.adj_comparative.push(c);
                    }
                    _ => {}
                },
                _ => {}
            },
            _ => {}
        }
        AppAction::None
    }

    fn cycle_word_type(&self, form: &mut AddWordState) {
        let types = WordType::all();
        let idx = types.iter().position(|t| *t == form.word_type).unwrap_or(0);
        form.word_type = types[(idx + 1) % types.len()];
    }

    fn cycle_dynamic_1(&self, form: &mut AddWordState) {
        match form.word_type {
            WordType::Noun => {
                form.noun_gender = match form.noun_gender {
                    Gender::De => Gender::Het,
                    Gender::Het => Gender::De,
                };
            }
            WordType::Verb | WordType::Adjective => {}
        }
    }

    fn cycle_dynamic_2(&self, form: &mut AddWordState) {
        match form.word_type {
            WordType::Verb => {
                let aux = [Auxiliary::Zijn, Auxiliary::Hebben, Auxiliary::Both];
                let idx = aux
                    .iter()
                    .position(|a| *a == form.verb_auxiliary)
                    .unwrap_or(0);
                form.verb_auxiliary = aux[(idx + 1) % aux.len()];
            }
            _ => {}
        }
    }

    fn submit_word(form: &mut AddWordState, core_handle: &CoreHandle) {
        match form.build_word_post() {
            Ok(entry) => match core_handle
                .command_tx
                .try_send(CoreCommand::Entry { entry })
            {
                Ok(()) => {
                    form.status = Some(Status::Info("Word added successfully.".into()));
                    *form = AddWordState::new();
                }
                Err(_) => {
                    form.status = Some(Status::Error("Failed to send command to core.".into()));
                }
            },
            Err(e) => {
                form.status = Some(Status::Error(format!("Validation error: {}", e)));
            }
        }
    }

    // --- Challenge zone -----------------------------------------------------

    fn handle_challenge_key(
        &mut self,
        key: KeyEvent,
        chall: &mut ChallengeState,
        core_handle: &CoreHandle,
    ) -> AppAction {
        match key.code {
            KeyCode::Tab => {
                return AppAction::SwitchZone;
            }
            KeyCode::BackTab => {
                return AppAction::SwitchZoneBack;
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                return AppAction::Quit;
            }
            KeyCode::Up => {
                let kinds = ChallengeKind::all();
                let idx = kinds
                    .iter()
                    .position(|k| *k == self.current_challenge_kind)
                    .unwrap_or(0);
                self.current_challenge_kind = kinds[(idx + kinds.len() - 1) % kinds.len()];
            }
            KeyCode::Down => {
                let kinds = ChallengeKind::all();
                let idx = kinds
                    .iter()
                    .position(|k| *k == self.current_challenge_kind)
                    .unwrap_or(0);
                self.current_challenge_kind = kinds[(idx + 1) % kinds.len()];
            }
            KeyCode::Left | KeyCode::Right => {
                chall.request();
                let (core_response_tx, mut core_response_rx) =
                    oneshot::channel::<Result<(), AppError>>();

                let _ = core_handle
                    .command_tx
                    .try_send(CoreCommand::ChallengeRequest {
                        request: ChallengeRequest {
                            kind: self.current_challenge_kind,
                            oneshot: core_response_tx,
                        },
                    });

                if core_response_rx.try_recv().is_err() {
                    chall.received = false;
                    chall.empty = true;
                }
            }

            KeyCode::Enter => {
                if chall.received && !chall.empty {
                    let (result_tx, result_rx) = oneshot::channel::<bool>();
                    let _ = core_handle
                        .command_tx
                        .try_send(CoreCommand::ChallengeResponse {
                            id: chall.id,
                            response: chall.user_input.clone(),
                            oneshot: result_tx,
                        });
                    chall.result_rx = Some(result_rx);
                }
            }
            KeyCode::Backspace => {
                chall.user_input.pop();
            }
            KeyCode::Esc => {
                // Rien de spécial pour l'instant
            }
            KeyCode::Char(c) => {
                chall.user_input.push(c);
            }
            _ => {}
        }
        AppAction::None
    }

    // --- Character zone -----------------------------------------------------

    fn handle_character_key(
        &mut self,
        key: KeyEvent,
        _char_state: &mut CharacterState,
    ) -> AppAction {
        match key.code {
            KeyCode::Tab => {
                return AppAction::SwitchZone;
            }
            KeyCode::BackTab => {
                return AppAction::SwitchZoneBack;
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                return AppAction::Quit;
            }
            _ => {}
        }
        AppAction::None
    }

    // --- Stats zone ---------------------------------------------------------

    fn handle_stats_key(&mut self, key: KeyEvent, _stats: &mut StatsState) -> AppAction {
        match key.code {
            KeyCode::Tab => {
                return AppAction::SwitchZone;
            }
            KeyCode::BackTab => {
                return AppAction::SwitchZoneBack;
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => {
                return AppAction::Quit;
            }
            _ => {}
        }
        AppAction::None
    }
}

fn is_dynamic_text_1(form: &AddWordState) -> bool {
    matches!(form.word_type, WordType::Verb | WordType::Adjective)
}

fn is_dynamic_text_2(form: &AddWordState) -> bool {
    matches!(form.word_type, WordType::Noun | WordType::Adjective)
}

impl CoreHandle {
    pub fn run(
        mut self,
        terminal: &mut Terminal<impl ratatui::backend::Backend>,
    ) -> io::Result<()> {
        let mut app = App::new();

        // Demander un challenge dès le démarrage (affiché par défaut).
        let (core_response_tx, mut core_response_rx) = oneshot::channel::<Result<(), AppError>>();

        let _ = self.command_tx.try_send(CoreCommand::ChallengeRequest {
            request: ChallengeRequest {
                kind: ChallengeKind::PastParticipate,
                oneshot: core_response_tx,
            },
        });

        if core_response_rx.try_recv().is_err() {
            app.challenge.empty = true;
        }

        loop {
            // Poll pour un challenge produit par le core (non bloquant).
            if app.challenge.waiting {
                if let Ok(challenge) = self.challenge_rx.try_recv() {
                    app.challenge
                        .set_challenge(challenge.id, challenge.word, challenge.context);
                }
            }

            // Poll pour le résultat de validation d'une réponse envoyée (non bloquant).
            if let Some(mut rx) = app.challenge.result_rx.take() {
                match rx.try_recv() {
                    Ok(result) => {
                        app.challenge.validation = Some(result);
                    }
                    Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {
                        // Pas encore de résultat, on remet le receiver pour le prochain tour.
                        app.challenge.result_rx = Some(rx);
                    }
                    Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                        // Channel fermé, on considère comme échec.
                        app.challenge.validation = Some(false);
                    }
                }
            }

            terminal
                .draw(|f| ui(f, &app))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            if crossterm::event::poll(Duration::from_millis(100))? {
                if let Event::Key(key) = crossterm::event::read()? {
                    app.handle_key(key, &self);
                }
            }

            if app.should_quit {
                break;
            }
        }

        Ok(())
    }
}

// --- Palette douce ("fondue dans le terminal") -----------------------------

const BG_COLOR: Color = Color::Reset;
const TEXT_COLOR: Color = Color::Reset;
const ACTIVE_BG: Color = Color::DarkGray;
const ACTIVE_FG: Color = Color::White;
const HINT_COLOR: Color = Color::DarkGray;

fn ui(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // titre discret
            Constraint::Min(0),    // grille 2x2
            Constraint::Length(1), // barre d'aide en bas
        ])
        .split(f.area());

    // Titre discret (pas de bordure, pas de couleur flashy).
    let title = Paragraph::new("Worden — add a word / challenge")
        .style(Style::default().fg(HINT_COLOR).bg(BG_COLOR));
    f.render_widget(title, chunks[0]);

    // Grille 2x2 : deux rangées, deux colonnes.
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[1]);

    let top_row = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[0]);

    let bottom_row = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[1]);

    let add_word_active = app.active_zone == Zone::AddWord;
    let challenge_active = app.active_zone == Zone::Challenge;
    let character_active = app.active_zone == Zone::Character;
    let stats_active = app.active_zone == Zone::Stats;

    render_add_word(f, top_row[0], &app.add_word, add_word_active);
    render_challenge(
        f,
        top_row[1],
        &app.challenge,
        challenge_active,
        &app.current_challenge_kind,
    );
    render_character(f, bottom_row[0], &app.character, character_active);
    render_stats(f, bottom_row[1], &app.stats, stats_active);

    // Barre d'aide en bas (discrète, sans bordure).
    let bottom_text = match app.active_zone {
        Zone::AddWord => {
            let status_text = match &app.add_word.status {
                Some(Status::Info(msg)) => format!(" | {}", msg),
                Some(Status::Error(msg)) => format!(" | {}", msg),
                None => String::new(),
            };
            format!("Tab: next zone | Shift+Tab: previous zone | Up/Down: navigate | Enter: submit | q: quit{}", status_text)
        }
        Zone::Challenge => {
            format!(
                "Tab: next zone | Shift+Tab: previous zone | Up/Down: kind | Left/Right: new challenge | q: quit (current: {})",
                app.current_challenge_kind.label()
            )
        }
        Zone::Character => "Tab: next zone | Shift+Tab: previous zone | q: quit".to_string(),
        Zone::Stats => "Tab: next zone | Shift+Tab: previous zone | q: quit".to_string(),
    };
    let bottom = Paragraph::new(bottom_text)
        .style(Style::default().fg(HINT_COLOR).bg(BG_COLOR))
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(bottom, chunks[2]);
}

fn render_add_word(f: &mut Frame, area: Rect, form: &AddWordState, active: bool) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(if active {
            " Add a word (active) "
        } else {
            " Add a word "
        })
        .border_style(if active {
            Style::default().fg(ACTIVE_FG).bg(ACTIVE_BG)
        } else {
            Style::default().fg(HINT_COLOR)
        })
        .padding(1.into());
    f.render_widget(block.clone(), area);
    let inner = block.inner(area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Word
            Constraint::Length(1), // Translation
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Type
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Dynamic 1
            Constraint::Length(1), // Dynamic 2
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Submit
        ])
        .split(inner);

    let focused_style = Style::default().bg(ACTIVE_BG).fg(ACTIVE_FG);
    let normal_style = Style::default().fg(TEXT_COLOR).bg(BG_COLOR);

    let cursor = |focused: bool| if focused { "▶ " } else { "  " };

    // Word
    let word_prefix = cursor(form.focus == 0);
    let word =
        Paragraph::new(format!("{}Word: {}", word_prefix, form.word)).style(if form.focus == 0 {
            focused_style
        } else {
            normal_style
        });
    f.render_widget(word, chunks[0]);

    // Translation
    let trans_prefix = cursor(form.focus == 1);
    let translation = Paragraph::new(format!("{}Translation: {}", trans_prefix, form.translation))
        .style(if form.focus == 1 {
            focused_style
        } else {
            normal_style
        });
    f.render_widget(translation, chunks[1]);

    // Spacer
    let spacer1 = Paragraph::new("").style(normal_style);
    f.render_widget(spacer1, chunks[2]);

    // Type
    let type_prefix = cursor(form.focus == 2);
    let wtype = Paragraph::new(format!(
        "{}Type: {} (←/→ to change)",
        type_prefix,
        form.word_type.label()
    ))
    .style(if form.focus == 2 {
        focused_style
    } else {
        normal_style
    });
    f.render_widget(wtype, chunks[3]);

    // Spacer
    let spacer2 = Paragraph::new("").style(normal_style);
    f.render_widget(spacer2, chunks[4]);

    // Dynamic field 1
    let dyn1_prefix = cursor(form.focus == 3);
    let dyn1 = Paragraph::new(format!(
        "{}{}: {}",
        dyn1_prefix,
        form.dynamic_label_1(),
        form.dynamic_value_1()
    ))
    .style(if form.focus == 3 {
        focused_style
    } else {
        normal_style
    });
    f.render_widget(dyn1, chunks[5]);

    // Dynamic field 2
    let dyn2_prefix = cursor(form.focus == 4);
    let dyn2 = Paragraph::new(format!(
        "{}{}: {}",
        dyn2_prefix,
        form.dynamic_label_2(),
        form.dynamic_value_2()
    ))
    .style(if form.focus == 4 {
        focused_style
    } else {
        normal_style
    });
    f.render_widget(dyn2, chunks[6]);

    // Spacer
    let spacer3 = Paragraph::new("").style(normal_style);
    f.render_widget(spacer3, chunks[7]);

    // Submit
    let submit_prefix = cursor(form.focus == 5);
    let submit_style = if form.focus == 5 {
        focused_style
    } else {
        normal_style
    };
    let submit = Paragraph::new(format!("{}Submit (Enter)", submit_prefix)).style(submit_style);
    f.render_widget(submit, chunks[8]);
}

fn render_challenge(
    f: &mut Frame,
    area: Rect,
    chall: &ChallengeState,
    active: bool,
    current_kind: &ChallengeKind,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(if active {
            format!(" Challenge — {} (active) ", current_kind.label())
        } else {
            format!(" Challenge — {} ", current_kind.label())
        })
        .border_style(if active {
            Style::default().fg(ACTIVE_FG).bg(ACTIVE_BG)
        } else {
            Style::default().fg(HINT_COLOR)
        })
        .padding(1.into());
    f.render_widget(block.clone(), area);
    let inner = block.inner(area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(3),
        ])
        .split(inner);

    let normal_style = Style::default().fg(TEXT_COLOR).bg(BG_COLOR);

    // Titre de la zone défi.
    let title_para = Paragraph::new(chall.context.as_str())
        .style(normal_style)
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(title_para, chunks[0]);

    // Contenu du défi.
    let content = if chall.empty {
        "No words available.\nAdd a word on the left to enable challenges."
    } else if chall.waiting {
        "Request sent to core. Waiting for a challenge..."
    } else {
        &format!("Word: {}", chall.word)
    };
    let content_para = Paragraph::new(content)
        .style(normal_style)
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(content_para, chunks[1]);

    // Champ de saisie de la réponse.
    let input_style = if active {
        Style::default().bg(ACTIVE_BG).fg(ACTIVE_FG)
    } else {
        normal_style
    };
    let input_para = Paragraph::new(format!("Your answer: {}", chall.user_input))
        .style(input_style)
        .block(Block::default().borders(Borders::NONE));

    if !chall.empty {
        f.render_widget(input_para, chunks[2]);
    }

    // Feedback de validation.
    let feedback = if chall.empty || chall.waiting {
        String::new()
    } else if let Some(ok) = chall.validation {
        if ok {
            "Correct !".to_string()
        } else {
            "Incorrect.".to_string()
        }
    } else {
        "".to_string()
    };
    if !feedback.is_empty() {
        let feedback_style = if chall.validation == Some(true) {
            Style::default().fg(Color::Green).bg(BG_COLOR)
        } else if chall.validation == Some(false) {
            Style::default().fg(Color::Red).bg(BG_COLOR)
        } else {
            Style::default().fg(HINT_COLOR).bg(BG_COLOR)
        };
        let feedback_para = Paragraph::new(feedback)
            .style(feedback_style)
            .block(Block::default().borders(Borders::NONE));
        f.render_widget(feedback_para, chunks[3]);
    } else {
        let empty_para = Paragraph::new("")
            .style(normal_style)
            .block(Block::default().borders(Borders::NONE));
        f.render_widget(empty_para, chunks[3]);
    }

    // Astuce.
    let hint = Paragraph::new("Type your answer | Enter: send | Left / Right: new challenge")
        .style(Style::default().fg(HINT_COLOR).bg(BG_COLOR))
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(hint, chunks[4]);
}

fn render_character(f: &mut Frame, area: Rect, char_state: &CharacterState, active: bool) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(if active {
            " Character / known words (active) "
        } else {
            " Character / known words "
        })
        .border_style(if active {
            Style::default().fg(ACTIVE_FG).bg(ACTIVE_BG)
        } else {
            Style::default().fg(HINT_COLOR)
        })
        .padding(1.into());
    f.render_widget(block.clone(), area);
    let inner = block.inner(area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(inner);

    let normal_style = Style::default().fg(TEXT_COLOR).bg(BG_COLOR);

    // Nombre de mots connus.
    let count = Paragraph::new(format!("Known words: {}", char_state.known_words))
        .style(normal_style)
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(count, chunks[0]);

    // Emplacement réservé pour un personnage à animer plus tard.
    let placeholder = Paragraph::new("(Animated character to be added later)")
        .style(Style::default().fg(HINT_COLOR).bg(BG_COLOR))
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(placeholder, chunks[1]);

    // Astuce.
    let hint = Paragraph::new("Tab: next zone | Shift+Tab: previous zone")
        .style(Style::default().fg(HINT_COLOR).bg(BG_COLOR))
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(hint, chunks[2]);
}

fn render_stats(f: &mut Frame, area: Rect, _stats: &StatsState, active: bool) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(if active {
            " Stats (active) "
        } else {
            " Stats "
        })
        .border_style(if active {
            Style::default().fg(ACTIVE_FG).bg(ACTIVE_BG)
        } else {
            Style::default().fg(HINT_COLOR)
        })
        .padding(1.into());
    f.render_widget(block.clone(), area);
    let inner = block.inner(area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(inner);

    let placeholder = Paragraph::new("(Stats to be filled later)")
        .style(Style::default().fg(HINT_COLOR).bg(BG_COLOR))
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(placeholder, chunks[1]);

    let hint = Paragraph::new("Tab: next zone | Shift+Tab: previous zone")
        .style(Style::default().fg(HINT_COLOR).bg(BG_COLOR))
        .block(Block::default().borders(Borders::NONE));
    f.render_widget(hint, chunks[2]);
}
