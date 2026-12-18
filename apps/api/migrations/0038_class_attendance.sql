-- Attendance of each class, taken by its subject teacher. The adviser's daily record
-- stays in student_attendance and is the one on the report card.
CREATE TABLE class_attendance (
    -- A class with attendance cannot be deleted.
    offering_id   BIGINT NOT NULL REFERENCES class_offerings(id),
    enrollment_id BIGINT NOT NULL REFERENCES enrollments(id) ON DELETE CASCADE,
    day           DATE NOT NULL,
    status        TEXT NOT NULL CHECK (status IN ('present', 'absent', 'late', 'excused')),
    recorded_by   BIGINT REFERENCES users(id),
    recorded_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (offering_id, enrollment_id, day)
);
CREATE INDEX ON class_attendance (enrollment_id, day);
