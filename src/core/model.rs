use std::collections::HashMap;

use sqlx::SqlitePool;
use tokio::sync::{mpsc::{Receiver, Sender}, oneshot, watch};
use uuid::Uuid;

use crate::{challenges::model::{AnswerSheet, Challenge, ChallengeKind, ChallengeRequest}, core::error::AppError, words::{model::{WordEntry, WordPost}, progression::service::update_word_progression}};
use crate::words::{
    create::service::*,
    delete::service::remove_word,
    list::service::list_words,
    update::service::update_word,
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
    Entry { entry: WordPost },
    UpdateEntry { id: i64, entry: WordPost },
    DeleteEntry { id: i64 },
    ChallengeRequest { request: ChallengeRequest },
    ChallengeResponse { id: Uuid, response: Response, oneshot: oneshot::Sender<AnswerOutcome> }
}

#[derive(Clone)]
pub struct Snapshot {
    pub word_count: u32,
    pub words: Vec<WordEntry>,
}

pub enum Response {
  Skip,
  Answer { response: String }
}

pub enum AnswerOutcome {
  Correct,
  Incorrect,
  Invalid,
}

impl Core {
    pub async fn handle_command(&mut self, command: CoreCommand, db: &SqlitePool) -> Result<(), AppError> {
        match command {

          // Insertion of a new word
            CoreCommand::Entry { entry } => {
              insert_word(
                db,
                entry.word,
                entry.translation,
                entry.params
              ).await?;
              self.refresh_snapshot(db).await?;
            }

          // Update of an existing word
            CoreCommand::UpdateEntry { id, entry } => {
              update_word(db, id, entry.word, entry.translation, entry.params).await?;
              self.refresh_snapshot(db).await?;
            }

          // Removal of a word
            CoreCommand::DeleteEntry { id } => {
              remove_word(db, id).await?;
              self.refresh_snapshot(db).await?;
            }

          // Challenges
            CoreCommand::ChallengeRequest { request } => {
                let context = match &request.kind {
                  ChallengeKind::PastParticipate => "Find the past principle of the following verb".to_string(),
                  ChallengeKind::Translate => "Find the translation for the following word.".to_string(),
                  ChallengeKind::TranslateReverse => "Find the translation for the following word.".to_string(),
                  ChallengeKind::Article => "Chose the correct article between 'het' and 'de'".to_string(),
                };

                self.generate_challenge(db, &request.kind, context).await?;
            },
          
          // Response
            CoreCommand::ChallengeResponse { id, response, oneshot } => {
              match response {
                Response::Answer { response: value } => {
                  // normalize response
                  let value = value.trim().to_lowercase();

                  // if empty, send invalid
                  if value.is_empty() {
                    let _ = oneshot.send(AnswerOutcome::Invalid);
                    return Ok(());
                  }

                  if let Some(truth) = self.challenge_book.get(&id) {
                      if truth.accepted.contains(&value) {
                        self.update_word_progress(db, &id, true).await?;
                        let _ = oneshot.send(AnswerOutcome::Correct);
                      } else {
                        self.update_word_progress(db, &id, false).await?;
                        let _ = oneshot.send(AnswerOutcome::Incorrect);
                      }
                  } else {
                    return Err(AppError::Challenge);
                  }
                },
                // In that case we just remove the challenge from the book
                Response::Skip => {
                  let _ = self.challenge_book.remove(&id);
                }
              }

        },
    }
        Ok(())

    }

    pub async fn refresh_snapshot(&mut self, db: &SqlitePool) -> Result<(), AppError> {
        let words = list_words(db).await?;
        let snapshot = Snapshot {
            word_count: words.len() as u32,
            words,
        };
        self.snapshot_tx.send(snapshot).map_err(|_| AppError::ChannelSend)?;
        Ok(())
    }

    pub async fn generate_challenge(&mut self, db: &SqlitePool, challenge_kind: &ChallengeKind, context: String) -> Result<(), AppError> {
      match AnswerSheet::from_challenge_kind(challenge_kind, db).await {
        Ok(pair) => {
          let challenge = Challenge { id: Uuid::new_v4(), context, word: pair.word.clone(), empty: false };

          self.challenge_book.insert(challenge.id, pair);
          self.challenge_tx.send(challenge).await.map_err(|_| AppError::ChannelSend)?;
        },
        Err(_) => {
          // DB empty or insufficient: send an empty challenge so the TUI can show the right message.
          let challenge = Challenge { id: Uuid::nil(), context, word: String::new(), empty: true };
          self.challenge_tx.send(challenge).await.map_err(|_| AppError::ChannelSend)?;
        },

      }
        Ok(())
    }

    pub async fn update_word_progress(&mut self, db: &SqlitePool, challenge_id: &Uuid, success: bool) -> Result<(), AppError> {
      if let Some(pair) = self.challenge_book.remove(challenge_id) {
        update_word_progression(db, pair.word, success).await?;
        
      } else {
        return Err(AppError::Challenge)
      }
      
        Ok(())
    }
}
