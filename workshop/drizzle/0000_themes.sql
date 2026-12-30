CREATE TABLE themes(id TEXT PRIMARY KEY, title TEXT NOT NULL, author TEXT NOT NULL, owner TEXT NOT NULL, look TEXT NOT NULL, created INTEGER NOT NULL);
--> statement-breakpoint
CREATE INDEX themes_recent ON themes(created DESC);
--> statement-breakpoint
CREATE INDEX themes_owner ON themes(owner, created);
