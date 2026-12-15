ALTER TABLE users ALTER COLUMN password_hash DROP NOT NULL;

CREATE TABLE google_identities (
    subject text PRIMARY KEY CHECK (octet_length(subject) BETWEEN 1 AND 255),
    user_id uuid NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE
);

CREATE TABLE google_sign_in_attempts (
    state_hash bytea PRIMARY KEY,
    browser_hash bytea NOT NULL,
    nonce text NOT NULL,
    verifier text NOT NULL,
    resume_editor boolean NOT NULL,
    link_user_id uuid REFERENCES users(id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL DEFAULT (clock_timestamp() + interval '10 minutes')
);
CREATE INDEX google_sign_in_expiry ON google_sign_in_attempts (expires_at);
