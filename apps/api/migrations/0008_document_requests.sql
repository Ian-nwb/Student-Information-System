-- Documents the Registrar issues. One without a fee set is not offered yet; a fee of 0 is free.
CREATE TABLE document_types (
    id              BIGSERIAL PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE,
    fee_centavos    BIGINT CHECK (fee_centavos >= 0),
    processing_days INT NOT NULL DEFAULT 5 CHECK (processing_days BETWEEN 0 AND 60)
);
INSERT INTO document_types (name) VALUES
    ('Form 137 (SF10)'),
    ('Certified true copy of SF9'),
    ('Certificate of enrollment'),
    ('Certificate of good moral character'),
    ('Certificate of grades'),
    ('Certificate of graduation');

CREATE TABLE document_requests (
    id                 BIGSERIAL PRIMARY KEY,
    document_type_id   BIGINT NOT NULL REFERENCES document_types(id),
    -- Copied at the time of the request, so later fee changes do not touch it.
    fee_centavos       BIGINT NOT NULL CHECK (fee_centavos >= 0),
    processing_days    INT NOT NULL,
    purpose            TEXT NOT NULL,
    status             TEXT NOT NULL DEFAULT 'requested' CHECK (status IN
                       ('requested', 'for_payment', 'verified', 'processing', 'ready', 'released', 'rejected')),
    -- Empty on a graduate's request until the Registrar matches it to a record.
    student_id         BIGINT REFERENCES students(id),
    -- The portal account that asked. Graduates have no account and fill in the columns below.
    requested_by       BIGINT REFERENCES users(id),
    graduate_name      TEXT,
    graduate_number    TEXT,
    graduate_birthdate DATE,
    graduate_email     TEXT,
    graduate_phone     TEXT,
    rejection_reason   TEXT NOT NULL DEFAULT '',
    requested_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    ready_on           DATE,
    released_at        TIMESTAMPTZ,
    released_by        BIGINT REFERENCES users(id),
    CHECK (num_nonnulls(graduate_name, graduate_number, graduate_birthdate, graduate_email, graduate_phone)
           = CASE WHEN requested_by IS NULL THEN 5 ELSE 0 END),
    CHECK (student_id IS NOT NULL OR (requested_by IS NULL AND status IN ('requested', 'rejected'))),
    CHECK ((status = 'released') = (released_at IS NOT NULL))
);
CREATE INDEX ON document_requests (student_id);
CREATE INDEX ON document_requests (requested_at) WHERE status NOT IN ('released', 'rejected');

-- A payment settles either school fees or one document request.
ALTER TABLE payments
    ALTER COLUMN enrollment_id DROP NOT NULL,
    ADD COLUMN document_request_id BIGINT REFERENCES document_requests(id),
    ADD CHECK (num_nonnulls(enrollment_id, document_request_id) = 1);
CREATE INDEX ON payments (document_request_id);

INSERT INTO permissions (key, description) VALUES
    ('documents.view', 'View document requests'),
    ('documents.manage', 'Process document requests and set their fees');

INSERT INTO role_permissions (role_id, permission_key)
SELECT r.id, p.key FROM roles r JOIN permissions p ON
    (r.key IN ('registrar', 'cashier', 'admin', 'owner') AND p.key = 'documents.view') OR
    (r.key IN ('registrar', 'owner') AND p.key = 'documents.manage');
