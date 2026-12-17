ALTER TABLE members ADD COLUMN extra_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE notes ADD COLUMN extra_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE activities ADD COLUMN extra_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE station_gear ADD COLUMN extra_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE gear_loans ADD COLUMN extra_json TEXT NOT NULL DEFAULT '{}';

CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
  note_id UNINDEXED,
  title,
  content,
  author_name,
  tokenize = 'trigram'
);

INSERT INTO notes_fts (note_id, title, content, author_name)
SELECT n.id, n.title, n.content, COALESCE(m.name, '')
FROM notes n
LEFT JOIN members m ON m.id = n.author_id;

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

CREATE TRIGGER IF NOT EXISTS notes_fts_ad AFTER DELETE ON notes BEGIN
  DELETE FROM notes_fts WHERE note_id = old.id;
END;
