-- The quizzes, seatwork and projects behind the written works and performance tasks of a
-- class record. With activities, a learner's total for the component is the sum of the scores.
CREATE TABLE grade_activities (
    id        BIGSERIAL PRIMARY KEY,
    sheet_id  BIGINT NOT NULL REFERENCES grade_sheets(id) ON DELETE CASCADE,
    component TEXT NOT NULL CHECK (component IN ('ww', 'pt')),
    position  SMALLINT NOT NULL,
    title     TEXT NOT NULL,
    max_score INT NOT NULL CHECK (max_score BETWEEN 1 AND 1000),
    UNIQUE (sheet_id, component, position)
);

CREATE TABLE activity_scores (
    activity_id   BIGINT NOT NULL REFERENCES grade_activities(id) ON DELETE CASCADE,
    enrollment_id BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    score         INT NOT NULL CHECK (score >= 0),
    PRIMARY KEY (activity_id, enrollment_id)
);
