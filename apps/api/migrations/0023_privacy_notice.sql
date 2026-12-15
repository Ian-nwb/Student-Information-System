-- The privacy notice as the school approved it. Until then the public page shows a draft.
ALTER TABLE settings
    ADD COLUMN privacy_notice TEXT NOT NULL DEFAULT '',
    ADD COLUMN privacy_approved_on DATE,
    ADD CHECK ((privacy_notice = '') = (privacy_approved_on IS NULL));
