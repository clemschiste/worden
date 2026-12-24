use sqlx::SqlitePool;
use crate::challenges::model::AnswerSheet;

pub async fn sql_fetch_translation(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    let opt_word: Option<String> = sqlx::query_scalar(
        r#"
            SELECT word
            FROM words
            ORDER BY RANDOM()
            LIMIT 1;
        "#
    )
    .fetch_optional(db)
    .await?;

    if let Some(word) = opt_word

    &&

    let Some(answer) = sqlx::query_scalar(
        r#"
             SELECT translation
             FROM words
             WHERE words.word = (?);   
        "#
    )
    .bind(word.clone())
    .fetch_optional(db)
    .await?

    {
        let sheet = AnswerSheet {
            word,
            accepted: vec![answer]
        };

        Ok(Some(sheet))
    } else {
        Ok(None)
    }
}

// here there can be multiple answers
pub async fn sql_fetch_translation_rev(db: &SqlitePool) -> sqlx::Result<Option<AnswerSheet>> {
    let opt_translation: Option<String> = sqlx::query_scalar(
        r#"
            SELECT translation
            FROM words
            ORDER BY RANDOM()
            LIMIT 1
        "#
    )
    .fetch_optional(db)
    .await?;

    if let Some(translation) = opt_translation {
        let answers = sqlx::query_scalar(
            r#"
                 SELECT word
                 FROM words
                 WHERE words.translation = (?);   
            "#
        )
        .bind(translation.clone())
        .fetch_all(db)
        .await?;

        Ok(
            Some(AnswerSheet {
                word: translation,
                accepted: answers,
            })
        )
    } else {
        Ok(None)
    }
}
