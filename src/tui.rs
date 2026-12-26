use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use tokio::sync::oneshot;
use uuid::Uuid;

use ratatui::{
    Frame, Terminal,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph, Wrap},
};

use crate::{
    challenges::model::{ChallengeKind, ChallengeRequest},
    core::model::{AnswerOutcome, CoreCommand, CoreHandle, Response},
};
use crate::{
    core::error::AppError,
    languages::model::{Language, LanguagePost, LanguageRole},
    words::model::{
        Adjective, Auxiliary, Gender, Noun, Verb, WordEntry, WordParams, WordPost,
        WordTranslationPost,
    },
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
    Words,
    Languages,
    Stats,
}

impl Zone {
    fn all() -> [Zone; 5] {
        [
            Zone::AddWord,
            Zone::Challenge,
            Zone::Words,
            Zone::Languages,
            Zone::Stats,
        ]
    }

    fn label(&self) -> &'static str {
        match self {
            Zone::AddWord => "Add word",
            Zone::Challenge => "Challenge",
            Zone::Words => "Words",
            Zone::Languages => "Languages",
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

const F_WORD_LANG: usize = 0;
const F_WORD: usize = 1;
const F_TRANS_LANG: usize = 2;
const F_TRANSLATION: usize = 3;
const F_TYPE: usize = 4;
const F_DYN1: usize = 5;
const F_DYN2: usize = 6;
const F_SUBMIT: usize = 7;
const ADD_FIELD_COUNT: usize = 8;

struct AddWordState {
    language_code: String,
    word: String,
    translation_language_code: String,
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
    /// Language selectors only appear when editing an existing word.
    language_fields: bool,
}

impl AddWordState {
    fn new() -> Self {
        Self {
            language_code: "nl".to_string(),
            word: String::new(),
            translation_language_code: String::new(),
            translation: String::new(),
            word_type: WordType::Noun,
            noun_gender: Gender::De,
            noun_plural: String::new(),
            verb_past_participle: String::new(),
            verb_auxiliary: Auxiliary::Hebben,
            adj_superlative: String::new(),
            adj_comparative: String::new(),
            focus: F_WORD,
            status: None,
            language_fields: false,
        }
    }

    fn total_fields(&self) -> usize {
        ADD_FIELD_COUNT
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

    fn build_posts(&self) -> Result<(WordPost, WordTranslationPost), String> {
        if self.translation_language_code.trim().is_empty() {
            return Err(
                "no translation language configured — choose a default in the Languages section"
                    .to_string(),
            );
        }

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
        let entry =
            WordPost::new(&self.word, &self.language_code, params).map_err(|e| e.to_string())?;
        let translation =
            WordTranslationPost::new(&self.translation, &self.translation_language_code)
                .map_err(|e| e.to_string())?;

        Ok((entry, translation))
    }

    fn from_entry(entry: &WordEntry) -> Self {
        let mut state = Self::new();
        state.language_fields = true;
        state.word = entry.word.clone();
        state.language_code = entry.language_code.clone();
        if let Some(first) = entry.translations.first() {
            state.translation = first.word.clone();
            state.translation_language_code = first.language_code.clone();
        }
        match &entry.params {
            WordParams::Noun { params } => {
                state.word_type = WordType::Noun;
                state.noun_gender = params.gender;
                state.noun_plural = params.plural.clone();
            }
            WordParams::Verb { params } => {
                state.word_type = WordType::Verb;
                state.verb_past_participle = params.past_participle.clone();
                state.verb_auxiliary = params.auxiliary;
            }
            WordParams::Adjective { params } => {
                state.word_type = WordType::Adjective;
                state.adj_superlative = params.superlative.clone();
                state.adj_comparative = params.comparative.clone();
            }
        }
        state
    }

    /// New words always use the default languages chosen in the Languages panel.
    fn sync_default_languages(&mut self, studied_code: &str, translation_code: &str) {
        self.language_code = studied_code.to_string();
        self.translation_language_code = translation_code.to_string();
    }

    fn sync_languages(&mut self, languages: &[Language]) {
        let studied_ok = languages.iter().any(|language| {
            language.role == LanguageRole::Studied && language.code == self.language_code
        });
        if !studied_ok {
            let fallback = languages
                .iter()
                .find(|language| language.role == LanguageRole::Studied && language.code == "nl")
                .or_else(|| {
                    languages
                        .iter()
                        .find(|language| language.role == LanguageRole::Studied)
                });
            self.language_code = fallback.map(|l| l.code.clone()).unwrap_or_default();
        }

        let translation_ok = languages.iter().any(|language| {
            language.role == LanguageRole::Translation
                && language.code == self.translation_language_code
        });
        if !translation_ok {
            let fallback = languages
                .iter()
                .find(|language| {
                    language.role == LanguageRole::Translation && language.code == "fr"
                })
                .or_else(|| {
                    languages
                        .iter()
                        .find(|language| language.role == LanguageRole::Translation)
                });
            self.translation_language_code = fallback.map(|l| l.code.clone()).unwrap_or_default();
        }
    }

    fn push_char(&mut self, c: char) {
        match self.focus {
            F_WORD => self.word.push(c),
            F_TRANSLATION => self.translation.push(c),
            F_DYN1 if is_dynamic_text_1(self) => match self.word_type {
                WordType::Verb => self.verb_past_participle.push(c),
                WordType::Adjective => self.adj_superlative.push(c),
                _ => {}
            },
            F_DYN2 if is_dynamic_text_2(self) => match self.word_type {
                WordType::Noun => self.noun_plural.push(c),
                WordType::Adjective => self.adj_comparative.push(c),
                _ => {}
            },
            _ => {}
        }
    }

    fn pop_char(&mut self) {
        match self.focus {
            F_WORD => {
                self.word.pop();
            }
            F_TRANSLATION => {
                self.translation.pop();
            }
            F_DYN1 if is_dynamic_text_1(self) => match self.word_type {
                WordType::Verb => {
                    self.verb_past_participle.pop();
                }
                WordType::Adjective => {
                    self.adj_superlative.pop();
                }
                _ => {}
            },
            F_DYN2 if is_dynamic_text_2(self) => match self.word_type {
                WordType::Noun => {
                    self.noun_plural.pop();
                }
                WordType::Adjective => {
                    self.adj_comparative.pop();
                }
                _ => {}
            },
            _ => {}
        }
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum WordsMode {
    Navigation,
    Search,
    ConfirmDelete,
    Edit,
}

struct WordEditor {
    id: i64,
    form: AddWordState,
}

struct WordsState {
    items: Vec<WordEntry>,
    query: String,
    selected: usize,
    mode: WordsMode,
    editor: Option<WordEditor>,
    status: Option<Status>,
}

impl WordsState {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            query: String::new(),
            selected: 0,
            mode: WordsMode::Navigation,
            editor: None,
            status: None,
        }
    }

    fn filtered(&self) -> Vec<&WordEntry> {
        filter_words(&self.items, &self.query)
    }

    fn filtered_count(&self) -> usize {
        self.items
            .iter()
            .filter(|entry| matches_query(entry, &self.query))
            .count()
    }

    fn selected_entry(&self) -> Option<&WordEntry> {
        self.filtered().get(self.selected).copied()
    }

    fn clamp_selection(&mut self, count: usize) {
        if count == 0 {
            self.selected = 0;
        } else if self.selected >= count {
            self.selected = count - 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LanguagesMode {
    Navigation,
    Add,
}

struct LanguagesState {
    items: Vec<Language>,
    selected: usize,
    mode: LanguagesMode,
    code: String,
    name: String,
    role: LanguageRole,
    focus: usize,
    status: Option<Status>,
}

impl LanguagesState {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            selected: 0,
            mode: LanguagesMode::Navigation,
            code: String::new(),
            name: String::new(),
            role: LanguageRole::Translation,
            focus: 0,
            status: None,
        }
    }

    fn total_fields(&self) -> usize {
        4
    }

    fn reset_form(&mut self) {
        self.code.clear();
        self.name.clear();
        self.role = LanguageRole::Translation;
        self.focus = 0;
    }

    fn clamp_selection(&mut self) {
        if self.items.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.items.len() {
            self.selected = self.items.len() - 1;
        }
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
    words: WordsState,
    languages: LanguagesState,
    stats: StatsState,
    active_zone: Zone,
    current_challenge_kind: ChallengeKind,
    default_studied_language: String,
    default_translation_language: String,
    should_quit: bool,
    sidebar_focused: bool,
    show_help: bool,
}

impl App {
    fn new() -> Self {
        Self {
            add_word: AddWordState::new(),
            challenge: ChallengeState::waiting(),
            words: WordsState::new(),
            languages: LanguagesState::new(),
            stats: StatsState::new(),
            active_zone: Zone::AddWord,
            current_challenge_kind: ChallengeKind::all()[1],
            default_studied_language: String::new(),
            default_translation_language: String::new(),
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

        // Esc brings focus back to the sidebar, unless a Words/Languages sub-mode
        // (search, edit, delete confirmation, add form) needs to handle it first.
        if key.code == KeyCode::Esc
            && !(self.active_zone == Zone::Words && self.words.mode != WordsMode::Navigation)
            && !(self.active_zone == Zone::Languages && self.languages.mode == LanguagesMode::Add)
        {
            self.sidebar_focused = true;
            return;
        }

        // '?' opens help in zones without a text input.
        if key.code == KeyCode::Char('?')
            && (self.active_zone == Zone::Stats
                || (self.active_zone == Zone::Words && self.words.mode == WordsMode::Navigation)
                || (self.active_zone == Zone::Languages
                    && self.languages.mode == LanguagesMode::Navigation))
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
            Zone::Words => {
                let mut words = std::mem::replace(&mut self.words, WordsState::new());
                match self.handle_words_key(key, &mut words, core_handle) {
                    AppAction::SwitchZone => {
                        self.switch_zone();
                        self.words = words;
                    }
                    AppAction::SwitchZoneBack => {
                        self.switch_zone_back();
                        self.words = words;
                    }
                    AppAction::Quit => {
                        self.should_quit = true;
                        self.words = words;
                    }
                    AppAction::None => {
                        self.words = words;
                    }
                    AppAction::ReloadChallenge => {
                        self.words = words;
                    }
                }
            }
            Zone::Languages => {
                let mut languages = std::mem::replace(&mut self.languages, LanguagesState::new());
                match self.handle_languages_key(key, &mut languages, core_handle) {
                    AppAction::SwitchZone => {
                        self.switch_zone();
                        self.languages = languages;
                    }
                    AppAction::SwitchZoneBack => {
                        self.switch_zone_back();
                        self.languages = languages;
                    }
                    AppAction::Quit => {
                        self.should_quit = true;
                        self.languages = languages;
                    }
                    AppAction::None => {
                        self.languages = languages;
                    }
                    AppAction::ReloadChallenge => {
                        self.languages = languages;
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
                self.active_zone = Zone::Words;
                self.sidebar_focused = false;
            }
            KeyCode::Char('4') => {
                self.active_zone = Zone::Languages;
                self.sidebar_focused = false;
            }
            KeyCode::Char('5') => {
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
            Zone::Challenge => Zone::Words,
            Zone::Words => Zone::Languages,
            Zone::Languages => Zone::Stats,
            Zone::Stats => Zone::AddWord,
        };
    }

    fn switch_zone_back(&mut self) {
        self.active_zone = match self.active_zone {
            Zone::AddWord => Zone::Stats,
            Zone::Challenge => Zone::AddWord,
            Zone::Words => Zone::Challenge,
            Zone::Languages => Zone::Words,
            Zone::Stats => Zone::Languages,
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
                form.focus = move_add_focus(form.focus, false);
            }
            KeyCode::Down => {
                form.focus = move_add_focus(form.focus, true);
            }
            KeyCode::Enter => match form.focus {
                F_SUBMIT => {
                    if Self::submit_word(form, core_handle) {
                        return AppAction::ReloadChallenge;
                    }
                }
                F_WORD_LANG => {
                    form.language_code = cycle_language_code(
                        &form.language_code,
                        LanguageRole::Studied,
                        &self.languages.items,
                        true,
                    );
                }
                F_TRANS_LANG => {
                    form.translation_language_code = cycle_language_code(
                        &form.translation_language_code,
                        LanguageRole::Translation,
                        &self.languages.items,
                        true,
                    );
                }
                F_TYPE => self.cycle_word_type(form),
                F_DYN1 => cycle_dynamic(form, F_DYN1, true),
                F_DYN2 => cycle_dynamic(form, F_DYN2, true),
                _ => {}
            },
            KeyCode::Left | KeyCode::Right => {
                let forward = key.code == KeyCode::Right;
                match form.focus {
                    F_WORD_LANG => {
                        form.language_code = cycle_language_code(
                            &form.language_code,
                            LanguageRole::Studied,
                            &self.languages.items,
                            forward,
                        );
                    }
                    F_TRANS_LANG => {
                        form.translation_language_code = cycle_language_code(
                            &form.translation_language_code,
                            LanguageRole::Translation,
                            &self.languages.items,
                            forward,
                        );
                    }
                    F_TYPE => {
                        let types = WordType::all();
                        let idx = types.iter().position(|t| *t == form.word_type).unwrap_or(0);
                        let next = if forward {
                            (idx + 1) % types.len()
                        } else {
                            (idx + types.len() - 1) % types.len()
                        };
                        form.word_type = types[next];
                    }
                    F_DYN1 => cycle_dynamic(form, F_DYN1, forward),
                    F_DYN2 => cycle_dynamic(form, F_DYN2, forward),
                    _ => {}
                }
            }
            KeyCode::Backspace => form.pop_char(),
            KeyCode::Char(c) => form.push_char(c),
            _ => {}
        }
        AppAction::None
    }

    fn cycle_word_type(&self, form: &mut AddWordState) {
        let types = WordType::all();
        let idx = types.iter().position(|t| *t == form.word_type).unwrap_or(0);
        form.word_type = types[(idx + 1) % types.len()];
    }

    fn submit_word(form: &mut AddWordState, core_handle: &CoreHandle) -> bool {
        match form.build_posts() {
            Ok((entry, translation)) => match core_handle
                .command_tx
                .try_send(CoreCommand::Entry { entry, translation })
            {
                Ok(()) => {
                    *form = AddWordState::new();
                    form.status = Some(Status::Info("Word/translation saved successfully.".into()));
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

    // --- Words zone ---------------------------------------------------------

    fn handle_words_key(
        &mut self,
        key: KeyEvent,
        words: &mut WordsState,
        core_handle: &CoreHandle,
    ) -> AppAction {
        match key.code {
            KeyCode::Tab => return AppAction::SwitchZone,
            KeyCode::BackTab => return AppAction::SwitchZoneBack,
            _ => {}
        }

        match words.mode {
            WordsMode::Navigation => self.handle_words_navigation_key(key, words),
            WordsMode::Search => self.handle_words_search_key(key, words),
            WordsMode::ConfirmDelete => {
                self.handle_words_confirm_delete_key(key, words, core_handle)
            }
            WordsMode::Edit => self.handle_words_edit_key(key, words, core_handle),
        }
    }

    fn handle_words_navigation_key(&mut self, key: KeyEvent, words: &mut WordsState) -> AppAction {
        match key.code {
            KeyCode::Up => {
                words.selected = words.selected.saturating_sub(1);
            }
            KeyCode::Down => {
                let count = words.filtered_count();
                if words.selected + 1 < count {
                    words.selected += 1;
                }
            }
            KeyCode::Char('/') => {
                words.mode = WordsMode::Search;
                words.status = None;
            }
            KeyCode::Enter => self.start_word_edit(words),
            KeyCode::Char('d') | KeyCode::Char('D') | KeyCode::Delete => {
                if words.selected_entry().is_some() {
                    words.mode = WordsMode::ConfirmDelete;
                    words.status = None;
                }
            }
            KeyCode::Char('q') | KeyCode::Char('Q') => return AppAction::Quit,
            _ => {}
        }
        AppAction::None
    }

    fn handle_words_search_key(&mut self, key: KeyEvent, words: &mut WordsState) -> AppAction {
        match key.code {
            KeyCode::Esc => {
                words.query.clear();
                words.selected = 0;
                words.mode = WordsMode::Navigation;
            }
            KeyCode::Enter => self.start_word_edit(words),
            KeyCode::Up => {
                words.selected = words.selected.saturating_sub(1);
            }
            KeyCode::Down => {
                let count = words.filtered_count();
                if words.selected + 1 < count {
                    words.selected += 1;
                }
            }
            KeyCode::Backspace => {
                words.query.pop();
                words.selected = 0;
            }
            KeyCode::Char(c) => {
                words.query.push(c);
                words.selected = 0;
            }
            _ => {}
        }
        AppAction::None
    }

    fn handle_words_confirm_delete_key(
        &mut self,
        key: KeyEvent,
        words: &mut WordsState,
        core_handle: &CoreHandle,
    ) -> AppAction {
        match key.code {
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                words.mode = WordsMode::Navigation;
            }
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                if let Some((id, label)) = words
                    .selected_entry()
                    .map(|entry| (entry.id, entry.word.clone()))
                {
                    match core_handle
                        .command_tx
                        .try_send(CoreCommand::DeleteEntry { id })
                    {
                        Ok(()) => {
                            words.status = Some(Status::Info(format!("Deleted '{}'.", label)));
                        }
                        Err(_) => {
                            words.status =
                                Some(Status::Error("Failed to send command to core.".into()));
                        }
                    }
                }
                words.mode = WordsMode::Navigation;
            }
            _ => {}
        }
        AppAction::None
    }

    fn handle_words_edit_key(
        &mut self,
        key: KeyEvent,
        words: &mut WordsState,
        core_handle: &CoreHandle,
    ) -> AppAction {
        match key.code {
            KeyCode::Esc => {
                words.editor = None;
                words.mode = WordsMode::Navigation;
            }
            KeyCode::Up => {
                if let Some(editor) = words.editor.as_mut() {
                    move_edit_focus(&mut editor.form, false);
                }
            }
            KeyCode::Down => {
                if let Some(editor) = words.editor.as_mut() {
                    move_edit_focus(&mut editor.form, true);
                }
            }
            KeyCode::Left => {
                if let Some(editor) = words.editor.as_mut() {
                    cycle_edit_selector(&mut editor.form, false, &self.languages.items);
                }
            }
            KeyCode::Right => {
                if let Some(editor) = words.editor.as_mut() {
                    cycle_edit_selector(&mut editor.form, true, &self.languages.items);
                }
            }
            KeyCode::Enter => {
                let mut updated = false;
                if let Some(editor) = words.editor.as_mut() {
                    if editor.form.focus == F_SUBMIT {
                        match editor.form.build_posts() {
                            Ok((entry, translation)) => {
                                let id = editor.id;
                                match core_handle.command_tx.try_send(CoreCommand::UpdateEntry {
                                    id,
                                    entry,
                                    translation,
                                }) {
                                    Ok(()) => updated = true,
                                    Err(_) => {
                                        editor.form.status = Some(Status::Error(
                                            "Failed to send command to core.".into(),
                                        ));
                                    }
                                }
                            }
                            Err(e) => {
                                editor.form.status =
                                    Some(Status::Error(format!("Validation error: {}", e)));
                            }
                        }
                    } else {
                        cycle_edit_selector(&mut editor.form, true, &self.languages.items);
                    }
                }
                if updated {
                    words.editor = None;
                    words.mode = WordsMode::Navigation;
                    words.status = Some(Status::Info("Word updated.".into()));
                }
            }
            KeyCode::Backspace => {
                if let Some(editor) = words.editor.as_mut() {
                    editor.form.pop_char();
                }
            }
            KeyCode::Char(c) => {
                if let Some(editor) = words.editor.as_mut() {
                    editor.form.push_char(c);
                }
            }
            _ => {}
        }
        AppAction::None
    }

    fn start_word_edit(&self, words: &mut WordsState) {
        let editor = words.selected_entry().map(|entry| WordEditor {
            id: entry.id,
            form: AddWordState::from_entry(entry),
        });
        if let Some(editor) = editor {
            words.editor = Some(editor);
            words.mode = WordsMode::Edit;
            words.status = None;
        }
    }

    // --- Languages zone -----------------------------------------------------

    fn handle_languages_key(
        &mut self,
        key: KeyEvent,
        languages: &mut LanguagesState,
        core_handle: &CoreHandle,
    ) -> AppAction {
        match key.code {
            KeyCode::Tab => return AppAction::SwitchZone,
            KeyCode::BackTab => return AppAction::SwitchZoneBack,
            _ => {}
        }

        match languages.mode {
            LanguagesMode::Navigation => match key.code {
                KeyCode::Up => {
                    languages.selected = languages.selected.saturating_sub(1);
                }
                KeyCode::Down => {
                    if !languages.items.is_empty() && languages.selected + 1 < languages.items.len()
                    {
                        languages.selected += 1;
                    }
                }
                KeyCode::Char('a') | KeyCode::Char('A') => {
                    languages.mode = LanguagesMode::Add;
                    languages.status = None;
                    languages.reset_form();
                }
                KeyCode::Enter => {
                    if let Some(language) = languages.items.get(languages.selected).cloned() {
                        match core_handle
                            .command_tx
                            .try_send(CoreCommand::SetDefaultLanguage {
                                code: language.code.clone(),
                                role: language.role,
                            }) {
                            Ok(()) => {
                                languages.status = Some(Status::Info(format!(
                                    "Default {} language set to '{}'.",
                                    language.role.label().to_lowercase(),
                                    language.code
                                )));
                            }
                            Err(_) => {
                                languages.status =
                                    Some(Status::Error("Failed to send command to core.".into()));
                            }
                        }
                    }
                }
                KeyCode::Char('q') | KeyCode::Char('Q') => return AppAction::Quit,
                _ => {}
            },
            LanguagesMode::Add => match key.code {
                KeyCode::Esc => {
                    languages.mode = LanguagesMode::Navigation;
                    languages.reset_form();
                    languages.status = None;
                }
                KeyCode::Up => {
                    languages.focus = languages.focus.saturating_sub(1);
                }
                KeyCode::Down => {
                    languages.focus = (languages.focus + 1).min(languages.total_fields() - 1);
                }
                KeyCode::Left | KeyCode::Right => {
                    if languages.focus == 2 {
                        languages.role = match languages.role {
                            LanguageRole::Studied => LanguageRole::Translation,
                            LanguageRole::Translation => LanguageRole::Studied,
                        };
                    }
                }
                KeyCode::Enter => match languages.focus {
                    0 | 1 => {
                        languages.focus = (languages.focus + 1).min(languages.total_fields() - 1);
                    }
                    2 => {
                        languages.role = match languages.role {
                            LanguageRole::Studied => LanguageRole::Translation,
                            LanguageRole::Translation => LanguageRole::Studied,
                        }
                    }
                    3 => {
                        match LanguagePost::new(&languages.code, &languages.name, languages.role) {
                            Ok(language) => match core_handle
                                .command_tx
                                .try_send(CoreCommand::AddLanguage { language })
                            {
                                Ok(()) => {
                                    languages.mode = LanguagesMode::Navigation;
                                    languages.reset_form();
                                    languages.status =
                                        Some(Status::Info("Language added successfully.".into()));
                                }
                                Err(_) => {
                                    languages.status = Some(Status::Error(
                                        "Failed to send command to core.".into(),
                                    ));
                                }
                            },
                            Err(e) => {
                                languages.status =
                                    Some(Status::Error(format!("Validation error: {}", e)));
                            }
                        }
                    }
                    _ => {}
                },
                KeyCode::Backspace => match languages.focus {
                    0 => {
                        languages.code.pop();
                    }
                    1 => {
                        languages.name.pop();
                    }
                    _ => {}
                },
                KeyCode::Char(c) => match languages.focus {
                    0 => languages.code.push(c),
                    1 => languages.name.push(c),
                    _ => {}
                },
                _ => {}
            },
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

fn cycle_language_code(
    current: &str,
    role: LanguageRole,
    languages: &[Language],
    forward: bool,
) -> String {
    let options: Vec<&Language> = languages
        .iter()
        .filter(|language| language.role == role)
        .collect();
    if options.is_empty() {
        return String::new();
    }
    let idx = options.iter().position(|language| language.code == current);
    let next = match idx {
        Some(idx) => {
            if forward {
                (idx + 1) % options.len()
            } else {
                (idx + options.len() - 1) % options.len()
            }
        }
        None => {
            if forward {
                0
            } else {
                options.len() - 1
            }
        }
    };
    options[next].code.clone()
}

fn cycle_dynamic(form: &mut AddWordState, field: usize, forward: bool) {
    match (field, form.word_type) {
        (F_DYN1, WordType::Noun) => {
            form.noun_gender = match form.noun_gender {
                Gender::De => Gender::Het,
                Gender::Het => Gender::De,
            };
        }
        (F_DYN2, WordType::Verb) => {
            let aux = [Auxiliary::Zijn, Auxiliary::Hebben, Auxiliary::Both];
            let idx = aux
                .iter()
                .position(|a| *a == form.verb_auxiliary)
                .unwrap_or(0);
            let next = if forward {
                (idx + 1) % aux.len()
            } else {
                (idx + aux.len() - 1) % aux.len()
            };
            form.verb_auxiliary = aux[next];
        }
        _ => {}
    }
}

fn language_display(code: &str, languages: &[Language]) -> String {
    if code.is_empty() {
        return "— none —".to_string();
    }
    match languages.iter().find(|language| language.code == code) {
        Some(language) => format!("{} ({})", language.code, language.name),
        None => code.to_string(),
    }
}

fn move_add_focus(focus: usize, down: bool) -> usize {
    const FIELDS: [usize; 6] = [F_WORD, F_TRANSLATION, F_TYPE, F_DYN1, F_DYN2, F_SUBMIT];
    let idx = FIELDS.iter().position(|f| *f == focus).unwrap_or(0);
    if down {
        FIELDS[(idx + 1).min(FIELDS.len() - 1)]
    } else {
        FIELDS[idx.saturating_sub(1)]
    }
}

fn resolve_default_code(
    languages: &[Language],
    role: LanguageRole,
    preferred: Option<&str>,
) -> String {
    if let Some(code) = preferred {
        if languages
            .iter()
            .any(|language| language.role == role && language.code == code)
        {
            return code.to_string();
        }
    }
    let preferred_fallback = match role {
        LanguageRole::Studied => "nl",
        LanguageRole::Translation => "fr",
    };
    languages
        .iter()
        .find(|language| language.role == role && language.code == preferred_fallback)
        .or_else(|| languages.iter().find(|language| language.role == role))
        .map(|language| language.code.clone())
        .unwrap_or_default()
}

fn move_edit_focus(form: &mut AddWordState, down: bool) {
    let last = form.total_fields() - 1;
    if down {
        form.focus = match form.focus {
            F_TRANSLATION => F_DYN1,
            focus if focus >= last => last,
            focus => focus + 1,
        };
    } else {
        form.focus = match form.focus {
            F_DYN1 => F_TRANSLATION,
            0 => 0,
            focus => focus - 1,
        };
    }
}

fn cycle_edit_selector(form: &mut AddWordState, forward: bool, languages: &[Language]) {
    match form.focus {
        F_WORD_LANG => {
            form.language_code = cycle_language_code(
                &form.language_code,
                LanguageRole::Studied,
                languages,
                forward,
            );
        }
        F_TRANS_LANG => {
            form.translation_language_code = cycle_language_code(
                &form.translation_language_code,
                LanguageRole::Translation,
                languages,
                forward,
            );
        }
        F_DYN1 => cycle_dynamic(form, F_DYN1, forward),
        F_DYN2 => cycle_dynamic(form, F_DYN2, forward),
        _ => {}
    }
}

fn matches_query(entry: &WordEntry, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let translations = entry
        .translations
        .iter()
        .map(|translation| format!("{} {}", translation.word, translation.language_code))
        .collect::<Vec<_>>()
        .join(" ");
    let haystack = format!(
        "{} {} {} {} {}",
        entry.word,
        entry.language_code,
        translations,
        word_type_label(&entry.params),
        word_details(&entry.params)
    )
    .to_lowercase();
    query
        .split_whitespace()
        .all(|token| haystack.contains(token))
}

fn filter_words<'a>(entries: &'a [WordEntry], query: &str) -> Vec<&'a WordEntry> {
    entries
        .iter()
        .filter(|entry| matches_query(entry, query))
        .collect()
}

fn word_type_label(params: &WordParams) -> &'static str {
    match params {
        WordParams::Noun { .. } => "Noun",
        WordParams::Verb { .. } => "Verb",
        WordParams::Adjective { .. } => "Adjective",
    }
}

fn word_details(params: &WordParams) -> String {
    match params {
        WordParams::Noun { params } => {
            format!("{} · plural {}", params.gender.as_db_str(), params.plural)
        }
        WordParams::Verb { params } => {
            format!("{} · {}", params.past_participle, params.auxiliary.label())
        }
        WordParams::Adjective { params } => {
            format!("{} · {}", params.comparative, params.superlative)
        }
    }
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

            // Keep the word list, languages and count shown in the TUI in sync with the core.
            let snapshot = self.snapshot_rx.borrow().clone();
            app.stats.word_count = snapshot.word_count;
            app.words.items = snapshot.words;
            app.languages.items = snapshot.languages;
            app.languages.clamp_selection();
            let filtered_count = app.words.filtered_count();
            app.words.clamp_selection(filtered_count);

            let default_studied_language = resolve_default_code(
                &app.languages.items,
                LanguageRole::Studied,
                snapshot.default_studied_language.as_deref(),
            );
            let default_translation_language = resolve_default_code(
                &app.languages.items,
                LanguageRole::Translation,
                snapshot.default_translation_language.as_deref(),
            );
            app.default_studied_language = default_studied_language;
            app.default_translation_language = default_translation_language;
            app.add_word.sync_default_languages(
                &app.default_studied_language,
                &app.default_translation_language,
            );
            if let Some(editor) = app.words.editor.as_mut() {
                editor.form.sync_languages(&app.languages.items);
            }

            while let Ok(error) = self.error_rx.try_recv() {
                let message = error.to_string();
                match app.active_zone {
                    Zone::Words => {
                        if let Some(editor) = app.words.editor.as_mut() {
                            editor.form.status = Some(Status::Error(message));
                        } else {
                            app.words.status = Some(Status::Error(message));
                        }
                    }
                    Zone::AddWord => {
                        app.add_word.status = Some(Status::Error(message));
                    }
                    Zone::Languages => {
                        app.languages.status = Some(Status::Error(message));
                    }
                    _ => {}
                }
            }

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

const ZONE_WORDS: Color = Color::Rgb(125, 207, 255);
const ZONE_LANGUAGES: Color = Color::Rgb(115, 218, 202);
const ZONE_STATS: Color = Color::Rgb(180, 190, 254);

const KIND_PAST_PARTICIPLE: Color = Color::Rgb(187, 154, 247);
const KIND_TRANSLATE: Color = Color::Rgb(122, 162, 247);
const KIND_TRANSLATE_REVERSE: Color = Color::Rgb(158, 206, 106);
const KIND_ARTICLE: Color = Color::Rgb(255, 158, 100);

fn kind_color(kind: ChallengeKind) -> Color {
    match kind {
        ChallengeKind::PastParticipate => KIND_PAST_PARTICIPLE,
        ChallengeKind::Translate => KIND_TRANSLATE,
        ChallengeKind::TranslateReverse => KIND_TRANSLATE_REVERSE,
        ChallengeKind::Article => KIND_ARTICLE,
    }
}

fn type_color(params: &WordParams) -> Color {
    match params {
        WordParams::Noun { .. } => KIND_TRANSLATE,
        WordParams::Verb { .. } => KIND_TRANSLATE_REVERSE,
        WordParams::Adjective { .. } => KIND_ARTICLE,
    }
}

fn panel_block(title: impl Into<String>, active: bool, accent: Color) -> Block<'static> {
    let title = format!(" {} ", title.into());
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if active { accent } else { BORDER }))
        .title(Line::from(Span::styled(
            title,
            Style::default()
                .fg(if active { accent } else { MUTED })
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

    render_header(f, chunks[0], app);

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

fn render_header(f: &mut Frame, area: Rect, app: &App) {
    let left = Line::from(vec![
        Span::styled(
            "  W O R D E N",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   vocabulary trainer", Style::default().fg(MUTED)),
    ]);

    let studied = compact_language_code(&app.default_studied_language);
    let translation = compact_language_code(&app.default_translation_language);
    let right_width = (14 + studied.chars().count() + translation.chars().count())
        .min(area.width as usize) as u16;
    let translation_style = if app.default_translation_language.is_empty() {
        Style::default().fg(ERROR).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
    };
    let right_spans = vec![
        Span::styled("default  ", Style::default().fg(MUTED)),
        Span::styled(
            studied,
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" → ", Style::default().fg(MUTED)),
        Span::styled(translation, translation_style),
        Span::raw("  "),
    ];
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(0), Constraint::Length(right_width)])
        .split(area);
    f.render_widget(Paragraph::new(left).alignment(Alignment::Left), cols[0]);
    f.render_widget(
        Paragraph::new(Line::from(right_spans)).alignment(Alignment::Right),
        cols[1],
    );
}

fn compact_language_code(code: &str) -> String {
    if code.is_empty() {
        "—".to_string()
    } else {
        code.to_string()
    }
}

fn render_sidebar(f: &mut Frame, area: Rect, app: &App) {
    let block = panel_block("Menu", app.sidebar_focused, ACCENT);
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
        Zone::AddWord => render_add_word(f, area, &app.add_word, active, &app.languages.items),
        Zone::Challenge => {
            render_challenge(f, area, &app.challenge, active, &app.current_challenge_kind)
        }
        Zone::Words => render_words(f, area, &app.words, active, &app.languages.items),
        Zone::Languages => render_languages(
            f,
            area,
            &app.languages,
            active,
            &app.default_studied_language,
            &app.default_translation_language,
        ),
        Zone::Stats => render_stats(f, area, &app.stats, active),
    }
}

fn render_footer(f: &mut Frame, area: Rect, app: &App) {
    let hints: Vec<(&str, &str)> = if app.sidebar_focused {
        vec![
            ("↑↓", "select"),
            ("Enter", "open"),
            ("1–5", "jump"),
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
            Zone::Words => match app.words.mode {
                WordsMode::Navigation => vec![
                    ("↑↓", "select"),
                    ("/", "search"),
                    ("Enter", "edit"),
                    ("d", "delete"),
                    ("Tab", "section"),
                    ("Esc", "menu"),
                ],
                WordsMode::Search => vec![
                    ("type", "filter"),
                    ("↑↓", "select"),
                    ("Enter", "edit"),
                    ("Esc", "clear"),
                ],
                WordsMode::ConfirmDelete => vec![("y", "confirm"), ("n", "cancel")],
                WordsMode::Edit => vec![
                    ("↑↓", "field"),
                    ("←→", "change"),
                    ("Enter", "save"),
                    ("Esc", "cancel"),
                ],
            },
            Zone::Languages => match app.languages.mode {
                LanguagesMode::Navigation => vec![
                    ("↑↓", "select"),
                    ("Enter", "set default"),
                    ("a", "add"),
                    ("Tab", "section"),
                    ("Esc", "menu"),
                ],
                LanguagesMode::Add => vec![
                    ("↑↓", "field"),
                    ("←→", "role"),
                    ("Enter", "confirm/add"),
                    ("Esc", "cancel"),
                ],
            },
            Zone::Stats => vec![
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

fn render_add_word(
    f: &mut Frame,
    area: Rect,
    form: &AddWordState,
    active: bool,
    languages: &[Language],
) {
    render_word_form(f, area, "Add a word", form, active, false, languages);
}

fn render_word_form(
    f: &mut Frame,
    area: Rect,
    title: &str,
    form: &AddWordState,
    active: bool,
    type_locked: bool,
    languages: &[Language],
) {
    let block = panel_block(title, active, ACCENT);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut constraints = Vec::new();
    if form.language_fields {
        constraints.extend([
            Constraint::Length(1), // Word language
            Constraint::Length(1), // Word
            Constraint::Length(1), // Translation language
            Constraint::Length(1), // Translation
        ]);
    } else {
        constraints.extend([
            Constraint::Length(1), // Default languages (read-only)
            Constraint::Length(1), // Word
            Constraint::Length(1), // Translation
        ]);
    }
    constraints.extend([
        Constraint::Length(1), // Spacer
        Constraint::Length(1), // Type
        Constraint::Length(1), // Dynamic 1
        Constraint::Length(1), // Dynamic 2
        Constraint::Length(1), // Spacer
        Constraint::Length(1), // Submit
        Constraint::Length(1), // Spacer
        Constraint::Length(1), // Status
    ]);
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(inner);

    let (word_row, translation_row, type_row, dyn1_row, dyn2_row, submit_row, status_row) =
        if form.language_fields {
            (1, 3, 5, 6, 7, 9, 11)
        } else {
            (1, 2, 4, 5, 6, 8, 10)
        };

    let focus = form.focus;
    if form.language_fields {
        render_form_row(
            f,
            rows[0],
            "Word language",
            &language_display(&form.language_code, languages),
            focus == F_WORD_LANG && active,
            true,
        );
        render_form_row(
            f,
            rows[2],
            "Translation language",
            &language_display(&form.translation_language_code, languages),
            focus == F_TRANS_LANG && active,
            true,
        );
    } else {
        let context = format!(
            "{}  →  {}",
            language_display(&form.language_code, languages),
            language_display(&form.translation_language_code, languages)
        );
        render_form_row(f, rows[0], "Languages", &context, false, false);
    }

    render_form_row(
        f,
        rows[word_row],
        "Word",
        &form.word,
        focus == F_WORD && active,
        false,
    );
    render_form_row(
        f,
        rows[translation_row],
        "Translation",
        &form.translation,
        focus == F_TRANSLATION && active,
        false,
    );

    render_form_row(
        f,
        rows[type_row],
        "Type",
        form.word_type.label(),
        focus == F_TYPE && active,
        !type_locked,
    );

    render_form_row(
        f,
        rows[dyn1_row],
        form.dynamic_label_1(),
        &form.dynamic_value_1(),
        focus == F_DYN1 && active,
        !is_dynamic_text_1(form),
    );
    render_form_row(
        f,
        rows[dyn2_row],
        form.dynamic_label_2(),
        &form.dynamic_value_2(),
        focus == F_DYN2 && active,
        !is_dynamic_text_2(form),
    );

    let submit_focused = focus == F_SUBMIT && active;
    let submit_style = if submit_focused {
        Style::default()
            .fg(DARK)
            .bg(ACCENT)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(ACCENT).bg(SURFACE)
    };
    let submit_label = if type_locked {
        " Save changes (Enter) "
    } else {
        " Submit word (Enter) "
    };
    let submit = Line::from(vec![
        Span::styled(if submit_focused { "▸ " } else { "  " }, submit_style),
        Span::styled(submit_label, submit_style),
    ]);
    f.render_widget(Paragraph::new(submit), rows[submit_row]);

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
    f.render_widget(Paragraph::new(status_line), rows[status_row]);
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
    let kind_color = kind_color(*current_kind);
    let block = panel_block(
        format!("Challenge · {}", current_kind.label()),
        active,
        kind_color,
    );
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

    let pill_bg = if active { kind_color } else { BORDER };
    let kind_line = Line::from(vec![
        Span::styled("Kind  ", Style::default().fg(MUTED)),
        Span::styled(
            "‹ ",
            Style::default().fg(kind_color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {} ", current_kind.label()),
            Style::default()
                .fg(DARK)
                .bg(pill_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " ›",
            Style::default().fg(kind_color).add_modifier(Modifier::BOLD),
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
        .border_style(Style::default().fg(if active { kind_color } else { BORDER }))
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
            Style::default().fg(kind_color).add_modifier(Modifier::BOLD),
        ))
    };
    let prompt = Paragraph::new(prompt_line).alignment(Alignment::Center);
    f.render_widget(prompt, prompt_inner);

    let answer_border = if !active {
        BORDER
    } else {
        match &chall.validation {
            Some(AnswerOutcome::Correct) => SUCCESS,
            Some(AnswerOutcome::Incorrect { .. }) => ERROR,
            Some(AnswerOutcome::Invalid) => kind_color,
            None => kind_color,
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
                Style::default().fg(kind_color).add_modifier(Modifier::BOLD),
            ));
        }
        f.render_widget(Paragraph::new(Line::from(spans)), answer_inner);
    }

    let feedback = match &chall.validation {
        Some(AnswerOutcome::Correct) => Line::from(vec![
            Span::styled(
                "✓ Correct!",
                Style::default().fg(SUCCESS).add_modifier(Modifier::BOLD),
            ),
            Span::styled("   Loading next challenge…", Style::default().fg(MUTED)),
        ]),
        Some(AnswerOutcome::Incorrect { expected }) => Line::from(vec![
            Span::styled(
                "✗ Not quite.",
                Style::default().fg(ERROR).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("   expected: {}", expected),
                Style::default().fg(ACCENT_SOFT),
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

// --- Words ------------------------------------------------------------------

fn render_words(
    f: &mut Frame,
    area: Rect,
    words: &WordsState,
    active: bool,
    languages: &[Language],
) {
    let block = panel_block("Words", active, ZONE_WORDS);
    let inner = block.inner(area);
    f.render_widget(block, area);

    if words.mode == WordsMode::Edit {
        if let Some(editor) = words.editor.as_ref() {
            render_word_form(f, inner, "Edit word", &editor.form, active, true, languages);
        }
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Search bar
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Table header
            Constraint::Min(0),    // Word list
            Constraint::Length(1), // Status / count
        ])
        .split(inner);

    let search_focused = active && words.mode == WordsMode::Search;
    let search_style = Style::default()
        .fg(if search_focused { ACCENT } else { MUTED })
        .bg(if search_focused {
            SURFACE
        } else {
            Color::Reset
        });
    let query_text = if words.query.is_empty() {
        "Search words…".to_string()
    } else {
        words.query.clone()
    };
    let query_style = if words.query.is_empty() {
        Style::default().fg(MUTED).bg(if search_focused {
            SURFACE
        } else {
            Color::Reset
        })
    } else {
        Style::default().fg(Color::Reset).bg(if search_focused {
            SURFACE
        } else {
            Color::Reset
        })
    };
    let mut search_spans = vec![
        Span::styled("  / ", search_style),
        Span::styled(query_text, query_style),
    ];
    if search_focused {
        search_spans.push(Span::styled(
            "█",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(search_spans)), rows[0]);

    let header = Line::from(Span::styled(
        format!(
            "  {:<16} {:<4} {:<24} {:<9} {}",
            "WORD", "LANG", "TRANSLATION", "TYPE", "DETAILS"
        ),
        Style::default().fg(MUTED).add_modifier(Modifier::BOLD),
    ));
    f.render_widget(Paragraph::new(header), rows[2]);

    let filtered = words.filtered();
    let visible_height = rows[3].height as usize;
    let offset = words
        .selected
        .saturating_sub(visible_height.saturating_sub(1));

    let mut lines: Vec<Line<'static>> = Vec::new();
    if filtered.is_empty() {
        let message = if words.items.is_empty() {
            "  No words yet — add a word to build your dictionary."
        } else {
            "  No matching word."
        };
        lines.push(Line::from(Span::styled(
            message.to_string(),
            Style::default().fg(MUTED),
        )));
    } else {
        for (index, entry) in filtered
            .iter()
            .enumerate()
            .skip(offset)
            .take(visible_height)
        {
            let selected = index == words.selected;
            let style = if selected && active {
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
                Style::default()
            };
            let marker = if selected { "▸ " } else { "  " };
            let translation_summary = entry
                .translations
                .iter()
                .map(|translation| format!("{}: {}", translation.language_code, translation.word))
                .collect::<Vec<_>>()
                .join(", ");
            let type_style = if selected {
                style
            } else {
                Style::default()
                    .fg(type_color(&entry.params))
                    .add_modifier(Modifier::BOLD)
            };
            let prefix = format!(
                "{} {:<16} {:<4} {:<24} ",
                marker,
                fit(&entry.word, 16),
                fit(&entry.language_code, 4),
                fit(&translation_summary, 24),
            );
            let type_text = format!("{:<9} ", word_type_label(&entry.params));
            lines.push(Line::from(vec![
                Span::styled(prefix, style),
                Span::styled(type_text, type_style),
                Span::styled(word_details(&entry.params), style),
            ]));
        }
    }
    f.render_widget(Paragraph::new(lines), rows[3]);

    let status_line = if words.mode == WordsMode::ConfirmDelete {
        if let Some(entry) = words.selected_entry() {
            Line::from(Span::styled(
                format!(
                    "  Delete '{}'? Press y/Enter to confirm, n/Esc to cancel.",
                    entry.word
                ),
                Style::default().fg(ERROR).add_modifier(Modifier::BOLD),
            ))
        } else {
            Line::from("")
        }
    } else {
        match &words.status {
            Some(Status::Info(msg)) => Line::from(Span::styled(
                format!("  ✓ {}", msg),
                Style::default().fg(SUCCESS),
            )),
            Some(Status::Error(msg)) => Line::from(Span::styled(
                format!("  ✗ {}", msg),
                Style::default().fg(ERROR),
            )),
            None => Line::from(Span::styled(
                format!("  {} / {} words", filtered.len(), words.items.len()),
                Style::default().fg(MUTED),
            )),
        }
    };
    f.render_widget(Paragraph::new(status_line), rows[4]);
}

// --- Languages --------------------------------------------------------------

fn render_languages(
    f: &mut Frame,
    area: Rect,
    languages: &LanguagesState,
    active: bool,
    default_studied: &str,
    default_translation: &str,
) {
    let block = panel_block("Languages", active, ZONE_LANGUAGES);
    let inner = block.inner(area);
    f.render_widget(block, area);

    if languages.mode == LanguagesMode::Add {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1), // Code
                Constraint::Length(1), // Name
                Constraint::Length(1), // Role
                Constraint::Length(1), // Spacer
                Constraint::Length(1), // Submit
                Constraint::Length(1), // Spacer
                Constraint::Length(1), // Status
            ])
            .split(inner);

        let focus = languages.focus;
        render_form_row(
            f,
            rows[0],
            "Code",
            &languages.code,
            focus == 0 && active,
            false,
        );
        render_form_row(
            f,
            rows[1],
            "Name",
            &languages.name,
            focus == 1 && active,
            false,
        );
        render_form_row(
            f,
            rows[2],
            "Role",
            languages.role.label(),
            focus == 2 && active,
            true,
        );

        let submit_focused = focus == 3 && active;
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
            Span::styled(" Add language (Enter) ", submit_style),
        ]);
        f.render_widget(Paragraph::new(submit), rows[4]);

        let status_line = match &languages.status {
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
        f.render_widget(Paragraph::new(status_line), rows[6]);
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Spacer
            Constraint::Length(1), // Header
            Constraint::Min(0),    // List
            Constraint::Length(1), // Status
        ])
        .split(inner);

    let header = Line::from(Span::styled(
        format!(
            "  {:<8} {:<24} {:<12} {}",
            "CODE", "NAME", "ROLE", "DEFAULT"
        ),
        Style::default().fg(MUTED).add_modifier(Modifier::BOLD),
    ));
    f.render_widget(Paragraph::new(header), rows[1]);

    let visible_height = rows[2].height as usize;
    let offset = languages
        .selected
        .saturating_sub(visible_height.saturating_sub(1));

    let mut lines: Vec<Line<'static>> = Vec::new();
    if languages.items.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No languages yet — press a to add one.",
            Style::default().fg(MUTED),
        )));
    } else {
        for (index, language) in languages
            .items
            .iter()
            .enumerate()
            .skip(offset)
            .take(visible_height)
        {
            let selected = index == languages.selected;
            let style = if selected && active {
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
                Style::default()
            };
            let marker = if selected { "▸ " } else { "  " };
            let role_default = match language.role {
                LanguageRole::Studied => default_studied,
                LanguageRole::Translation => default_translation,
            };
            let is_default = !role_default.is_empty() && role_default == language.code;
            let text = format!(
                "{} {:<8} {:<24} {:<12}",
                marker,
                fit(&language.code, 8),
                fit(&language.name, 24),
                language.role.label()
            );
            let star_style = if selected {
                style
            } else {
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
            };
            let mut spans = vec![Span::styled(text, style)];
            if is_default {
                spans.push(Span::styled("★ default", star_style));
            }
            lines.push(Line::from(spans));
        }
    }
    f.render_widget(Paragraph::new(lines), rows[2]);

    let status_line = match &languages.status {
        Some(Status::Info(msg)) => Line::from(Span::styled(
            format!("  ✓ {}", msg),
            Style::default().fg(SUCCESS),
        )),
        Some(Status::Error(msg)) => Line::from(Span::styled(
            format!("  ✗ {}", msg),
            Style::default().fg(ERROR),
        )),
        None => Line::from(Span::styled(
            format!(
                "  {} languages · Enter: set default · a: add",
                languages.items.len()
            ),
            Style::default().fg(MUTED),
        )),
    };
    f.render_widget(Paragraph::new(status_line), rows[3]);
}

fn fit(value: &str, width: usize) -> String {
    if value.chars().count() <= width {
        value.to_string()
    } else if width == 0 {
        String::new()
    } else {
        let mut truncated: String = value.chars().take(width - 1).collect();
        truncated.push('…');
        truncated
    }
}

// --- Stats ------------------------------------------------------------------

fn render_stats(f: &mut Frame, area: Rect, stats: &StatsState, active: bool) {
    let block = panel_block("Stats", active, ZONE_STATS);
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
    let height = 38.min(area.height.saturating_sub(2));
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
        help_line("1 – 5", "Jump directly to a section (sidebar)"),
        help_line("q", "Quit from sidebar / Words / Stats"),
        Line::from(""),
        Line::from(Span::styled(
            "ADD WORD",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )),
        help_line("↑ / ↓", "Move between fields"),
        help_line("← / →", "Change a selector"),
        help_line("Enter", "Confirm selector / submit"),
        help_line("langs", "Defaults come from Languages"),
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
            "WORDS",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )),
        help_line("/", "Search / filter words"),
        help_line("↑ / ↓", "Select a word"),
        help_line("Enter", "Edit the selected word"),
        help_line("d", "Delete the selected word"),
        help_line("Esc", "Clear search / cancel edit"),
        Line::from(""),
        Line::from(Span::styled(
            "LANGUAGES",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )),
        help_line("a", "Add a language"),
        help_line("Enter", "Set as default for its role"),
        help_line("← / →", "Change role (Studied / Translation)"),
        help_line("Esc", "Cancel add form"),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::model::WordTranslationEntry;

    fn noun(id: i64, word: &str, translation: &str) -> WordEntry {
        WordEntry {
            id,
            word: word.to_string(),
            language_code: "nl".to_string(),
            params: WordParams::Noun {
                params: Noun {
                    gender: Gender::De,
                    plural: format!("{}en", word),
                },
            },
            translations: vec![WordTranslationEntry {
                id: id + 100,
                word: translation.to_string(),
                language_code: "fr".to_string(),
            }],
            attempts: 0,
            correct_attempts: 0,
        }
    }

    fn verb(id: i64, word: &str, translation: &str, auxiliary: Auxiliary) -> WordEntry {
        WordEntry {
            id,
            word: word.to_string(),
            language_code: "nl".to_string(),
            params: WordParams::Verb {
                params: Verb {
                    past_participle: format!("ge{}", word),
                    auxiliary,
                },
            },
            translations: vec![WordTranslationEntry {
                id: id + 100,
                word: translation.to_string(),
                language_code: "fr".to_string(),
            }],
            attempts: 0,
            correct_attempts: 0,
        }
    }

    #[test]
    fn resolve_default_code_prefers_configured_then_fallback() {
        let languages = vec![
            Language {
                id: 1,
                code: "nl".into(),
                name: "Nederlands".into(),
                role: LanguageRole::Studied,
            },
            Language {
                id: 2,
                code: "en".into(),
                name: "English".into(),
                role: LanguageRole::Translation,
            },
            Language {
                id: 3,
                code: "fr".into(),
                name: "Français".into(),
                role: LanguageRole::Translation,
            },
        ];
        assert_eq!(
            resolve_default_code(&languages, LanguageRole::Translation, Some("en")),
            "en"
        );
        assert_eq!(
            resolve_default_code(&languages, LanguageRole::Translation, Some("de")),
            "fr"
        );
        assert_eq!(
            resolve_default_code(&languages, LanguageRole::Studied, None),
            "nl"
        );
    }

    #[test]
    fn filter_matches_empty_query() {
        let words = vec![
            noun(1, "huis", "house"),
            verb(2, "gaan", "to go", Auxiliary::Zijn),
        ];
        assert_eq!(filter_words(&words, "").len(), 2);
        assert_eq!(filter_words(&words, "   ").len(), 2);
    }

    #[test]
    fn filter_is_case_insensitive_and_searches_all_fields() {
        let words = vec![
            noun(1, "huis", "house"),
            verb(2, "gaan", "to go", Auxiliary::Zijn),
        ];
        assert_eq!(filter_words(&words, "HUIS").len(), 1);
        assert_eq!(filter_words(&words, "house").len(), 1);
        assert_eq!(filter_words(&words, "to go").len(), 1);
        assert_eq!(filter_words(&words, "zijn").len(), 1);
        assert_eq!(filter_words(&words, "nomatch").len(), 0);
    }

    #[test]
    fn filter_requires_all_tokens() {
        let words = vec![
            noun(1, "huis", "house"),
            verb(2, "gaan", "to go", Auxiliary::Zijn),
        ];
        assert_eq!(filter_words(&words, "gaan zijn").len(), 1);
        assert_eq!(filter_words(&words, "gaan huis").len(), 0);
    }
}
