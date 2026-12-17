CREATE TABLE notes_live_new (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  excerpt TEXT NOT NULL DEFAULT '',
  content TEXT NOT NULL,
  board TEXT NOT NULL DEFAULT '成片展映',
  category TEXT NOT NULL,
  media_type TEXT NOT NULL CHECK (media_type IN ('text', 'image', 'video', 'live')),
  media_url TEXT NOT NULL DEFAULT '',
  poster_url TEXT NOT NULL DEFAULT '',
  author_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  published_at TEXT NOT NULL,
  last_reply_at TEXT NOT NULL DEFAULT '',
  is_pinned INTEGER NOT NULL DEFAULT 0,
  is_featured INTEGER NOT NULL DEFAULT 0,
  is_locked INTEGER NOT NULL DEFAULT 0,
  view_count INTEGER NOT NULL DEFAULT 0,
  activity_id TEXT REFERENCES activities(id) ON DELETE SET NULL,
  external_video_url TEXT
);

INSERT INTO notes_live_new (
  id, title, excerpt, content, board, category, media_type, media_url, poster_url,
  author_id, published_at, last_reply_at, is_pinned, is_featured, is_locked,
  view_count, activity_id, external_video_url
)
SELECT
  id, title, excerpt, content, board, category, media_type, media_url, poster_url,
  author_id, published_at, last_reply_at, is_pinned, is_featured, is_locked,
  view_count, activity_id, external_video_url
FROM notes;

DROP TABLE notes;
ALTER TABLE notes_live_new RENAME TO notes;

CREATE INDEX IF NOT EXISTS notes_published_at_idx ON notes(published_at DESC);
CREATE INDEX IF NOT EXISTS notes_author_id_idx ON notes(author_id);
CREATE INDEX IF NOT EXISTS notes_board_pinned_reply_idx ON notes(is_pinned DESC, last_reply_at DESC);
CREATE INDEX IF NOT EXISTS notes_activity_id_idx ON notes(activity_id);
