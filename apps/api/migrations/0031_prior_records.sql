-- Final grades from school years before this system, often from another school, typed in
-- by the Registrar from the old Form 137 or report cards so they print on the new one.
CREATE TABLE prior_records (
    id              BIGSERIAL PRIMARY KEY,
    student_id      BIGINT NOT NULL REFERENCES students(id) ON DELETE CASCADE,
    school_name     TEXT NOT NULL,
    deped_school_id TEXT NOT NULL DEFAULT '',
    school_year     TEXT NOT NULL,
    grade_level_id  INT NOT NULL REFERENCES grade_levels(id),
    general_average DOUBLE PRECISION CHECK (general_average BETWEEN 60 AND 100),
    remarks         TEXT NOT NULL DEFAULT '',
    entered_by      BIGINT NOT NULL REFERENCES users(id),
    entered_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX ON prior_records (student_id);

CREATE TABLE prior_record_subjects (
    record_id    BIGINT NOT NULL REFERENCES prior_records(id) ON DELETE CASCADE,
    position     SMALLINT NOT NULL,
    subject_name TEXT NOT NULL,
    final_grade  DOUBLE PRECISION CHECK (final_grade BETWEEN 60 AND 100),
    PRIMARY KEY (record_id, position)
);
