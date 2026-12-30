ALTER TABLE profiles ADD COLUMN avatar INTEGER NOT NULL DEFAULT 0;
--> statement-breakpoint
CREATE TABLE follows(subscriber TEXT NOT NULL,author TEXT NOT NULL REFERENCES profiles(pid),since INTEGER NOT NULL,PRIMARY KEY(subscriber,author));
--> statement-breakpoint
CREATE INDEX audience ON follows(author);
--> statement-breakpoint
CREATE TABLE receipts(subscriber TEXT PRIMARY KEY,seen INTEGER NOT NULL);
--> statement-breakpoint
CREATE INDEX discussion_owner ON comments(theme,device,stamp);
--> statement-breakpoint
CREATE INDEX author_themes ON themes(owner,created);
