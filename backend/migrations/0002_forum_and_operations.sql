ALTER TABLE notes ADD COLUMN board TEXT NOT NULL DEFAULT '成片展映';
ALTER TABLE notes ADD COLUMN is_pinned INTEGER NOT NULL DEFAULT 0;
ALTER TABLE notes ADD COLUMN is_featured INTEGER NOT NULL DEFAULT 0;
ALTER TABLE notes ADD COLUMN is_locked INTEGER NOT NULL DEFAULT 0;
ALTER TABLE notes ADD COLUMN view_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE notes ADD COLUMN last_reply_at TEXT NOT NULL DEFAULT '';
ALTER TABLE notes ADD COLUMN activity_id TEXT REFERENCES activities(id) ON DELETE SET NULL;
ALTER TABLE notes ADD COLUMN external_video_url TEXT;

UPDATE notes SET last_reply_at = published_at WHERE last_reply_at = '';

ALTER TABLE note_comments ADD COLUMN image_url TEXT;

CREATE TABLE IF NOT EXISTS note_comment_likes (
  comment_id TEXT NOT NULL REFERENCES note_comments(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  PRIMARY KEY (comment_id, member_id)
);

CREATE TABLE IF NOT EXISTS note_bookmarks (
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  PRIMARY KEY (note_id, member_id)
);

CREATE TABLE IF NOT EXISTS note_subscriptions (
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  PRIMARY KEY (note_id, member_id)
);

INSERT OR IGNORE INTO note_subscriptions (note_id, member_id, created_at)
SELECT id, author_id, published_at FROM notes;

ALTER TABLE members ADD COLUMN approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('approved', 'pending', 'rejected'));

ALTER TABLE activities ADD COLUMN copy_status_updated_by TEXT REFERENCES members(id) ON DELETE SET NULL;
ALTER TABLE activities ADD COLUMN copy_status_updated_at TEXT;

CREATE TABLE IF NOT EXISTS station_gear (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  category TEXT NOT NULL,
  asset_code TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'available' CHECK (status IN ('available', 'borrowed', 'maintenance')),
  notes TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS gear_loans (
  id TEXT PRIMARY KEY,
  gear_id TEXT NOT NULL REFERENCES station_gear(id) ON DELETE CASCADE,
  borrower_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  activity_id TEXT REFERENCES activities(id) ON DELETE SET NULL,
  purpose TEXT NOT NULL DEFAULT '',
  borrowed_at TEXT NOT NULL,
  due_date TEXT NOT NULL,
  returned_at TEXT,
  status TEXT NOT NULL DEFAULT 'borrowed' CHECK (status IN ('borrowed', 'returned')),
  created_at TEXT NOT NULL
);

ALTER TABLE uploads ADD COLUMN media_url TEXT NOT NULL DEFAULT '';

CREATE INDEX IF NOT EXISTS notes_board_pinned_reply_idx ON notes(is_pinned DESC, last_reply_at DESC);
CREATE INDEX IF NOT EXISTS notes_activity_id_idx ON notes(activity_id);
CREATE INDEX IF NOT EXISTS note_comment_likes_member_idx ON note_comment_likes(member_id);
CREATE INDEX IF NOT EXISTS note_bookmarks_member_idx ON note_bookmarks(member_id);
CREATE INDEX IF NOT EXISTS note_subscriptions_member_idx ON note_subscriptions(member_id);
CREATE INDEX IF NOT EXISTS gear_loans_gear_idx ON gear_loans(gear_id);
CREATE INDEX IF NOT EXISTS gear_loans_borrower_idx ON gear_loans(borrower_id);
