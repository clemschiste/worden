CREATE TABLE languages (
    id INTEGER PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('studied', 'translation'))
);

INSERT INTO languages (code, name, role)
VALUES ('nl', 'Nederlands', 'studied');

CREATE TABLE words (
    id INTEGER PRIMARY KEY,
    language_id INTEGER NOT NULL
        REFERENCES languages(id),
    word TEXT NOT NULL,

    UNIQUE (language_id, word)
);

CREATE TABLE translations (
    id INTEGER PRIMARY KEY,
    word_id INTEGER NOT NULL
        REFERENCES words(id) ON DELETE CASCADE,
    translation_word_id INTEGER NOT NULL
        REFERENCES words(id) ON DELETE CASCADE,
    UNIQUE(word_id, translation_word_id),
    CHECK(word_id != translation_word_id)
);

CREATE TABLE nouns (
    word_id INTEGER PRIMARY KEY REFERENCES words(id)
        ON DELETE CASCADE,
    gender TEXT NOT NULL CHECK (gender IN ('de', 'het')),
    plural TEXT NOT NULL
);

CREATE TABLE verbs (
    word_id INTEGER PRIMARY KEY REFERENCES words(id)
        ON DELETE CASCADE,
    auxiliary TEXT NOT NULL CHECK (auxiliary IN ('zijn', 'hebben', 'both')),
    past_participle TEXT NOT NULL
);

CREATE TABLE verb_conjugations (
    id INTEGER PRIMARY KEY,
    verb_id INTEGER NOT NULL REFERENCES verbs(word_id)
        ON DELETE CASCADE,

    tense TEXT NOT NULL CHECK (
        tense IN ('present', 'past')
    ),

    pronoun TEXT NOT NULL CHECK (
        pronoun IN (
            'ik',
            'jij',
            'hij_zij_het',
            'wij',
            'jullie',
            'zij'
        )
    ),

    conjugation TEXT NOT NULL,

    UNIQUE (verb_id, tense, pronoun)
);

CREATE TABLE adjectives (
    word_id INTEGER PRIMARY KEY REFERENCES words(id)
        ON DELETE CASCADE,
    comparative TEXT,
    superlative TEXT
);
