use std::collections::HashMap;

use sqlx::SqlitePool;
use tokio::sync::{mpsc::{Receiver, Sender}, oneshot, watch};
use uuid::Uuid;

use crate::{challenges::model::{Challenge, ChallengeKind, ChallengeRequest, Pair}, core::error::AppError, words::{model::WordPost, progression::service::update_word_progression}};
use crate::words::create::service::*;

pub struct Core {
    pub command_rx: Receiver<CoreCommand>,
    pub snapshot_tx: watch::Sender<Snapshot>,
    pub challenge_tx: Sender<Challenge>,
    pub error_tx: Sender<AppError>,
    pub challenge_book: HashMap<Uuid, Pair>,
}

pub struct CoreHandle {
    pub command_tx: Sender<CoreCommand>,
    pub snapshot_rx: watch::Receiver<Snapshot>,
    pub challenge_rx: Receiver<Challenge>,
    pub error_rx: Receiver<AppError>,
}

pub enum CoreCommand {
    Entry { entry: WordPost },
    ChallengeRequest { request: ChallengeRequest },
    ChallengeResponse { id: Uuid, response: Option<String>, oneshot: oneshot::Sender<bool> }
}

pub struct Snapshot {
    pub word_count: u32,
}

impl Core {
    pub async fn handle_command(&mut self, command: CoreCommand, db: &SqlitePool) -> Result<(), AppError> {
        match command {

          // Insertion of a new word
            CoreCommand::Entry { entry } => {
              insert_word(db, entry.word, entry.translation, entry.params).await?;
              self.snapshot_tx.send_modify(|snapshot| snapshot.word_count += 1);
            }

          // Challenges
            CoreCommand::ChallengeRequest { request } => {
                let context = match &request.kind {
                  ChallengeKind::PastParticipate => "Find the past principle of the following verb".to_string(),
                  ChallengeKind::Translate => "Find the translation for the following word.".to_string(),
                  ChallengeKind::Article => "Chose the correct article between 'het' and 'de'".to_string(),
                };

                self.generate_challenge(db, &request.kind, context).await?;
            },
          
          // Response
            CoreCommand::ChallengeResponse { id, response, oneshot } => {
              match response {
                Some(value) => {
                  if let Some(truth) = self.challenge_book.get(&id) {
                    if value == *truth.response {
                      self.update_word_progress(db, &id, true).await?;
                      let _ = oneshot.send(true);
                  
                    } else {
                      self.update_word_progress(db, &id, false).await?;
                      let _ = oneshot.send(false);
                    }
                
                  } else {
                    return Err(AppError::Challenge);
                  }
                },
                // None -> When there is a change of challenge kind without a response in tui for reload
                // In that case we just remove the challenge from the book
                None => {
                  let _ = self.challenge_book.remove(&id);
                }
              }

        },
    }
        Ok(())

    }

    pub async fn generate_challenge(&mut self, db: &SqlitePool, challenge_kind: &ChallengeKind, context: String) -> Result<(), AppError> {
      match Pair::from_challenge_kind(challenge_kind, db).await {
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
