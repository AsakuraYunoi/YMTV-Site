CREATE TABLE notifications_new (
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

INSERT INTO notifications_new (
  id, recipient_id, actor_id, type, note_id, comment_id, activity_id, is_read, created_at
)
SELECT id, recipient_id, actor_id, type, note_id, comment_id, activity_id, is_read, created_at
FROM notifications;

DROP TABLE notifications;
ALTER TABLE notifications_new RENAME TO notifications;

CREATE INDEX IF NOT EXISTS notifications_recipient_idx ON notifications(recipient_id, created_at DESC);
