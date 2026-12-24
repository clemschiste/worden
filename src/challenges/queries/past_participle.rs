use sqlx::SqlitePool;
use crate::words::model::Word;
use crate::challenges::model::AnswerSheet;

pub async fn sql_fetch_verb_pp(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    if let Some(word) = sqlx::query_as!(
        Word,
        r#"
            SELECT words.id, words.word, words.translation
            FROM words
            INNER JOIN verbs
                ON verbs.word_id=words.id
            ORDER BY RANDOM()
            LIMIT 1;
        "#
    )
    .fetch_optional(db)
    .await?

    &&

    let Some(past_participle) = sqlx::query_scalar(
        r#"
            SELECT past_participle
            FROM verbs
            WHERE word_id = (?);
        "#
    )
    .bind(word.id)
    .fetch_optional(db)
    .await?
    {
        let sheet = AnswerSheet {
            word: word.word,
            accepted: vec![past_participle]
        };
        Ok(Some(sheet))
    } else {
        Ok(None)
    }
}

