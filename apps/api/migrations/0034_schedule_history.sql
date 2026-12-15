-- Each work schedule applies from a date, so a new schedule does not recount earlier days.
CREATE TABLE employee_schedules (
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    starts_on   DATE NOT NULL,
    PRIMARY KEY (employee_id, starts_on)
);
INSERT INTO employee_schedules (employee_id, starts_on) SELECT id, hired_on FROM employees;

ALTER TABLE employee_shifts ADD COLUMN starts_on DATE;
UPDATE employee_shifts s SET starts_on = e.hired_on FROM employees e WHERE e.id = s.employee_id;
ALTER TABLE employee_shifts ALTER COLUMN starts_on SET NOT NULL,
    DROP CONSTRAINT employee_shifts_pkey,
    ADD PRIMARY KEY (employee_id, starts_on, day),
    ADD FOREIGN KEY (employee_id, starts_on) REFERENCES employee_schedules (employee_id, starts_on) ON DELETE CASCADE;
