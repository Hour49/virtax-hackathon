-- The database changes from release 1 to release 2. `migrate` runs this file in one transaction, when a
-- release names its SHA-256. The rules are in guests/class-app-v2/CONTRACT.md.
--
-- Nothing is computed here, so every value stays as it is.

ALTER TABLE assignments RENAME COLUMN deadline TO due_at;

-- What is there already was sent without a promise, so it stays visible.
ALTER TABLE messages ADD COLUMN teacher_only boolean NOT NULL DEFAULT false;
-- From now on each message has to say it. A save that forgets it must fail, and not show the message.
ALTER TABLE messages ALTER COLUMN teacher_only DROP DEFAULT;
-- Only a pupil can ask for it, about themself.
ALTER TABLE messages ADD CONSTRAINT teacher_only_is_from_the_pupil
    CHECK (NOT teacher_only OR "from" = about_pupil);
