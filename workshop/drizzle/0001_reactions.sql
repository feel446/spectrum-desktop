CREATE TABLE reactions(theme TEXT NOT NULL REFERENCES themes(id) ON DELETE CASCADE,device TEXT NOT NULL,kind TEXT NOT NULL CHECK(kind IN ('like','favorite')),PRIMARY KEY(theme,kind,device));
--> statement-breakpoint
INSERT INTO themes(id,title,author,owner,look,created) VALUES
('00000000-0000-4000-8000-000000000003','Тихая бухта','Спектр','builtin','{"theme":3,"effects":["rain"],"pointer_motion":true,"animate_desktop":true,"animate_bar":true}',3),
('00000000-0000-4000-8000-000000000004','Звёздная ночь','Спектр','builtin','{"theme":4,"effects":["stars"],"pointer_motion":true,"animate_desktop":true,"animate_bar":true}',4),
('00000000-0000-4000-8000-000000000000','Северное сияние','Спектр','builtin','{"theme":0,"effects":["snow"],"pointer_motion":true,"animate_desktop":true,"animate_bar":true}',0);
