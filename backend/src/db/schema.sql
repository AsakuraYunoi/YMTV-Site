-- 当前数据库完整表结构（幂等建表，仅供全新空库或测试初始化使用，不含历史迁移）


CREATE TABLE IF NOT EXISTS activities (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  date TEXT NOT NULL,
  location TEXT NOT NULL,
  copy_status TEXT NOT NULL DEFAULT 'pending' CHECK (copy_status IN ('pending', 'copying', 'done')),
  history_card_count INTEGER,
  created_by TEXT REFERENCES members(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL
, copy_status_updated_by TEXT REFERENCES members(id) ON DELETE SET NULL, copy_status_updated_at TEXT, extra_json TEXT NOT NULL DEFAULT '{}');

CREATE TABLE IF NOT EXISTS activity_crew (
  activity_id TEXT NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('photography', 'videography', 'drone')), copy_status TEXT NOT NULL DEFAULT 'pending'
  CHECK (copy_status IN ('pending', 'copying', 'done')),
  PRIMARY KEY (activity_id, member_id, role)
);

CREATE TABLE IF NOT EXISTS activity_participants (
  activity_id TEXT NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL, copy_status TEXT NOT NULL DEFAULT 'pending'
  CHECK (copy_status IN ('pending', 'copying', 'done')),
  PRIMARY KEY (activity_id, member_id)
);

CREATE TABLE IF NOT EXISTS carousel_slides (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  image_url TEXT NOT NULL,
  link TEXT NOT NULL DEFAULT '/share',
  online INTEGER NOT NULL DEFAULT 1,
  "order" INTEGER NOT NULL DEFAULT 0,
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
, extra_json TEXT NOT NULL DEFAULT '{}');

CREATE TABLE IF NOT EXISTS "members" (
      id TEXT PRIMARY KEY,
      student_id TEXT UNIQUE,
      name TEXT NOT NULL,
      password_hash TEXT,
      avatar_url TEXT,
      banner_url TEXT,
      cohort INTEGER NOT NULL,
      direction TEXT NOT NULL,
      role TEXT NOT NULL DEFAULT 'member' CHECK (role IN ('super_admin', 'member', 'guest')),
      is_registered INTEGER NOT NULL DEFAULT 0,
      approval_status TEXT NOT NULL DEFAULT 'approved' CHECK (approval_status IN ('approved', 'pending', 'rejected')),
      bio TEXT NOT NULL DEFAULT '',
      equipment_model_ids TEXT NOT NULL DEFAULT '[]',
      extra_json TEXT NOT NULL DEFAULT '{}',
      created_at TEXT NOT NULL,
      yunopass_id TEXT,
      yunopass_uid INTEGER,
      email TEXT,
      email_verified INTEGER NOT NULL DEFAULT 0,
      nickname TEXT NOT NULL DEFAULT '',
      profile_reviewed INTEGER NOT NULL DEFAULT 0,
      staff_application_status TEXT NOT NULL DEFAULT 'none'
    );

CREATE TABLE IF NOT EXISTS note_bookmarks (
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  PRIMARY KEY (note_id, member_id)
);

CREATE TABLE IF NOT EXISTS note_comment_likes (
  comment_id TEXT NOT NULL REFERENCES note_comments(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  PRIMARY KEY (comment_id, member_id)
);

CREATE TABLE IF NOT EXISTS note_comments (
  id TEXT PRIMARY KEY,
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  author_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  content TEXT NOT NULL,
  reply_to_id TEXT REFERENCES note_comments(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL
, image_url TEXT);

CREATE TABLE IF NOT EXISTS note_likes (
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

CREATE TABLE IF NOT EXISTS "notes" (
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
, media_urls TEXT NOT NULL DEFAULT '[]', extra_json TEXT NOT NULL DEFAULT '{}', is_public INTEGER NOT NULL DEFAULT 0);

CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
  note_id UNINDEXED,
  title,
  content,
  author_name,
  tokenize = 'trigram'
);

CREATE TABLE IF NOT EXISTS "notifications" (
  id TEXT PRIMARY KEY,
  recipient_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  actor_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  type TEXT NOT NULL CHECK (type IN ('like', 'comment', 'reply', 'activity', 'activity-assignment', 'gear-loan')),
  note_id TEXT REFERENCES notes(id) ON DELETE CASCADE,
  comment_id TEXT REFERENCES note_comments(id) ON DELETE CASCADE,
  activity_id TEXT REFERENCES activities(id) ON DELETE CASCADE,
  gear_loan_id TEXT REFERENCES gear_loans(id) ON DELETE CASCADE,
  is_read INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS "role_permissions" (
      role TEXT PRIMARY KEY CHECK (role IN ('super_admin', 'member', 'guest')),
      permission_ids TEXT NOT NULL DEFAULT '[]'
    );

CREATE TABLE IF NOT EXISTS sessions (
  token_hash TEXT PRIMARY KEY,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  csrf_token TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS site_settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS station_gear (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  category TEXT NOT NULL,
  asset_code TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'available' CHECK (status IN ('available', 'borrowed', 'maintenance')),
  notes TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL
, extra_json TEXT NOT NULL DEFAULT '{}');

CREATE TABLE IF NOT EXISTS storage_cards (
  id TEXT PRIMARY KEY,
  owner_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('SD', 'TF')),
  capacity TEXT NOT NULL,
  front_image_url TEXT,
  activity_id TEXT REFERENCES activities(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS uploads (
  id TEXT PRIMARY KEY,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  filename TEXT NOT NULL,
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  created_at TEXT NOT NULL
, media_url TEXT NOT NULL DEFAULT '', original_media_url TEXT, transcode_status TEXT NOT NULL DEFAULT 'none', transcode_error TEXT, variants_json TEXT);

CREATE INDEX IF NOT EXISTS activities_created_at_idx ON activities(created_at DESC);

CREATE INDEX IF NOT EXISTS gear_loans_borrower_idx ON gear_loans(borrower_id);

CREATE INDEX IF NOT EXISTS gear_loans_gear_idx ON gear_loans(gear_id);

CREATE INDEX IF NOT EXISTS idx_members_staff_app
      ON members(staff_application_status);

CREATE UNIQUE INDEX IF NOT EXISTS idx_members_yunopass_id
      ON members(yunopass_id)
      WHERE yunopass_id IS NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_members_yunopass_uid
      ON members(yunopass_uid)
      WHERE yunopass_uid IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_notes_is_public ON notes(is_public);

CREATE INDEX IF NOT EXISTS note_bookmarks_member_idx ON note_bookmarks(member_id);

CREATE INDEX IF NOT EXISTS note_comment_likes_member_idx ON note_comment_likes(member_id);

CREATE INDEX IF NOT EXISTS note_comments_note_id_idx ON note_comments(note_id);

CREATE INDEX IF NOT EXISTS note_likes_member_id_idx ON note_likes(member_id);

CREATE INDEX IF NOT EXISTS note_subscriptions_member_idx ON note_subscriptions(member_id);

CREATE INDEX IF NOT EXISTS notes_activity_id_idx ON notes(activity_id);

CREATE INDEX IF NOT EXISTS notes_author_id_idx ON notes(author_id);

CREATE INDEX IF NOT EXISTS notes_board_pinned_reply_idx ON notes(is_pinned DESC, last_reply_at DESC);

CREATE INDEX IF NOT EXISTS notes_published_at_idx ON notes(published_at DESC);

CREATE INDEX IF NOT EXISTS notifications_recipient_idx ON notifications(recipient_id, created_at DESC);

CREATE INDEX IF NOT EXISTS sessions_member_id_idx ON sessions(member_id);

CREATE TRIGGER IF NOT EXISTS notes_fts_ad AFTER DELETE ON notes BEGIN
  DELETE FROM notes_fts WHERE note_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS notes_fts_ai AFTER INSERT ON notes BEGIN
      INSERT INTO notes_fts (note_id, title, content, author_name)
      VALUES (
        new.id,
        new.title,
        new.content,
        COALESCE((SELECT name FROM members WHERE id = new.author_id), '')
      );
    END;

CREATE TRIGGER IF NOT EXISTS notes_fts_au AFTER UPDATE OF title, content, author_id ON notes BEGIN
      DELETE FROM notes_fts WHERE note_id = old.id;
      INSERT INTO notes_fts (note_id, title, content, author_name)
      VALUES (
        new.id,
        new.title,
        new.content,
        COALESCE((SELECT name FROM members WHERE id = new.author_id), '')
      );
    END;

CREATE TABLE IF NOT EXISTS user_preferences (
  member_id TEXT PRIMARY KEY REFERENCES members(id) ON DELETE CASCADE,
  preferences_json TEXT NOT NULL DEFAULT '{}',
  updated_at TEXT NOT NULL
);
