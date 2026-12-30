ALTER TABLE themes ADD COLUMN downloads INTEGER NOT NULL DEFAULT 0;
--> statement-breakpoint
CREATE TABLE profiles(device TEXT PRIMARY KEY, pid TEXT UNIQUE NOT NULL DEFAULT (lower(hex(randomblob(16)))), nick TEXT NOT NULL);
--> statement-breakpoint
INSERT INTO profiles(device,nick) SELECT owner,author FROM themes GROUP BY owner HAVING MAX(created)>=0;
--> statement-breakpoint
CREATE TRIGGER make_profile AFTER INSERT ON themes BEGIN INSERT OR IGNORE INTO profiles(device,nick) VALUES(new.owner,new.author); END;
--> statement-breakpoint
CREATE TABLE comments(id TEXT PRIMARY KEY, theme TEXT NOT NULL REFERENCES themes(id) ON DELETE CASCADE, device TEXT NOT NULL REFERENCES profiles(device), body TEXT NOT NULL, stamp INTEGER NOT NULL);
--> statement-breakpoint
CREATE INDEX discussion ON comments(theme,stamp DESC);
--> statement-breakpoint
CREATE INDEX posted ON comments(device,stamp);
