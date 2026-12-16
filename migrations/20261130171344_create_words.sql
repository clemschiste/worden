CREATE TABLE words (
    id INTEGER PRIMARY KEY,
    word TEXT NOT NULL,
    translation TEXT NOT NULL,

    UNIQUE (word)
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
