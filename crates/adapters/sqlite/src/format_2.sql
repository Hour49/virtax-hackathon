-- What format 2 adds to format 1. A new file gets both, and a file in format 1 gets this when it is opened.
CREATE TABLE shared_wishes (
    place INTEGER PRIMARY KEY,
    family TEXT NOT NULL UNIQUE,
    rest TEXT NOT NULL
) STRICT;
PRAGMA user_version = 2;
