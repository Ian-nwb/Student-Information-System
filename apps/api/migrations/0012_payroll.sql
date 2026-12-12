-- Regular holidays and special non-working days are paid differently when worked.
ALTER TABLE holidays ADD COLUMN regular BOOLEAN NOT NULL DEFAULT false;
UPDATE holidays SET regular = true
WHERE name ~* '(new year''s day|maundy thursday|good friday|valor|kagitingan|lab(o|ou)r day|independence|national heroes|bonifacio|christmas day|rizal|eid)'
  AND name !~* 'lunar|chinese';

-- Overtime is paid only for the minutes HR approved.
CREATE TABLE overtime_approvals (
    employee_id BIGINT NOT NULL REFERENCES employees(id) ON DELETE CASCADE,
    day         DATE NOT NULL,
    minutes     INT NOT NULL CHECK (minutes BETWEEN 0 AND 1440),
    approved_by BIGINT NOT NULL REFERENCES users(id),
    approved_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (employee_id, day)
);

-- Contribution rules set by law, in percent and centavos. HR edits them when they change.
CREATE TABLE payroll_rates (
    id                    BOOLEAN PRIMARY KEY DEFAULT true CHECK (id),
    sss_employee          FLOAT8 NOT NULL DEFAULT 5 CHECK (sss_employee BETWEEN 0 AND 100),
    sss_employer          FLOAT8 NOT NULL DEFAULT 10 CHECK (sss_employer BETWEEN 0 AND 100),
    sss_min_credit        BIGINT NOT NULL DEFAULT 500000 CHECK (sss_min_credit >= 0),
    sss_max_credit        BIGINT NOT NULL DEFAULT 3500000 CHECK (sss_max_credit >= sss_min_credit),
    sss_ec_low            BIGINT NOT NULL DEFAULT 1000 CHECK (sss_ec_low >= 0),
    sss_ec_high           BIGINT NOT NULL DEFAULT 3000 CHECK (sss_ec_high >= 0),
    sss_ec_from           BIGINT NOT NULL DEFAULT 1500000 CHECK (sss_ec_from >= 0),
    philhealth            FLOAT8 NOT NULL DEFAULT 5 CHECK (philhealth BETWEEN 0 AND 100),
    philhealth_min_salary BIGINT NOT NULL DEFAULT 1000000 CHECK (philhealth_min_salary >= 0),
    philhealth_max_salary BIGINT NOT NULL DEFAULT 10000000 CHECK (philhealth_max_salary >= philhealth_min_salary),
    pagibig_employee      FLOAT8 NOT NULL DEFAULT 2 CHECK (pagibig_employee BETWEEN 0 AND 100),
    pagibig_employer      FLOAT8 NOT NULL DEFAULT 2 CHECK (pagibig_employer BETWEEN 0 AND 100),
    pagibig_max_salary    BIGINT NOT NULL DEFAULT 1000000 CHECK (pagibig_max_salary >= 0),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);
INSERT INTO payroll_rates DEFAULT VALUES;

-- BIR withholding tax on compensation, semi-monthly, from January 1, 2023.
CREATE TABLE tax_brackets (
    over_centavos BIGINT PRIMARY KEY CHECK (over_centavos >= 0),
    base_centavos BIGINT NOT NULL CHECK (base_centavos >= 0),
    rate          FLOAT8 NOT NULL CHECK (rate BETWEEN 0 AND 100)
);
INSERT INTO tax_brackets VALUES
    (1041700, 0, 15),
    (1666700, 93750, 20),
    (3333300, 427070, 25),
    (8333300, 1677070, 30),
    (33333300, 9177070, 35);

-- Loans and other amounts taken from each payroll until paid.
CREATE TABLE employee_loans (
    id                  BIGSERIAL PRIMARY KEY,
    employee_id         BIGINT NOT NULL REFERENCES employees(id),
    name                TEXT NOT NULL,
    total_centavos      BIGINT NOT NULL CHECK (total_centavos > 0),
    per_cutoff_centavos BIGINT NOT NULL CHECK (per_cutoff_centavos > 0),
    stopped             BOOLEAN NOT NULL DEFAULT false
);

CREATE TABLE payroll_runs (
    id           BIGSERIAL PRIMARY KEY,
    starts_on    DATE NOT NULL UNIQUE,
    ends_on      DATE NOT NULL CHECK (ends_on > starts_on),
    status       TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'for_approval', 'approved', 'released')),
    prepared_by  BIGINT NOT NULL REFERENCES users(id),
    approved_by  BIGINT REFERENCES users(id),
    approved_at  TIMESTAMPTZ,
    released_at  TIMESTAMPTZ,
    -- Why the Owner sent it back.
    note         TEXT NOT NULL DEFAULT '',
    CHECK (status NOT IN ('approved', 'released') OR approved_by IS NOT NULL)
);

-- A copy of everything used, so later changes to the employee or the rates do not change it.
CREATE TABLE payslips (
    id                  BIGSERIAL PRIMARY KEY,
    run_id              BIGINT NOT NULL REFERENCES payroll_runs(id) ON DELETE CASCADE,
    employee_id         BIGINT NOT NULL REFERENCES employees(id),
    full_name           TEXT NOT NULL,
    employee_number     TEXT NOT NULL,
    position            TEXT NOT NULL,
    department          TEXT NOT NULL,
    bank_account        TEXT NOT NULL,
    pay_basis           TEXT NOT NULL,
    rate_centavos       BIGINT NOT NULL,
    -- Pay that contributions are based on.
    base_centavos       BIGINT NOT NULL,
    gross_centavos      BIGINT NOT NULL,
    deductions_centavos BIGINT NOT NULL,
    net_centavos        BIGINT NOT NULL,
    -- Has to be fixed before approval.
    problem             TEXT NOT NULL DEFAULT '',
    note                TEXT NOT NULL DEFAULT '',
    UNIQUE (run_id, employee_id)
);

CREATE TABLE payslip_lines (
    id              BIGSERIAL PRIMARY KEY,
    payslip_id      BIGINT NOT NULL REFERENCES payslips(id) ON DELETE CASCADE,
    -- 'time' lowers the gross pay: absences, lates, leave without pay.
    kind            TEXT NOT NULL CHECK (kind IN ('earning', 'time', 'deduction', 'employer')),
    code            TEXT NOT NULL,
    label           TEXT NOT NULL,
    detail          TEXT NOT NULL DEFAULT '',
    amount_centavos BIGINT NOT NULL CHECK (amount_centavos >= 0),
    taxable         BOOLEAN NOT NULL DEFAULT true,
    loan_id         BIGINT REFERENCES employee_loans(id),
    -- Added by HR. Kept when the payroll is computed again.
    manual          BOOLEAN NOT NULL DEFAULT false
);
CREATE INDEX ON payslip_lines (payslip_id);
CREATE INDEX ON payslip_lines (loan_id);

INSERT INTO permissions (key, description) VALUES
    ('payroll.approve', 'Approve payroll runs');
INSERT INTO role_permissions (role_id, permission_key)
SELECT id, 'payroll.approve' FROM roles WHERE key = 'owner';
