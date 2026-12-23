ALTER TABLE verbs
ADD COLUMN auxiliary TEXT NOT NULL DEFAULT 'hebben'
CHECK (auxiliary IN ('zijn', 'hebben', 'both'));
