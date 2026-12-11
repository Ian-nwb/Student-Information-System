-- Young students have no email; they sign in with their student number.
ALTER TABLE users ALTER COLUMN email DROP NOT NULL;

ALTER TABLE school_years
    ADD COLUMN enrollment_opens_on  DATE,
    ADD COLUMN enrollment_closes_on DATE,
    ADD COLUMN document_mode TEXT NOT NULL DEFAULT 'both' CHECK (document_mode IN ('onsite', 'online', 'both')),
    ADD CHECK (enrollment_closes_on >= enrollment_opens_on);

CREATE SEQUENCE student_number_seq;

CREATE TABLE students (
    id             BIGSERIAL PRIMARY KEY,
    user_id        BIGINT UNIQUE REFERENCES users(id),
    -- Assigned when the student is first registered.
    student_number TEXT UNIQUE,
    lrn            TEXT CHECK (lrn ~ '^[0-9]{12}$'),
    last_name      TEXT NOT NULL,
    first_name     TEXT NOT NULL,
    middle_name    TEXT NOT NULL DEFAULT '',
    suffix         TEXT NOT NULL DEFAULT '',
    sex            TEXT NOT NULL CHECK (sex IN ('male', 'female')),
    birthdate      DATE NOT NULL,
    address        TEXT NOT NULL,
    email          TEXT CHECK (email = lower(email)),
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- Applicants may repeat an LRN (the Registrar sees the match); registered students may not.
CREATE UNIQUE INDEX registered_lrn ON students (lrn) WHERE student_number IS NOT NULL;

CREATE TABLE student_guardians (
    student_id   BIGINT NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    user_id      BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    relationship TEXT NOT NULL,
    PRIMARY KEY (student_id, user_id)
);

CREATE TABLE enrollments (
    id                      BIGSERIAL PRIMARY KEY,
    school_year_id          BIGINT NOT NULL REFERENCES school_years(id),
    student_id              BIGINT NOT NULL REFERENCES students(id),
    grade_level_id          INT NOT NULL REFERENCES grade_levels(id),
    strand                  TEXT CHECK (strand IN ('STEM', 'ABM', 'HUMSS', 'GAS', 'TVL')),
    kind                    TEXT NOT NULL CHECK (kind IN ('new', 'transferee', 'returning')),
    status                  TEXT NOT NULL DEFAULT 'submitted'
                            CHECK (status IN ('submitted', 'under_review', 'registered', 'enrolled', 'rejected', 'dropped')),
    section_id              BIGINT REFERENCES sections(id),
    previous_school         TEXT NOT NULL DEFAULT '',
    guardian_name           TEXT NOT NULL,
    guardian_relationship   TEXT NOT NULL,
    guardian_email          TEXT NOT NULL CHECK (guardian_email = lower(guardian_email)),
    guardian_phone          TEXT NOT NULL,
    consent_at              TIMESTAMPTZ NOT NULL,
    rejection_reason        TEXT NOT NULL DEFAULT '',
    upload_token_hash       TEXT UNIQUE,
    upload_token_expires_at TIMESTAMPTZ,
    submitted_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at              TIMESTAMPTZ,
    decided_by              BIGINT REFERENCES users(id),
    CHECK ((grade_level_id >= 11) = (strand IS NOT NULL)),
    CHECK (status NOT IN ('registered', 'enrolled') OR section_id IS NOT NULL)
);
CREATE UNIQUE INDEX one_enrollment_per_year ON enrollments (school_year_id, student_id)
    WHERE status NOT IN ('rejected', 'dropped');
CREATE INDEX ON enrollments (section_id) WHERE status IN ('registered', 'enrolled');

CREATE TABLE files (
    id                       BIGSERIAL PRIMARY KEY,
    content_type             TEXT NOT NULL,
    size_bytes               INT NOT NULL,
    cloudinary_public_id     TEXT,
    -- Development only, when Cloudinary is not configured.
    data                     BYTEA,
    created_at               TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK ((data IS NULL) <> (cloudinary_public_id IS NULL))
);

CREATE TABLE enrollment_documents (
    enrollment_id BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    kind          TEXT NOT NULL CHECK (kind IN ('birth_certificate', 'report_card', 'good_moral', 'photo')),
    file_id       BIGINT REFERENCES files(id),
    bring_onsite  BOOLEAN NOT NULL DEFAULT false,
    -- Set when the Registrar has checked the upload or received the paper copy.
    completed_at  TIMESTAMPTZ,
    completed_by  BIGINT REFERENCES users(id),
    PRIMARY KEY (enrollment_id, kind)
);

INSERT INTO permissions (key, description) VALUES
    ('enrollment.view', 'View enrollment applications and class lists'),
    ('enrollment.manage', 'Review, register and reject enrollment applications');

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN permissions p ON
    (r.key IN ('registrar', 'owner') AND p.key IN ('enrollment.view', 'enrollment.manage')) OR
    (r.key IN ('admin', 'cashier') AND p.key = 'enrollment.view');
