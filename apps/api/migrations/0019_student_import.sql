-- What a family had paid for the school year before the school moved to this
-- system. It lowers the balance without using a receipt number.
ALTER TABLE enrollments ADD COLUMN paid_before_centavos BIGINT NOT NULL DEFAULT 0 CHECK (paid_before_centavos >= 0);
