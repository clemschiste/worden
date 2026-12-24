use sqlx::SqlitePool;
use crate::words::model::Word;
use crate::challenges::model::AnswerSheet;

pub async fn sql_fetch_noun_article(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    if let Some(word) = sqlx::query_as!(
        Word,
        r#"
            SELECT words.id, words.word, words.translation
            FROM words
            INNER JOIN nouns
                ON nouns.word_id=words.id
            ORDER BY RANDOM()
            LIMIT 1;
        "#
    )
    .fetch_optional(db)
    .await?

    &&

    let Some(answer) = sqlx::query_scalar(
        r#"
            SELECT gender
            FROM nouns
            WHERE nouns.word_id = (?)
        "#
    )
    .bind(word.id)
    .fetch_optional(db)
    .await?

    {
        let sheet = AnswerSheet {
            word: word.word,
            accepted: vec![answer]
        };
        Ok(Some(sheet))
    } else {
        Ok(None)
    }
}
