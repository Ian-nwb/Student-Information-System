-- Announcements and materials. Without a class, the post is for the whole school.
CREATE TABLE lms_posts (
    id          BIGSERIAL PRIMARY KEY,
    offering_id BIGINT REFERENCES class_offerings(id) ON DELETE CASCADE,
    author_id   BIGINT NOT NULL REFERENCES users(id),
    title       TEXT NOT NULL,
    body        TEXT NOT NULL DEFAULT '',
    link        TEXT NOT NULL DEFAULT '' CHECK (link = '' OR link ~ '^https?://'),
    file_id     BIGINT REFERENCES files(id),
    file_name   TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    edited_at   TIMESTAMPTZ
);
CREATE INDEX ON lms_posts (offering_id, created_at DESC);

-- Senior High research papers and capstone projects.
CREATE TABLE library_entries (
    id           BIGSERIAL PRIMARY KEY,
    title        TEXT NOT NULL,
    authors      TEXT NOT NULL,
    abstract     TEXT NOT NULL,
    keywords     TEXT NOT NULL DEFAULT '',
    strand       TEXT NOT NULL CHECK (strand IN ('STEM', 'ABM', 'HUMSS', 'GAS', 'TVL')),
    school_year  TEXT NOT NULL,
    file_id      BIGINT NOT NULL REFERENCES files(id),
    status       TEXT NOT NULL DEFAULT 'submitted' CHECK (status IN ('submitted', 'published', 'returned', 'unpublished')),
    -- Why it was returned or unpublished.
    reason       TEXT NOT NULL DEFAULT '',
    submitted_by BIGINT NOT NULL REFERENCES users(id),
    submitted_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_by   BIGINT REFERENCES users(id),
    decided_at   TIMESTAMPTZ
);
CREATE INDEX ON library_entries (status, submitted_at DESC);

CREATE TABLE evaluation_forms (
    id             BIGSERIAL PRIMARY KEY,
    school_year_id BIGINT NOT NULL REFERENCES school_years(id),
    title          TEXT NOT NULL,
    -- NULL covers every subject. Otherwise Senior High subjects of the other semester are left out.
    semester       SMALLINT CHECK (semester IN (1, 2)),
    opens_on       DATE NOT NULL,
    closes_on      DATE NOT NULL CHECK (closes_on >= opens_on),
    -- Students were told that it opened.
    announced      BOOLEAN NOT NULL DEFAULT false,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE evaluation_questions (
    id       BIGSERIAL PRIMARY KEY,
    form_id  BIGINT NOT NULL REFERENCES evaluation_forms(id) ON DELETE CASCADE,
    position INT NOT NULL,
    text     TEXT NOT NULL,
    UNIQUE (form_id, position)
);

-- Who has rated whom. Kept apart from the answers, with nothing that links the two.
CREATE TABLE evaluation_done (
    form_id    BIGINT NOT NULL REFERENCES evaluation_forms(id),
    student_id BIGINT NOT NULL REFERENCES students(id),
    teacher_id BIGINT NOT NULL REFERENCES users(id),
    PRIMARY KEY (form_id, student_id, teacher_id)
);

-- Anonymous: no student, no time, and a random id that does not show the order.
CREATE TABLE evaluation_responses (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    form_id    BIGINT NOT NULL REFERENCES evaluation_forms(id),
    teacher_id BIGINT NOT NULL REFERENCES users(id),
    comment    TEXT NOT NULL DEFAULT ''
);
CREATE INDEX ON evaluation_responses (form_id, teacher_id);

CREATE TABLE evaluation_answers (
    response_id UUID NOT NULL REFERENCES evaluation_responses(id) ON DELETE CASCADE,
    question_id BIGINT NOT NULL REFERENCES evaluation_questions(id),
    score       SMALLINT NOT NULL CHECK (score BETWEEN 1 AND 5),
    PRIMARY KEY (response_id, question_id)
);

INSERT INTO permissions (key, description) VALUES
    ('lms.manage', 'Post school announcements and manage class pages'),
    ('library.view', 'Read the e-library'),
    ('library.submit', 'Submit student research to the e-library'),
    ('library.manage', 'Review and manage e-library entries'),
    ('evaluation.manage', 'Create faculty evaluations and see all results');
INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN (VALUES
    ('lms.manage', ARRAY['admin', 'owner']),
    ('library.view', ARRAY['student', 'faculty', 'registrar', 'cashier', 'hr', 'maintenance', 'it', 'admin', 'owner']),
    ('library.submit', ARRAY['faculty']),
    ('library.manage', ARRAY['admin', 'owner']),
    ('evaluation.manage', ARRAY['admin', 'owner'])
) AS p(key, roles) ON r.key = ANY(p.roles);
