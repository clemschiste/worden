use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tokio::sync::oneshot;
use uuid::Uuid;

use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph, Wrap},
    Frame, Terminal,
};

use crate::{
    challenges::model::{ChallengeKind, ChallengeRequest},
    core::model::{AnswerOutcome, CoreCommand, CoreHandle, Response},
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Zone {
    AddWord,
    Challenge,
    Character,
    Stats,
}

impl Zone {
    fn all() -> [Zone; 4] {
        [Zone::AddWord, Zone::Challenge, Zone::Character, Zone::Stats]
    }

    fn label(&self) -> &'static str {
        match self {
            Zone::AddWord => "Add word",
            Zone::Challenge => "Challenge",
            Zone::Character => "Character",
            Zone::Stats => "Stats",
        }
    }
}

/// Action qu'un gestionnaire de zone peut demander à l'app d'exécuter.
enum AppAction {
    None,
    SwitchZone,
    SwitchZoneBack,
    Quit,
    ReloadChallenge,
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
    validation: Option<AnswerOutcome>,
    result_rx: Option<oneshot::Receiver<AnswerOutcome>>,
    feedback_until: Option<Instant>,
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
            feedback_until: None,
        }
    }

    fn set_challenge(&mut self, id: Uuid, word: String, context: String, empty: bool) {
        self.id = id;
        self.context = context;
        self.word = word;
        self.user_input = String::new();
        self.waiting = false;
        self.received = true;
        self.empty = empty;
        self.validation = None;
        self.result_rx = None;
        self.feedback_until = None;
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
        self.feedback_until = None;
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

struct StatsState {
    word_count: u32,
}

impl StatsState {
    fn new() -> Self {
        Self { word_count: 0 }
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
    sidebar_focused: bool,
    show_help: bool,
}

impl App {
    fn new() -> Self {
        Self {
            add_word: AddWordState::new(),
            challenge: ChallengeState::waiting(),
            character: CharacterState::new(),
            stats: StatsState::new(),
            active_zone: Zone::AddWord,
            current_challenge_kind: ChallengeKind::all()[1],
            should_quit: false,
            sidebar_focused: false,
            show_help: false,
        }
    }

    fn handle_key(&mut self, key: KeyEvent, core_handle: &CoreHandle) {
        // Ctrl+C is always safe to quit, even inside text inputs.
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'))
        {
            self.should_quit = true;
            return;
        }

        // While the help overlay is open, any close key dismisses it.
        if self.show_help {
            if matches!(
                key.code,
                KeyCode::Esc
                    | KeyCode::Enter
                    | KeyCode::F(1)
                    | KeyCode::Char('?')
                    | KeyCode::Char('q')
            ) {
                self.show_help = false;
            }
            return;
        }

        if key.code == KeyCode::F(1) {
            self.show_help = true;
            return;
        }

        if self.sidebar_focused {
            self.handle_sidebar_key(key);
            return;
        }

        // Esc always brings focus back to the sidebar.
        if key.code == KeyCode::Esc {
            self.sidebar_focused = true;
            return;
        }

        // '?' opens help in zones without a text input.
        if key.code == KeyCode::Char('?')
            && matches!(self.active_zone, Zone::Character | Zone::Stats)
        {
            self.show_help = true;
            return;
        }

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
                    AppAction::ReloadChallenge => {
                        self.add_word = form;
                        self.reload_challenge(core_handle);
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
                    AppAction::ReloadChallenge => {
                        self.challenge = chall;
                        self.reload_challenge(core_handle);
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
                    AppAction::ReloadChallenge => {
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
                    AppAction::ReloadChallenge => {
                        self.stats = stats;
                    }
                }
            }
        }
    }

    /// Reset the challenge state and ask the core for a new challenge.
    fn reload_challenge(&mut self, core_handle: &CoreHandle) {
        self.challenge.request();
        self.send_challenge_request(core_handle);
    }

    fn send_challenge_request(&self, core_handle: &CoreHandle) {
        let (response_tx, _response_rx) = oneshot::channel::<Result<(), AppError>>();
        let _ = core_handle
            .command_tx
            .try_send(CoreCommand::ChallengeRequest {
                request: ChallengeRequest {
                    kind: self.current_challenge_kind,
                    oneshot: response_tx,
                },
            });
    }

    // --- Sidebar navigation -------------------------------------------------

    fn handle_sidebar_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Up | KeyCode::Left | KeyCode::BackTab => self.switch_zone_back(),
            KeyCode::Down | KeyCode::Right | KeyCode::Tab => self.switch_zone(),
            KeyCode::Enter => self.sidebar_focused = false,
            KeyCode::Char('1') => {
                self.active_zone = Zone::AddWord;
                self.sidebar_focused = false;
            }
            KeyCode::Char('2') => {
                self.active_zone = Zone::Challenge;
                self.sidebar_focused = false;
            }
            KeyCode::Char('3') => {
                self.active_zone = Zone::Character;
                self.sidebar_focused = false;
            }
            KeyCode::Char('4') => {
                self.active_zone = Zone::Stats;
                self.sidebar_focused = false;
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => self.should_quit = true,
            KeyCode::Char('?') => self.show_help = true,
            _ => {}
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
            KeyCode::Up => {
                form.focus = form.focus.saturating_sub(1);
            }
            KeyCode::Down => {
                form.focus = (form.focus + 1).min(form.total_fields() - 1);
            }
            KeyCode::Enter => {
                if form.focus == form.total_fields() - 1 {
                    if Self::submit_word(form, core_handle) {
                        return AppAction::ReloadChallenge;
                    }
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

    fn submit_word(form: &mut AddWordState, core_handle: &CoreHandle) -> bool {
        match form.build_word_post() {
            Ok(entry) => match core_handle
                .command_tx
                .try_send(CoreCommand::Entry { entry })
            {
                Ok(()) => {
                    form.status = Some(Status::Info("Word added successfully.".into()));
                    *form = AddWordState::new();
                    true
                }
                Err(_) => {
                    form.status = Some(Status::Error("Failed to send command to core.".into()));
                    false
                }
            },
            Err(e) => {
                form.status = Some(Status::Error(format!("Validation error: {}", e)));
                false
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
            // Lock the challenge while its feedback is displayed.
            _ if chall.feedback_until.is_some() => {}
            KeyCode::Up => {
                let kinds = ChallengeKind::all();
                let idx = kinds
                    .iter()
                    .position(|k| *k == self.current_challenge_kind)
                    .unwrap_or(0);
                self.current_challenge_kind = kinds[(idx + kinds.len() - 1) % kinds.len()];

                let (result_tx, _) = oneshot::channel::<AnswerOutcome>();
                let _ = core_handle
                    .command_tx
                    .try_send(CoreCommand::ChallengeResponse {
                        id: chall.id,
                        response: Response::Skip,
                        oneshot: result_tx,
                    });
                chall.request();
                self.send_challenge_request(core_handle);
            }
            KeyCode::Down => {
                let kinds = ChallengeKind::all();
                let idx = kinds
                    .iter()
                    .position(|k| *k == self.current_challenge_kind)
                    .unwrap_or(0);
                self.current_challenge_kind = kinds[(idx + 1) % kinds.len()];

                // Sending response with a None value to get rid of the current challenge
                let (result_tx, _) = oneshot::channel::<AnswerOutcome>();
                let _ = core_handle
                    .command_tx
                    .try_send(CoreCommand::ChallengeResponse {
                        id: chall.id,
                        response: Response::Skip,
                        oneshot: result_tx,
                    });
                chall.request();
                self.send_challenge_request(core_handle);
            }
            KeyCode::Left | KeyCode::Right => {
                if chall.received || chall.waiting {
                    chall.request();
                    self.send_challenge_request(core_handle);
                }
            }
            KeyCode::Enter => {
                if chall.received && !chall.empty && chall.result_rx.is_none() {
                    let (result_tx, result_rx) = oneshot::channel::<AnswerOutcome>();
                    let _ = core_handle
                        .command_tx
                        .try_send(CoreCommand::ChallengeResponse {
                            id: chall.id,
                            response: Response::Answer {
                                response: chall.user_input.clone(),
                            },
                            oneshot: result_tx,
                        });
                    chall.result_rx = Some(result_rx);
                }
            }
            KeyCode::Backspace => {
                chall.user_input.pop();
                if matches!(chall.validation, Some(AnswerOutcome::Invalid)) {
                    chall.validation = None;
                }
            }
            KeyCode::Char(c) => {
                if matches!(chall.validation, Some(AnswerOutcome::Invalid)) {
                    chall.validation = None;
                }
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
        app.reload_challenge(&self);

        loop {
            // Poll pour un challenge produit par le core (non bloquant).
            if app.challenge.waiting {
                if let Ok(challenge) = self.challenge_rx.try_recv() {
                    app.challenge.set_challenge(
                        challenge.id,
                        challenge.word,
                        challenge.context,
                        challenge.empty,
                    );
                }
            }

            // Poll pour le résultat de validation d'une réponse envoyée (non bloquant).
            if let Some(mut rx) = app.challenge.result_rx.take() {
                match rx.try_recv() {
                    Ok(AnswerOutcome::Invalid) => {
                        // Empty answer: keep the current challenge and let the user retry.
                        app.challenge.validation = Some(AnswerOutcome::Invalid);
                        app.challenge.user_input.clear();
                        app.challenge.result_rx = None;
                    }
                    Ok(outcome) => {
                        // Keep the feedback visible for a moment before loading the next challenge.
                        app.challenge.validation = Some(outcome);
                        app.challenge.feedback_until = Some(Instant::now() + FEEDBACK_DURATION);
                        app.challenge.result_rx = None;
                    }
                    Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {
                        // Pas encore de résultat, on remet le receiver pour le prochain tour.
                        app.challenge.result_rx = Some(rx);
                    }
                    Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                        // Channel fermé : demander simplement un nouveau challenge.
                        app.reload_challenge(&self);
                    }
                }
            }

            if app
                .challenge
                .feedback_until
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                app.reload_challenge(&self);
            }

            // Keep the word count shown in Character / Stats in sync with the core.
            let word_count = self.snapshot_rx.borrow().word_count;
            app.character.known_words = word_count;
            app.stats.word_count = word_count;

            terminal
                .draw(|f| ui(f, &app))
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

            if crossterm::event::poll(Duration::from_millis(100))? {
                if let Event::Key(key) = crossterm::event::read()? {
                    if key.kind == KeyEventKind::Press {
                        app.handle_key(key, &self);
                    }
                }
            }

            if app.should_quit {
                break;
            }
        }

        Ok(())
    }
}

// --- Theme -----------------------------------------------------------------

const FEEDBACK_DURATION: Duration = Duration::from_millis(600);

const ACCENT: Color = Color::Rgb(200, 180, 150);
const ACCENT_SOFT: Color = Color::Rgb(230, 165, 20);
const MUTED: Color = Color::Rgb(150, 150, 180);
const BORDER: Color = Color::Rgb(65, 72, 104);
const SURFACE: Color = Color::Rgb(36, 40, 59);
const DARK: Color = Color::Rgb(17, 17, 27);
const SUCCESS: Color = Color::Rgb(166, 227, 161);
const ERROR: Color = Color::Rgb(243, 139, 168);

fn panel_block(title: impl Into<String>, active: bool) -> Block<'static> {
    let title = format!(" {} ", title.into());
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if active { ACCENT } else { BORDER }))
        .title(Line::from(Span::styled(
            title,
            Style::default()
                .fg(if active { ACCENT } else { MUTED })
                .add_modifier(Modifier::BOLD),
        )))
        .padding(Padding::new(1, 1, 0, 0))
}

fn ui(f: &mut Frame, app: &App) {
    let area = f.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(area);

    render_header(f, chunks[0]);

    if chunks[1].width >= 68 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(22), Constraint::Min(0)])
            .split(chunks[1]);
        render_sidebar(f, cols[0], app);
        render_pane(f, cols[1], app);
    } else {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(0)])
            .split(chunks[1]);
        render_top_tabs(f, rows[0], app);
        render_pane(f, rows[1], app);
    }

    render_footer(f, chunks[2], app);

    if app.show_help {
        render_help(f, area);
    }
}

fn render_header(f: &mut Frame, area: Rect) {
    let line = Line::from(vec![
        Span::styled(
            "  W O R D E N",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   vocabulary trainer", Style::default().fg(MUTED)),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn render_sidebar(f: &mut Frame, area: Rect, app: &App) {
    let block = panel_block("Menu", app.sidebar_focused);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(3)])
        .split(inner);

    let mut lines: Vec<Line> = vec![
        Line::from(Span::styled(
            " SECTIONS",
            Style::default().fg(MUTED).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];

    for (i, zone) in Zone::all().iter().enumerate() {
        let selected = *zone == app.active_zone;
        let style = if selected && app.sidebar_focused {
            Style::default()
                .fg(DARK)
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD)
        } else if selected {
            Style::default()
                .fg(ACCENT)
                .bg(SURFACE)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(MUTED)
        };
        let marker = if selected { "▌" } else { " " };
        lines.push(Line::from(Span::styled(
            format!("{} {}  {}", marker, i + 1, zone.label()),
            style,
        )));
        lines.push(Line::from(""));
    }
    f.render_widget(Paragraph::new(lines), rows[0]);

    let status = if app.sidebar_focused {
        "● menu focused"
    } else {
        "○ Esc for menu"
    };
    let hint = vec![
        Line::from(Span::styled(
            status,
            Style::default().fg(if app.sidebar_focused { ACCENT } else { MUTED }),
        )),
        Line::from(""),
        Line::from(Span::styled("Enter: open", Style::default().fg(MUTED))),
    ];
    f.render_widget(Paragraph::new(hint), rows[1]);
}

fn render_top_tabs(f: &mut Frame, area: Rect, app: &App) {
    let mut spans = vec![Span::raw(" ")];
    for (i, zone) in Zone::all().iter().enumerate() {
        let selected = *zone == app.active_zone;
        let style = if selected {
            Style::default()
                .fg(DARK)
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(MUTED)
        };
        spans.push(Span::styled(format!(" {} {} ", i + 1, zone.label()), style));
        spans.push(Span::raw(" "));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_pane(f: &mut Frame, area: Rect, app: &App) {
    let active = !app.sidebar_focused;
    match app.active_zone {
        Zone::AddWord => render_add_word(f, area, &app.add_word, active),
        Zone::Challenge => {
            render_challenge(f, area, &app.challenge, active, &app.current_challenge_kind)
        }
        Zone::Character => render_character(f, area, &app.character, active),
        Zone::Stats => render_stats(f, area, &app.stats, active),
    }
}

fn render_footer(f: &mut Frame, area: Rect, app: &App) {
    let hints: Vec<(&str, &str)> = if app.sidebar_focused {
        vec![
            ("↑↓", "select"),
            ("Enter", "open"),
            ("1–4", "jump"),
            ("q", "quit"),
            ("F1", "help"),
        ]
    } else {
        match app.active_zone {
            Zone::AddWord => vec![
                ("↑↓", "field"),
                ("←→", "change"),
                ("Enter", "confirm"),
                ("Tab", "section"),
                ("Esc", "menu"),
            ],
            Zone::Challenge => vec![
                ("Enter", "send"),
                ("↑↓", "kind"),
                ("←→", "new"),
                ("Tab", "section"),
                ("Esc", "menu"),
            ],
            Zone::Character | Zone::Stats => vec![
                ("Tab", "section"),
                ("Esc", "menu"),
                ("q", "quit"),
                ("?", "help"),
            ],
        }
    };

    let mut spans = vec![Span::raw("  ")];
    for (i, (key, desc)) in hints.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ·  ", Style::default().fg(BORDER)));
        }
        spans.push(Span::styled(
            *key,
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(" {}", desc),
            Style::default().fg(MUTED),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

// --- Add word ---------------------------------------------------------------

fn render_add_word(f: &mut Frame, area: Rect, form: &AddWordState, active: bool) {
    let block = panel_block("Add a word", active);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Word
            Constraint::Length(1), // Translation
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Type
            Constraint::Length(1), // Dynamic 1
            Constraint::Length(1), // Dynamic 2
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Submit
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Status
        ])
        .split(inner);

    let focus = form.focus;
    render_form_row(f, rows[0], "Word", &form.word, focus == 0 && active, false);
    render_form_row(
        f,
        rows[1],
        "Translation",
        &form.translation,
        focus == 1 && active,
        false,
    );

    render_form_row(
        f,
        rows[3],
        "Type",
        form.word_type.label(),
        focus == 2 && active,
        true,
    );

    render_form_row(
        f,
        rows[4],
        form.dynamic_label_1(),
        &form.dynamic_value_1(),
        focus == 3 && active,
        !is_dynamic_text_1(form),
    );
    render_form_row(
        f,
        rows[5],
        form.dynamic_label_2(),
        &form.dynamic_value_2(),
        focus == 4 && active,
        !is_dynamic_text_2(form),
    );

    let submit_focused = focus == form.total_fields() - 1 && active;
    let submit_style = if submit_focused {
        Style::default()
            .fg(DARK)
            .bg(ACCENT)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(ACCENT).bg(SURFACE)
    };
    let submit = Line::from(vec![
        Span::styled(if submit_focused { "▸ " } else { "  " }, submit_style),
        Span::styled(" Submit word (Enter) ", submit_style),
    ]);
    f.render_widget(Paragraph::new(submit), rows[7]);

    let status_line = match &form.status {
        Some(Status::Info(msg)) => Line::from(Span::styled(
            format!("  ✓ {}", msg),
            Style::default().fg(SUCCESS),
        )),
        Some(Status::Error(msg)) => Line::from(Span::styled(
            format!("  ✗ {}", msg),
            Style::default().fg(ERROR),
        )),
        None => Line::from(""),
    };
    f.render_widget(Paragraph::new(status_line), rows[9]);
}

fn render_form_row(
    f: &mut Frame,
    area: Rect,
    label: &str,
    value: &str,
    focused: bool,
    selector: bool,
) {
    let bg = if focused { SURFACE } else { Color::Reset };
    let marker_style = Style::default()
        .fg(if focused { ACCENT } else { MUTED })
        .bg(bg);
    let label_style = Style::default()
        .fg(if focused { ACCENT_SOFT } else { MUTED })
        .bg(bg);

    let mut spans = vec![
        Span::styled(if focused { "▸ " } else { "  " }, marker_style),
        Span::styled(format!("{:<18}", label), label_style),
    ];

    if selector {
        let arrow_style = Style::default()
            .fg(if focused { ACCENT } else { BORDER })
            .bg(bg);
        let value_style = Style::default()
            .fg(if focused { ACCENT } else { Color::Reset })
            .bg(bg)
            .add_modifier(if focused {
                Modifier::BOLD
            } else {
                Modifier::empty()
            });
        spans.push(Span::styled("‹ ", arrow_style));
        spans.push(Span::styled(value.to_string(), value_style));
        spans.push(Span::styled(" ›", arrow_style));
    } else if focused {
        spans.push(Span::styled(
            format!("{}█", value),
            Style::default().fg(Color::Reset).bg(bg),
        ));
    } else {
        spans.push(Span::styled(
            value.to_string(),
            Style::default().fg(Color::Reset).bg(bg),
        ));
    }

    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

// --- Challenge --------------------------------------------------------------

fn render_challenge(
    f: &mut Frame,
    area: Rect,
    chall: &ChallengeState,
    active: bool,
    current_kind: &ChallengeKind,
) {
    let block = panel_block(format!("Challenge · {}", current_kind.label()), active);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Kind selector
            Constraint::Length(1), // Spacer
            Constraint::Length(2), // Context
            Constraint::Length(1), // Spacer
            Constraint::Length(3), // Prompt card
            Constraint::Length(1), // Spacer
            Constraint::Length(3), // Answer box
            Constraint::Length(1), // Feedback
            Constraint::Min(0),
        ])
        .split(inner);

    let kind_line = Line::from(vec![
        Span::styled("Kind  ", Style::default().fg(MUTED)),
        Span::styled(
            format!("‹ {} ›", current_kind.label()),
            Style::default()
                .fg(if active { ACCENT } else { MUTED })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("   ↑/↓ change", Style::default().fg(MUTED)),
    ]);
    f.render_widget(Paragraph::new(kind_line), rows[0]);

    let context = Paragraph::new(chall.context.as_str())
        .style(Style::default().fg(MUTED))
        .wrap(Wrap { trim: true });
    f.render_widget(context, rows[2]);

    let prompt_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER))
        .padding(Padding::horizontal(1));
    let prompt_inner = prompt_block.inner(rows[4]);
    f.render_widget(prompt_block, rows[4]);

    let prompt_line = if chall.empty {
        Line::from(Span::styled(
            "No words yet — add a word to unlock challenges.",
            Style::default().fg(MUTED),
        ))
    } else if chall.waiting {
        Line::from(Span::styled(
            "Waiting for a challenge…",
            Style::default().fg(MUTED),
        ))
    } else {
        Line::from(Span::styled(
            format!("  {}  ", chall.word),
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ))
    };
    let prompt = Paragraph::new(prompt_line).alignment(Alignment::Center);
    f.render_widget(prompt, prompt_inner);

    let answer_border = if !active {
        BORDER
    } else {
        match chall.validation {
            Some(AnswerOutcome::Correct) => SUCCESS,
            Some(AnswerOutcome::Incorrect) => ERROR,
            Some(AnswerOutcome::Invalid) => ACCENT,
            None => ACCENT,
        }
    };

    let answer_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(answer_border))
        .title(Line::from(Span::styled(
            " Your answer ",
            Style::default().fg(MUTED),
        )))
        .padding(Padding::horizontal(1));
    let answer_inner = answer_block.inner(rows[6]);
    f.render_widget(answer_block, rows[6]);

    if chall.received && !chall.empty {
        let mut spans = vec![Span::styled(
            chall.user_input.clone(),
            Style::default().fg(Color::Reset),
        )];
        if active {
            spans.push(Span::styled(
                "█",
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ));
        }
        f.render_widget(Paragraph::new(Line::from(spans)), answer_inner);
    }

    let feedback = match chall.validation {
        Some(AnswerOutcome::Correct) => Line::from(vec![
            Span::styled(
                "✓ Correct!",
                Style::default().fg(SUCCESS).add_modifier(Modifier::BOLD),
            ),
            Span::styled("   Loading next challenge…", Style::default().fg(MUTED)),
        ]),
        Some(AnswerOutcome::Incorrect) => Line::from(vec![
            Span::styled(
                "✗ Not quite.",
                Style::default().fg(ERROR).add_modifier(Modifier::BOLD),
            ),
            Span::styled("   Loading next challenge…", Style::default().fg(MUTED)),
        ]),
        Some(AnswerOutcome::Invalid) => Line::from(vec![
            Span::styled(
                "✗ Empty response.",
                Style::default().fg(ERROR).add_modifier(Modifier::ITALIC),
            ),
            Span::styled("   Try again", Style::default().fg(MUTED)),
        ]),
        None => Line::from(""),
    };
    f.render_widget(Paragraph::new(feedback), rows[7]);
}

// --- Character --------------------------------------------------------------

fn render_character(f: &mut Frame, area: Rect, char_state: &CharacterState, active: bool) {
    let block = panel_block("Character", active);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(inner);

    render_card(
        f,
        rows[0],
        "KNOWN WORDS",
        &char_state.known_words.to_string(),
        ACCENT,
    );

    let preview_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER))
        .title(Line::from(Span::styled(
            " Preview ",
            Style::default().fg(MUTED),
        )))
        .padding(Padding::horizontal(1));
    let preview_inner = preview_block.inner(rows[2]);
    f.render_widget(preview_block, rows[2]);

    let preview = Paragraph::new(vec![
        Line::from(""),
        Line::from(Span::styled(
            "Your character will appear here.",
            Style::default().fg(MUTED),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "Add words and answer challenges to help it grow.",
            Style::default().fg(BORDER),
        )),
    ])
    .alignment(Alignment::Center)
    .wrap(Wrap { trim: true });
    f.render_widget(preview, preview_inner);
}

// --- Stats ------------------------------------------------------------------

fn render_stats(f: &mut Frame, area: Rect, stats: &StatsState, active: bool) {
    let block = panel_block("Stats", active);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(inner);

    let cards = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(10),
            Constraint::Length(1),
            Constraint::Min(10),
        ])
        .split(rows[0]);

    render_card(
        f,
        cards[0],
        "VOCABULARY",
        &format!("{} words", stats.word_count),
        ACCENT,
    );
    render_card(f, cards[2], "CHALLENGES", "—", MUTED);

    let placeholder_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER))
        .title(Line::from(Span::styled(
            " More stats ",
            Style::default().fg(MUTED),
        )))
        .padding(Padding::horizontal(1));
    let placeholder_inner = placeholder_block.inner(rows[2]);
    f.render_widget(placeholder_block, rows[2]);

    let placeholder = Paragraph::new(vec![
        Line::from(""),
        Line::from(Span::styled(
            "Accuracy, streaks and history will show up here.",
            Style::default().fg(MUTED),
        )),
    ])
    .alignment(Alignment::Center)
    .wrap(Wrap { trim: true });
    f.render_widget(placeholder, placeholder_inner);
}

fn render_card(f: &mut Frame, area: Rect, label: &str, value: &str, value_color: Color) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BORDER))
        .padding(Padding::new(2, 2, 0, 0));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let lines = vec![
        Line::from(Span::styled(
            label,
            Style::default().fg(MUTED).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            value.to_string(),
            Style::default()
                .fg(value_color)
                .add_modifier(Modifier::BOLD),
        )),
    ];
    f.render_widget(Paragraph::new(lines), inner);
}

// --- Help overlay -----------------------------------------------------------

fn render_help(f: &mut Frame, area: Rect) {
    if area.width < 20 || area.height < 8 {
        return;
    }
    let width = 64.min(area.width.saturating_sub(4));
    let height = 23.min(area.height.saturating_sub(2));
    let popup = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    f.render_widget(Clear, popup);

    let lines = vec![
        help_line("Tab / Shift+Tab", "Next / previous section"),
        help_line("Esc", "Focus the sidebar"),
        help_line("↑↓ / ←→", "Move inside the sidebar"),
        help_line("Enter", "Open the selected section"),
        help_line("1 – 4", "Jump directly to a section (sidebar)"),
        help_line("q", "Quit from sidebar / Character / Stats"),
        Line::from(""),
        Line::from(Span::styled(
            "ADD WORD",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )),
        help_line("↑ / ↓", "Move between fields"),
        help_line("← / →", "Change a selector"),
        help_line("Enter", "Confirm selector / submit"),
        Line::from(""),
        Line::from(Span::styled(
            "CHALLENGE",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )),
        help_line("Enter", "Send answer"),
        help_line("↑ / ↓", "Change challenge kind"),
        help_line("← / →", "New challenge"),
        Line::from(""),
        Line::from(Span::styled(
            "Ctrl+C always quits · F1 opens this help",
            Style::default().fg(MUTED),
        )),
    ];

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(ACCENT))
        .title(Line::from(Span::styled(
            " Keyboard shortcuts ",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )))
        .padding(Padding::uniform(1));

    f.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        popup,
    );
}

fn help_line(key: &str, description: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("  {:<18}", key),
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(description.to_string(), Style::default().fg(Color::Reset)),
    ])
}
