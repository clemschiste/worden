CREATE TABLE word_progress (
    word_id INTEGER PRIMARY KEY REFERENCES words(id)
        ON DELETE CASCADE,
    attempts INTEGER NOT NULL DEFAULT 0,
    correct_attempts INTEGER NOT NULL DEFAULT 0,

    last_attempt_at TEXT,
    last_correct_at TEXT,

    CHECK (attempts >= 0),
    CHECK (correct_attempts >= 0),
    CHECK (correct_attempts <= attempts)
);
