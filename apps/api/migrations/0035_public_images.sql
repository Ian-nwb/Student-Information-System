-- The logo and campus photos, kept here when no Cloudinary account is set up.
CREATE TABLE public_images (
    id           BIGSERIAL PRIMARY KEY,
    content_type TEXT NOT NULL,
    data         BYTEA NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
