ALTER TABLE activity_participants
  ADD COLUMN copy_status TEXT NOT NULL DEFAULT 'pending'
  CHECK (copy_status IN ('pending', 'copying', 'done'));

UPDATE activity_participants
SET copy_status = COALESCE(
  (SELECT a.copy_status FROM activities a WHERE a.id = activity_participants.activity_id),
  'pending'
);
