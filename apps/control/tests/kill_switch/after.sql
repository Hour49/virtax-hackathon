-- Holds the step that lets the saves in, once release 2 is live, while somebody else has the lock 8800001. Before the
-- switch the gate opens and closes as always.
-- Everything here goes through two shells: no double quotes, dollar signs, backticks or backslashes.
CREATE FUNCTION kill_holds() RETURNS trigger LANGUAGE plpgsql AS '
BEGIN
    IF NEW.open AND (SELECT release FROM release) = ''release-2'' THEN
        PERFORM pg_advisory_xact_lock(8800001);
    END IF;
    RETURN NEW;
END';
CREATE TRIGGER kill_holds BEFORE UPDATE ON gate FOR EACH ROW EXECUTE FUNCTION kill_holds();
