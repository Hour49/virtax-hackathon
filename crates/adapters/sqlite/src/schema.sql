-- Format 1 of the ledger. It never changes: `format_2.sql` holds what came after it.
-- `place` is the order in which rows were added. `rest` holds the fields without a column, as JSON.
CREATE TABLE machines (
    place INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    state TEXT NOT NULL,
    operation TEXT NOT NULL,
    rest TEXT NOT NULL
) STRICT;
CREATE TABLE bases (
    place INTEGER PRIMARY KEY,
    release TEXT NOT NULL UNIQUE,
    point TEXT NOT NULL,
    rest TEXT NOT NULL
) STRICT;
CREATE TABLE versions (
    place INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    state TEXT NOT NULL,
    sharing TEXT NOT NULL,
    rest TEXT NOT NULL
) STRICT;
CREATE TABLE approvals (
    place INTEGER PRIMARY KEY,
    build TEXT NOT NULL UNIQUE,
    "by" TEXT NOT NULL,
    at INTEGER NOT NULL,
    taken_back INTEGER,
    rest TEXT NOT NULL
) STRICT;
CREATE TABLE updates (
    place INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    state TEXT NOT NULL,
    rest TEXT NOT NULL
) STRICT;
CREATE TABLE operations (
    place INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL,
    state TEXT NOT NULL,
    rest TEXT NOT NULL
) STRICT;
PRAGMA user_version = 1;
