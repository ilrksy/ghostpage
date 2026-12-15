CREATE TABLE users (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  email text NOT NULL UNIQUE,
  password_hash text NOT NULL
);
CREATE TABLE workspaces (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  owner_id uuid NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE
);
CREATE TABLE sessions (
  token_hash bytea PRIMARY KEY,
  user_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at timestamptz NOT NULL
);
CREATE INDEX sessions_expiry ON sessions(expires_at);
CREATE TABLE pages (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  slug uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
  draft jsonb NOT NULL,
  revision integer NOT NULL DEFAULT 1,
  status text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'live', 'revoked')),
  expires_at timestamptz,
  published_version uuid,
  updated_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  CHECK ((status = 'draft') = (published_version IS NULL AND expires_at IS NULL))
);
CREATE INDEX pages_workspace_updated ON pages(workspace_id, updated_at DESC, id);
CREATE INDEX pages_workspace_expiry ON pages(workspace_id, expires_at) WHERE status = 'live';
CREATE TABLE page_versions (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  page_id uuid NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
  version_number integer NOT NULL CHECK (version_number > 0),
  content jsonb NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp(),
  UNIQUE(page_id,id),
  UNIQUE(page_id,version_number)
);
ALTER TABLE pages ADD FOREIGN KEY (id,published_version) REFERENCES page_versions(page_id,id);
CREATE TABLE abuse_reports (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  page_id uuid NOT NULL REFERENCES pages(id) ON DELETE CASCADE,
  category text NOT NULL CHECK (category IN ('phishing', 'harassment', 'other')),
  detail text NOT NULL,
  status text NOT NULL DEFAULT 'open' CHECK (status IN ('open','resolved','dismissed')),
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE INDEX reports_page_created ON abuse_reports(page_id,created_at DESC);
CREATE INDEX reports_open ON abuse_reports(created_at ASC) WHERE status = 'open';
CREATE TABLE audit_logs (
  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  actor text NOT NULL,
  action text NOT NULL,
  resource_id uuid NOT NULL,
  created_at timestamptz NOT NULL DEFAULT clock_timestamp()
);
CREATE TABLE ai_quota (
  workspace_id uuid NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
  usage_day date NOT NULL,
  used integer NOT NULL CHECK (used BETWEEN 0 AND 3),
  PRIMARY KEY(workspace_id,usage_day)
);
