-- A shift or time entry can run past midnight: an end at or before the start is on the next
-- day, as in 10 PM to 6 AM. An entry belongs to the day of its time in.
ALTER TABLE employee_shifts
    DROP CONSTRAINT employee_shifts_check,
    ADD CHECK (ends_at <> starts_at);
ALTER TABLE time_entries
    DROP CONSTRAINT time_entries_check,
    ADD CHECK (time_out <> time_in);
