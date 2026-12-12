-- Allowances that are tax-free up to a monthly limit (BIR RR 29-2025). Amounts are per month.
ALTER TABLE employees
    ADD COLUMN rice_centavos     BIGINT NOT NULL DEFAULT 0 CHECK (rice_centavos >= 0),
    ADD COLUMN clothing_centavos BIGINT NOT NULL DEFAULT 0 CHECK (clothing_centavos >= 0),
    ADD COLUMN laundry_centavos  BIGINT NOT NULL DEFAULT 0 CHECK (laundry_centavos >= 0),
    ADD COLUMN medical_centavos  BIGINT NOT NULL DEFAULT 0 CHECK (medical_centavos >= 0);

ALTER TABLE payroll_rates
    -- Percent added to the hourly rate from 10 PM to 6 AM.
    ADD COLUMN night_rate     FLOAT8 NOT NULL DEFAULT 10 CHECK (night_rate BETWEEN 0 AND 100),
    ADD COLUMN rice_limit     BIGINT NOT NULL DEFAULT 250000 CHECK (rice_limit >= 0),
    -- 8,000 a year.
    ADD COLUMN clothing_limit BIGINT NOT NULL DEFAULT 66666 CHECK (clothing_limit >= 0),
    ADD COLUMN laundry_limit  BIGINT NOT NULL DEFAULT 40000 CHECK (laundry_limit >= 0),
    ADD COLUMN medical_limit  BIGINT NOT NULL DEFAULT 33300 CHECK (medical_limit >= 0),
    -- 13th month pay and other benefits are tax-free up to this much a year.
    ADD COLUMN benefits_limit BIGINT NOT NULL DEFAULT 9000000 CHECK (benefits_limit >= 0);

-- Extra pay for everyone in a run. The bonus is a percent of a month's pay, a fixed amount, or both.
ALTER TABLE payroll_runs
    ADD COLUMN thirteenth     BOOLEAN NOT NULL DEFAULT false,
    ADD COLUMN bonus_label    TEXT NOT NULL DEFAULT '',
    ADD COLUMN bonus_percent  FLOAT8 NOT NULL DEFAULT 0 CHECK (bonus_percent BETWEEN 0 AND 500),
    ADD COLUMN bonus_centavos BIGINT NOT NULL DEFAULT 0 CHECK (bonus_centavos >= 0);
