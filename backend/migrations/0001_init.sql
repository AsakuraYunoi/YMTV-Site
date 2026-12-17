CREATE TABLE members (
  id TEXT PRIMARY KEY,
  student_id TEXT UNIQUE,
  name TEXT NOT NULL,
  password_hash TEXT,
  avatar_url TEXT,
  cohort INTEGER NOT NULL,
  direction TEXT NOT NULL,
  role TEXT NOT NULL DEFAULT 'member' CHECK (role IN ('super_admin', 'member')),
  is_registered INTEGER NOT NULL DEFAULT 0,
  bio TEXT NOT NULL DEFAULT '',
  equipment_model_ids TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL
);

CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  csrf_token TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE notes (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  excerpt TEXT NOT NULL DEFAULT '',
  content TEXT NOT NULL,
  category TEXT NOT NULL,
  media_type TEXT NOT NULL CHECK (media_type IN ('image', 'video')),
  media_url TEXT NOT NULL,
  poster_url TEXT NOT NULL,
  author_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  published_at TEXT NOT NULL
);

CREATE TABLE note_likes (
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  PRIMARY KEY (note_id, member_id)
);

CREATE TABLE note_comments (
  id TEXT PRIMARY KEY,
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  author_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  content TEXT NOT NULL,
  reply_to_id TEXT REFERENCES note_comments(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE activities (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  date TEXT NOT NULL,
  location TEXT NOT NULL,
  copy_status TEXT NOT NULL DEFAULT 'pending' CHECK (copy_status IN ('pending', 'copying', 'done')),
  history_card_count INTEGER,
  created_by TEXT REFERENCES members(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE activity_crew (
  activity_id TEXT NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('photography', 'videography', 'drone')),
  PRIMARY KEY (activity_id, member_id, role)
);

CREATE TABLE activity_participants (
  activity_id TEXT NOT NULL REFERENCES activities(id) ON DELETE CASCADE,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  created_at TEXT NOT NULL,
  PRIMARY KEY (activity_id, member_id)
);

CREATE TABLE storage_cards (
  id TEXT PRIMARY KEY,
  owner_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  type TEXT NOT NULL CHECK (type IN ('SD', 'TF')),
  capacity TEXT NOT NULL,
  front_image_url TEXT,
  activity_id TEXT REFERENCES activities(id) ON DELETE SET NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE carousel_slides (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  image_url TEXT NOT NULL,
  link TEXT NOT NULL DEFAULT '/share',
  online INTEGER NOT NULL DEFAULT 1,
  "order" INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE role_permissions (
  role TEXT PRIMARY KEY CHECK (role IN ('super_admin', 'member')),
  permission_ids TEXT NOT NULL DEFAULT '[]'
);

CREATE TABLE site_settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE notifications (
  id TEXT PRIMARY KEY,
  recipient_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  actor_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  type TEXT NOT NULL CHECK (type IN ('like', 'comment', 'reply', 'activity', 'activity-assignment')),
  note_id TEXT REFERENCES notes(id) ON DELETE CASCADE,
  comment_id TEXT REFERENCES note_comments(id) ON DELETE CASCADE,
  activity_id TEXT REFERENCES activities(id) ON DELETE CASCADE,
  is_read INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE uploads (
  id TEXT PRIMARY KEY,
  member_id TEXT NOT NULL REFERENCES members(id) ON DELETE CASCADE,
  filename TEXT NOT NULL,
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX notes_published_at_idx ON notes(published_at DESC);
CREATE INDEX notes_author_id_idx ON notes(author_id);
CREATE INDEX note_comments_note_id_idx ON note_comments(note_id);
CREATE INDEX note_likes_member_id_idx ON note_likes(member_id);
CREATE INDEX activities_created_at_idx ON activities(created_at DESC);
CREATE INDEX notifications_recipient_idx ON notifications(recipient_id, created_at DESC);
CREATE INDEX sessions_member_id_idx ON sessions(member_id);
