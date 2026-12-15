-- The day each grading period after the first starts. Empty means equal parts of the year.
ALTER TABLE school_years ADD COLUMN period_starts DATE[] NOT NULL DEFAULT '{}';
