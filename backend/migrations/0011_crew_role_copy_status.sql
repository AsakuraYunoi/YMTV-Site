ALTER TABLE activity_crew
  ADD COLUMN copy_status TEXT NOT NULL DEFAULT 'pending'
  CHECK (copy_status IN ('pending', 'copying', 'done'));

UPDATE activity_crew
SET copy_status = COALESCE(
  (
    SELECT ap.copy_status
    FROM activity_participants ap
    WHERE ap.activity_id = activity_crew.activity_id
      AND ap.member_id = activity_crew.member_id
  ),
  'pending'
);
