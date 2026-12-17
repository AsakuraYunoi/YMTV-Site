-- Remove all demo / non-whitelisted members while preserving referential integrity.
-- Keeps only: 小六子, 白浩东, 梁展玮, 刘漪瀛, 张子宣.

DELETE FROM sessions
WHERE member_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM activity_crew
WHERE member_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM activity_participants
WHERE member_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

UPDATE activities
SET created_by = NULL
WHERE created_by IS NOT NULL
  AND created_by NOT IN (
    SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
  );

UPDATE activities
SET copy_status_updated_by = NULL
WHERE copy_status_updated_by IS NOT NULL
  AND copy_status_updated_by NOT IN (
    SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
  );

DELETE FROM storage_cards
WHERE owner_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM gear_loans
WHERE borrower_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM notifications
WHERE recipient_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
)
OR actor_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM note_comment_likes
WHERE member_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM note_comments
WHERE author_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM note_likes
WHERE member_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM note_bookmarks
WHERE member_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM note_subscriptions
WHERE member_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM notes
WHERE author_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM uploads
WHERE member_id NOT IN (
  SELECT id FROM members WHERE name IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣')
);

DELETE FROM members
WHERE name NOT IN ('小六子', '白浩东', '梁展玮', '刘漪瀛', '张子宣');
