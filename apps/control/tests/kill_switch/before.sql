-- Holds the switch in its one transaction, before the commit, while somebody else has the lock 8800001.
-- Everything here goes through two shells: no double quotes, dollar signs, backticks or backslashes.
CREATE FUNCTION kill_holds() RETURNS trigger LANGUAGE plpgsql AS '
BEGIN
    PERFORM pg_advisory_xact_lock(8800001);
    RETURN NEW;
END';
CREATE TRIGGER kill_holds BEFORE UPDATE ON release FOR EACH ROW EXECUTE FUNCTION kill_holds();
