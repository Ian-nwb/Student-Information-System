-- Withdrawal after registration, with the refund policy that decides what is charged.
ALTER TABLE enrollments
    DROP CONSTRAINT enrollments_status_check,
    ADD CONSTRAINT enrollments_status_check CHECK (status IN
        ('submitted', 'under_review', 'registered', 'enrolled', 'rejected', 'dropped', 'withdrawn')),
    ADD COLUMN withdrawn_on      DATE,
    ADD COLUMN withdrawal_reason TEXT NOT NULL DEFAULT '',
    ADD CHECK ((status = 'withdrawn') = (withdrawn_on IS NOT NULL));

DROP INDEX one_enrollment_per_year;
CREATE UNIQUE INDEX one_enrollment_per_year ON enrollments (school_year_id, student_id)
    WHERE status NOT IN ('rejected', 'dropped', 'withdrawn');

-- Share of the year's amount due kept by the school. Defaults follow the DepEd
-- Manual of Regulations for Private Schools: 10% in the first week of classes,
-- 20% in the second, and the full amount after that.
ALTER TABLE settings
    ADD COLUMN refund_charge_before_pct SMALLINT NOT NULL DEFAULT 0 CHECK (refund_charge_before_pct BETWEEN 0 AND 100),
    ADD COLUMN refund_charge_week1_pct  SMALLINT NOT NULL DEFAULT 10 CHECK (refund_charge_week1_pct BETWEEN 0 AND 100),
    ADD COLUMN refund_charge_week2_pct  SMALLINT NOT NULL DEFAULT 20 CHECK (refund_charge_week2_pct BETWEEN 0 AND 100);
