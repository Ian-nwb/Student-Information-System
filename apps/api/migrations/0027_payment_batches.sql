-- One payment can cover several document requests: one row per request, all with the
-- batch_id of the first. They are verified or rejected together, under one official receipt.
ALTER TABLE payments
    ADD COLUMN batch_id BIGINT REFERENCES payments(id),
    ADD CHECK (batch_id IS NULL OR document_request_id IS NOT NULL);
ALTER TABLE payments ADD COLUMN batch_key BIGINT GENERATED ALWAYS AS (coalesce(batch_id, id)) STORED;
CREATE INDEX ON payments (batch_id) WHERE batch_id IS NOT NULL;

-- A receipt number belongs to one payment or one batch, never to two.
CREATE TABLE receipts (
    number    BIGINT PRIMARY KEY,
    batch_key BIGINT NOT NULL UNIQUE,
    UNIQUE (number, batch_key)
);
INSERT INTO receipts (number, batch_key)
SELECT receipt_number, id FROM payments WHERE receipt_number IS NOT NULL;
ALTER TABLE payments
    DROP CONSTRAINT payments_receipt_number_key,
    ADD FOREIGN KEY (receipt_number, batch_key) REFERENCES receipts (number, batch_key);
CREATE INDEX ON payments (receipt_number);
