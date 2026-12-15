-- School announcements can also be emailed. The groups and grade levels chosen are kept,
-- with how many addresses were found and how many of them the email reached.
ALTER TABLE lms_posts
    ADD COLUMN email_to     TEXT[] NOT NULL DEFAULT '{}'
        CHECK (email_to <@ ARRAY['families', 'students', 'staff']),
    ADD COLUMN email_grades INT[] NOT NULL DEFAULT '{}',
    ADD COLUMN email_total  INT NOT NULL DEFAULT 0,
    ADD COLUMN email_sent   INT NOT NULL DEFAULT 0,
    ADD COLUMN email_done   BOOLEAN NOT NULL DEFAULT true;
