use std::collections::HashMap;

use sqlx::SqlitePool;
use tokio::sync::{
    mpsc::{Receiver, Sender},
    oneshot, watch,
};
use uuid::Uuid;

use crate::{
    challenges::model::{AnswerSheet, Challenge, ChallengeKind, ChallengeRequest},
    core::error::AppError,
    languages::{
        model::{Language, LanguagePost, LanguageRole},
        service::{add_language, default_language_code, list_languages, set_default_language},
    },
    words::{
        create::service::insert_entry,
        delete::service::remove_word,
        list::service::list_words,
        model::{WordEntry, WordPost, WordTranslationPost},
        progression::service::update_word_progression,
        update::service::update_word,
    },
};

pub struct Core {
    pub command_rx: Receiver<CoreCommand>,
    pub snapshot_tx: watch::Sender<Snapshot>,
    pub challenge_tx: Sender<Challenge>,
    pub error_tx: Sender<AppError>,
    pub challenge_book: HashMap<Uuid, AnswerSheet>,
}

pub struct CoreHandle {
    pub command_tx: Sender<CoreCommand>,
    pub snapshot_rx: watch::Receiver<Snapshot>,
    pub challenge_rx: Receiver<Challenge>,
    pub error_rx: Receiver<AppError>,
}

pub enum CoreCommand {
    Entry {
        entry: WordPost,
        translation: WordTranslationPost,
    },
    UpdateEntry {
        id: i64,
        entry: WordPost,
        translation: WordTranslationPost,
    },
    DeleteEntry {
        id: i64,
    },
    AddLanguage {
        language: LanguagePost,
    },
    SetDefaultLanguage {
        code: String,
        role: LanguageRole,
    },
    ChallengeRequest {
        request: ChallengeRequest,
    },
    ChallengeResponse {
        id: Uuid,
        response: Response,
        oneshot: oneshot::Sender<AnswerOutcome>,
    },
}

#[derive(Clone)]
pub struct Snapshot {
    pub word_count: u32,
    pub words: Vec<WordEntry>,
    pub languages: Vec<Language>,
    pub default_studied_language: Option<String>,
    pub default_translation_language: Option<String>,
}

pub enum Response {
    Skip,
    Answer { response: String },
}

pub enum AnswerOutcome {
    Correct,
    Incorrect { expected: String },
    Invalid,
}

impl Core {
    pub async fn handle_command(
        &mut self,
        command: CoreCommand,
        db: &SqlitePool,
    ) -> Result<(), AppError> {
        match command {
            // Insertion of a new word with its translation (entered as a word also with its own language)
            CoreCommand::Entry { entry, translation } => {
                insert_entry(db, entry, translation).await?;
                self.refresh_snapshot(db).await?;
            }

            // Update of an existing word
            CoreCommand::UpdateEntry {
                id,
                entry,
                translation,
            } => {
                update_word(db, id, entry, translation).await?;
                self.refresh_snapshot(db).await?;
            }

            // Removal of a word
            CoreCommand::DeleteEntry { id } => {
                remove_word(db, id).await?;
                self.refresh_snapshot(db).await?;
            }

            // Addition of a language
            CoreCommand::AddLanguage { language } => {
                add_language(db, language).await?;
                self.refresh_snapshot(db).await?;
            }

            // Default language selection for studied / translation languages
            CoreCommand::SetDefaultLanguage { code, role } => {
                set_default_language(db, &code, role).await?;
                self.refresh_snapshot(db).await?;
            }

            // Challenges
            CoreCommand::ChallengeRequest { request } => {
                let context = match &request.kind {
                    ChallengeKind::PastParticipate => {
                        "Find the past principle of the following verb".to_string()
                    }
                    ChallengeKind::Translate => {
                        "Find the translation for the following word.".to_string()
                    }
                    ChallengeKind::TranslateReverse => {
                        "Find the translation for the following word.".to_string()
                    }
                    ChallengeKind::Article => {
                        "Chose the correct article between 'het' and 'de'".to_string()
                    }
                };

                self.generate_challenge(db, &request.kind, context).await?;
            }

            // Response
            CoreCommand::ChallengeResponse {
                id,
                response,
                oneshot,
            } => match response {
                Response::Answer { response: value } => {
                    // normalize response
                    let value = value.trim().to_lowercase();

                    // if empty, send invalid
                    if value.is_empty() {
                        let _ = oneshot.send(AnswerOutcome::Invalid);
                        return Ok(());
                    }

                    if let Some(truth) = self.challenge_book.get(&id) {
                        let accepted = truth.accepted.contains(&value);
                        let expected = truth.accepted.join(" / ");
                        if accepted {
                            self.update_word_progress(db, &id, true).await?;
                            let _ = oneshot.send(AnswerOutcome::Correct);
                        } else {
                            self.update_word_progress(db, &id, false).await?;
                            let _ = oneshot.send(AnswerOutcome::Incorrect { expected });
                        }
                    } else {
                        return Err(AppError::Challenge);
                    }
                }
                // In that case we just remove the challenge from the book
                Response::Skip => {
                    let _ = self.challenge_book.remove(&id);
                }
            },
        }
        Ok(())
    }

    pub async fn refresh_snapshot(&mut self, db: &SqlitePool) -> Result<(), AppError> {
        let words = list_words(db).await?;
        let languages = list_languages(db).await?;
        let default_studied_language = default_language_code(db, LanguageRole::Studied).await?;
        let default_translation_language =
            default_language_code(db, LanguageRole::Translation).await?;
        let snapshot = Snapshot {
            word_count: words.len() as u32,
            words,
            languages,
            default_studied_language,
            default_translation_language,
        };
        self.snapshot_tx
            .send(snapshot)
            .map_err(|_| AppError::ChannelSend)?;
        Ok(())
    }

    pub async fn generate_challenge(
        &mut self,
        db: &SqlitePool,
        challenge_kind: &ChallengeKind,
        context: String,
    ) -> Result<(), AppError> {
        match AnswerSheet::from_challenge_kind(challenge_kind, db).await {
            Ok(pair) => {
                let challenge = Challenge {
                    id: Uuid::new_v4(),
                    context,
                    word: pair.word.clone(),
                    empty: false,
                };

                self.challenge_book.insert(challenge.id, pair);
                self.challenge_tx
                    .send(challenge)
                    .await
                    .map_err(|_| AppError::ChannelSend)?;
            }
            Err(_) => {
                // DB empty or insufficient: send an empty challenge so the TUI can show the right message.
                let challenge = Challenge {
                    id: Uuid::nil(),
                    context,
                    word: String::new(),
                    empty: true,
                };
                self.challenge_tx
                    .send(challenge)
                    .await
                    .map_err(|_| AppError::ChannelSend)?;
            }
        }
        Ok(())
    }

    pub async fn update_word_progress(
        &mut self,
        db: &SqlitePool,
        challenge_id: &Uuid,
        success: bool,
    ) -> Result<(), AppError> {
        if let Some(pair) = self.challenge_book.remove(challenge_id) {
            update_word_progression(db, pair.word_id, success).await?;
        } else {
            return Err(AppError::Challenge);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::sqlite::SqlitePoolOptions;

    use super::*;
    use crate::{
        languages::model::LanguageRole,
        words::{
            error::WordServiceError,
            model::{Gender, Noun, WordParams},
        },
    };

    async fn test_db() -> SqlitePool {
        let db = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&db).await.unwrap();
        db
    }

    fn dutch_noun(word: &str, plural: &str) -> WordPost {
        WordPost::new(
            word,
            "nl",
            WordParams::Noun {
                params: Noun {
                    gender: Gender::Het,
                    plural: plural.to_string(),
                },
            },
        )
        .unwrap()
    }

    #[tokio::test]
    async fn entry_roundtrip_with_languages() {
        let db = test_db().await;

        add_language(
            &db,
            LanguagePost::new("fr", "Français", LanguageRole::Translation).unwrap(),
        )
        .await
        .unwrap();

        let has_nl = list_languages(&db)
            .await
            .unwrap()
            .iter()
            .any(|language| language.code == "nl" && language.role == LanguageRole::Studied);
        assert!(has_nl);

        insert_entry(
            &db,
            dutch_noun("huis", "huizen"),
            WordTranslationPost::new("maison", "fr").unwrap(),
        )
        .await
        .unwrap();

        let words = list_words(&db).await.unwrap();
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].language_code, "nl");
        assert_eq!(words[0].translations.len(), 1);
        assert_eq!(words[0].translations[0].word, "maison");
        assert_eq!(words[0].translations[0].language_code, "fr");

        let sheet = AnswerSheet::from_challenge_kind(&ChallengeKind::Translate, &db)
            .await
            .unwrap();
        assert_eq!(sheet.word, "huis");
        assert_eq!(sheet.accepted, vec!["maison".to_string()]);

        update_word(
            &db,
            words[0].id,
            dutch_noun("huis", "huizen"),
            WordTranslationPost::new("foyer", "fr").unwrap(),
        )
        .await
        .unwrap();
        let words = list_words(&db).await.unwrap();
        assert_eq!(words[0].translations[0].word, "foyer");

        let rev = AnswerSheet::from_challenge_kind(&ChallengeKind::TranslateReverse, &db)
            .await
            .unwrap();
        assert_eq!(rev.word, "foyer");
        assert_eq!(rev.accepted, vec!["huis".to_string()]);

        remove_word(&db, words[0].id).await.unwrap();
        assert!(list_words(&db).await.unwrap().is_empty());
        let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM words")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(remaining, 0);
    }

    #[tokio::test]
    async fn adds_translation_to_existing_word() {
        let db = test_db().await;

        add_language(
            &db,
            LanguagePost::new("fr", "Français", LanguageRole::Translation).unwrap(),
        )
        .await
        .unwrap();
        add_language(
            &db,
            LanguagePost::new("en", "English", LanguageRole::Translation).unwrap(),
        )
        .await
        .unwrap();

        insert_entry(
            &db,
            dutch_noun("huis", "huizen"),
            WordTranslationPost::new("maison", "fr").unwrap(),
        )
        .await
        .unwrap();

        let words = list_words(&db).await.unwrap();
        let huis_id = words[0].id;
        update_word_progression(&db, huis_id, true).await.unwrap();

        insert_entry(
            &db,
            dutch_noun("huis", "huizen"),
            WordTranslationPost::new("house", "en").unwrap(),
        )
        .await
        .unwrap();

        let words = list_words(&db).await.unwrap();
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].id, huis_id);
        assert_eq!(words[0].attempts, 1);
        assert_eq!(words[0].correct_attempts, 1);
        assert_eq!(words[0].translations.len(), 2);
        assert!(
            words[0]
                .translations
                .iter()
                .any(|t| t.language_code == "fr" && t.word == "maison")
        );
        assert!(
            words[0]
                .translations
                .iter()
                .any(|t| t.language_code == "en" && t.word == "house")
        );

        let duplicate = insert_entry(
            &db,
            dutch_noun("huis", "huizen"),
            WordTranslationPost::new("house", "en").unwrap(),
        )
        .await;
        assert!(matches!(
            duplicate,
            Err(WordServiceError::TranslationAlreadyExists)
        ));

        // Reuse the existing "house" translation row for another studied word.
        insert_entry(
            &db,
            dutch_noun("woning", "woningen"),
            WordTranslationPost::new("house", "en").unwrap(),
        )
        .await
        .unwrap();

        let words = list_words(&db).await.unwrap();
        assert_eq!(words.len(), 2);
        let word_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM words")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(word_count, 4);
        let huis_house = words
            .iter()
            .find(|entry| entry.word == "huis")
            .unwrap()
            .translations
            .iter()
            .find(|t| t.word == "house")
            .unwrap();
        let woning_house = words
            .iter()
            .find(|entry| entry.word == "woning")
            .unwrap()
            .translations
            .iter()
            .find(|t| t.word == "house")
            .unwrap();
        assert_eq!(huis_house.id, woning_house.id);
    }

    #[tokio::test]
    async fn sets_default_languages_with_role_validation() {
        let db = test_db().await;

        add_language(
            &db,
            LanguagePost::new("fr", "Français", LanguageRole::Translation).unwrap(),
        )
        .await
        .unwrap();
        add_language(
            &db,
            LanguagePost::new("en", "English", LanguageRole::Translation).unwrap(),
        )
        .await
        .unwrap();

        assert_eq!(
            default_language_code(&db, LanguageRole::Translation)
                .await
                .unwrap(),
            None
        );

        set_default_language(&db, "en", LanguageRole::Translation)
            .await
            .unwrap();
        assert_eq!(
            default_language_code(&db, LanguageRole::Translation)
                .await
                .unwrap(),
            Some("en".to_string())
        );

        let wrong_role = set_default_language(&db, "nl", LanguageRole::Translation).await;
        assert!(matches!(
            wrong_role,
            Err(crate::languages::error::LanguageServiceError::WrongRole { .. })
        ));
    }

    #[tokio::test]
    async fn rejects_wrong_language_role() {
        let db = test_db().await;

        let result = insert_entry(
            &db,
            dutch_noun("huis", "huizen"),
            WordTranslationPost::new("maison", "nl").unwrap(),
        )
        .await;

        assert!(matches!(
            result,
            Err(WordServiceError::Language(
                crate::languages::error::LanguageServiceError::WrongRole { .. }
            ))
        ));
    }
}
