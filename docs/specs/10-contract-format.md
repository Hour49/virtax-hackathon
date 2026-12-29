# The data contract of an app package

**In use since 28 December 2026.** Why it is like this is in [10-app-packages.md](10-app-packages.md). The first app that uses it is `guests/team-app`.

A contract is one JSON file, written by the app's owner. A release names it by its SHA-256. It has no SQL and no code. `control` doesn't start with a contract that breaks a rule on this page. An unknown field, and an operation without `who`, is such a break.

```json
{
  "version": 1,
  "app": "team-app",
  "contract": 1,
  "scope": {"table": "members", "person": "person", "group": "team", "role": "role"},
  "me": {"person": ["name", "title"], "group": ["name", "purpose"]},
  "tables": {
    "people": {"id": "word", "fields": {"name": {"type": "text", "min": 1, "max": 80}, "title": {"type": "text", "min": 1, "max": 80}}},
    "teams": {"id": "word", "fields": {"name": {"type": "text", "min": 1, "max": 80}, "purpose": {"type": "text", "min": 1, "max": 400}}},
    "members": {"id": "number", "unique": [["team", "person"]], "fields": {
      "team": {"type": "ref", "to": "teams"},
      "person": {"type": "ref", "to": "people"},
      "role": {"type": "one_of", "values": ["admin", "member", "guest"]}
    }},
    "tasks": {"id": "number", "fields": {
      "team": {"type": "ref", "to": "teams"},
      "project": {"type": "ref", "to": "projects"},
      "title": {"type": "text", "min": 1, "max": 200},
      "state": {"type": "one_of", "values": ["todo", "doing", "review", "done"]},
      "assignee": {"type": "ref", "to": "people", "optional": true},
      "due": {"type": "day", "optional": true},
      "created_by": {"type": "ref", "to": "people"},
      "created_at": {"type": "time"}
    }}
  },
  "reads": {
    "people.list": {"from": "members", "show": ["team", "person", "role"], "with": {"person": ["name", "title"]},
                    "who": {"group": "row.team", "roles": ["admin", "member", "guest"]}, "filters": ["team"], "order": ["id"], "too_long": "refuse"},
    "tasks.list": {"from": "tasks", "show": ["team", "project", "title", "state", "assignee", "due", "created_by", "created_at"],
                   "who": {"group": "row.team", "roles": ["admin", "member", "guest"]},
                   "filters": ["id", "team", "project", "assignee"], "order": ["due", "id"], "too_long": "newest"}
  },
  "writes": {
    "tasks.create": {"insert": "tasks", "input": ["project", "title", "assignee", "due"],
      "who": {"group": "input.project.team", "roles": ["admin", "member"]},
      "must": [{"member": "input.assignee", "of": "input.project.team", "roles": ["admin", "member"]}],
      "set": {"team": "input.project.team", "state": {"is": "todo"}, "created_by": "person", "created_at": "now"},
      "also": {"insert": "activity", "set": {"team": "row.team", "task": "row.id", "person": "person", "what": {"is": "created"}, "at": "now"}}},
    "tasks.move": {"update": "tasks", "input": ["state"], "saw": "state",
      "who": {"group": "row.team", "roles": ["admin", "member"]},
      "set": {}}
  }
}
```

(`projects` and `activity` are left out here, so this example alone would be refused.)

## Requests and answers

| Request | Answer |
|---|---|
| `GET /v1/tasks.list?project=3` | 200, `{"items": [...]}`. Each item has `id` and the fields in `show` |
| `POST /v1/tasks.create`, the body is a JSON object with exactly the fields in `input` | 201, the new row with all its fields |
| `POST /v1/tasks.move`, the body `{"id": 7, "from": "todo", "state": "doing"}` | 200, the row with all its fields |
| `GET /v1/me.get` | 200, `{"person": {"id", ...}, "now", "groups": [{"id", ..., "role"}]}`, with the fields in `me` |
| `GET`, `PUT`, `DELETE /v1/extras/{family}/{key}` | As in the class app |

- The number in the address is `contract`. `me.get` and the small records are there for every app and can't be written into a contract.
- The headers, the pass and the limits are those of the class app. **Every refusal is the same 403** `{"error":"refused"}`.
- **One answer is different:** 409 `{"error":"changed"}`, only for an `update` with `saw`. It comes after the right, so only somebody who may change this row learns that somebody else did.
- **An optional field has to be in the body too,** as `null`.

## Tables

- Names: `[a-z][a-z_]{0,39}`. At most 30 tables with 40 fields each, and 80 operations.
- `people` has to be there with `"id": "word"` and a field `name`.
- `id` is a field that everybody has and nobody lists. `"number"`: we count, and the app can't choose. `"word"`, such as `team-north`: such rows come only from the data of the package, and no operation creates one.
- **Types:** `text` (`min`, `max` in bytes, `max` at most 16,384), `whole` (`min`, `max`), `yes_no`, `day` (`2026-12-23`), `time` (`2026-12-23T12:00:00Z`), `one_of` (`values`), `ref` (`to`). `"optional": true` allows `null`.
- The texts of one row have at most 72 KiB together.
- **One group for each row:** at most one field of a table leads to the groups, and the table of the groups has none.
- `unique`: fields of which each combination may be there once. A save that breaks it is refused, and no `update` changes such a field.

## Rights: `who`

| Rule | Allowed is |
|---|---|
| `{"group": "row.team", "roles": ["admin"]}` | Whoever has one of these roles in this group. `scope` says which table knows that |
| `{"person": ["author"]}` | Whoever stands in one of these fields of the row. In an `insert`, the fields have to be set to `person`, and the table has no group: so everybody can make rows of their own |

`"who"` can also be a list: then one of them is enough. In a read it decides about each row, and a row that doesn't fit is left out as if it weren't there. In a save it comes before the record of repeated saves.

- **An `update` doesn't change a field that gives the right to it.** Otherwise the same save again would be refused after the first one counted.
- **Nobody changes their own role.** An update of the role in the table of `scope` needs the right of a group, and `{"not_me": "row.<the person>"}` in `must`.

## Saves

- **Values** in `set`: `person`, `now`, `{"is": <a fixed value>}`, `input.<field>`, `row.<field>` (the row as it is before an `update`, or the new one in `also`), and **one step along a `ref`** of the input: `input.project.team`. So a new row gets its team from its project, and the version can't choose it.
- **A row never changes its group.** The group of a new row is the one of the right that was checked. If a `ref` of the input leads to a row that has a group, the new row gets that one's. A contract that says otherwise is refused, and so is one where two fields of the input lead into groups.
- **`insert`:** `input` and `set` together have every field of the table once. What is in `input` is written as it is.
- **`update`:** the body has `id` too. `input` and `set` are the fields that change. With `saw`, the body has `from`, and the save is answered with 409 if this field has another value by now.
- **`must`:** `{"member": <value>, "of": <group>, "roles": [...]}` (`null` is fine if the field is optional), `{"not_me": <value>}`, `{"later": [<value>, <value>]}`. They come after the record of repeated saves, and after the look at `saw`. `null` is fine in all three.
- **`also`:** one more new row in the same transaction. It has a field set to `person` and one set to `now` too: one person makes at most 500 such rows in 24 hours in one table, with 72 KiB of text, and the whole save is refused after that.
- **The answer of a save has every field of the row,** also one that no list shows. So whoever may save a row may see all of it.
- A table with an `insert` needs a field that is set to `person` and one that is set to `now`: `insert` counts what a person has made in 24 hours by them, 50 rows and 72 KiB of text for each table.
- There is no delete.

## Lists

`filters` are fields that have to be equal, all optional. `order` is a list of fields that ends with `id`; `null` comes last. `with` adds fields of the row that a `ref` names, as `"person": {"id": ..., "name": ...}`. `too_long` says what happens above 1,000 rows (or `newest_rows`, if that is lower) or 400 KiB of text: `newest` keeps the ones with the highest `id`, `refuse` refuses the list. Take `refuse` where a missing row would say something false.

## The data of the package

`{"version": 1, "now": "2026-12-23T12:00:00Z", "tables": {"people": [{"id": "person-1", "name": "..."}], "tasks": [{"id": 1, ...}]}}`. Every field is written out, optional ones as `null`. The rules on types, `ref` and `unique` hold for it too, and a row is in the same group as every row that it hangs on.

**The live database keeps the hash of the `contract.json` whose tables it has.** If no folder of the package has this file any more, `control` doesn't start: the tables would not fit, or new rights would count without a word.

## The next contract

Release 2 brings a whole new file with a higher number in `contract`, in a folder of its own with its `names.json`, `about.md` and `releases/`. It has no `data.json`: the rows are those of the first contract, after the change. The setting `package` is then a list of folders, the oldest contract first.

It says only what a machine can't guess: `"owner": {"type": "ref", "to": "people", "optional": true, "was": "assignee"}` is the field that was called `assignee`. Everything else follows from the two files:

- **The tables.** The one migration of the release is its `contract.json`. Our program makes the SQL from the two contracts: columns get their new names, and new columns and tables are added. No value changes.
- **Old versions go on in contract 1,** on the same rows, under their old names, and **with the rights of contract 2**. They get only the fields that they know. What they save leaves a new field empty (`null`).
- **The same save again** gets the same answer, also if the change came in between.
- **`control` doesn't start** if the live tables have a later contract and the live release isn't in the folder of the releases. Only a first release may be missing there: its image can come from the settings.
- **The comparison of an update** knows from `was` which fields are the same ones, so the release has no `operation_renames`.

**The release needs its facts file too** (`releases/<ID>.facts.json`, [spec 05](05-update-tester.md#what-the-owner-says-about-the-app)): the days of its people, the parts that all pages share, and the list of pages. An app with a page that links on without an end, such as a calendar, names it there as `endless_pages`. Otherwise nobody can say that every page was seen, and a wish that made it through its tests can still end as "we don't know".

**The owner's checks of a new release need texts of their own.** An old version is tested with the checks of both releases in the same data. If both add a row with the same name, the second check finds two of them, and then no old version counts as safe.

`control` doesn't start with a contract that doesn't follow the one before it:

- Every table, field, read and save is still there, with the same types, the same `unique` and the same `scope`. A read shows at least what it showed and has all its filters. If it could not be cut before (`refuse`), it can't be cut now.
- A new field in a table that was there is optional. A name from before has no other meaning, and only one field has it in `was`.
- A new field in `input` is only possible in an `insert`, and only if the field is new to the table. In an `update`, an old version would empty it without knowing.

**Not possible yet:** a third release that keeps contract 2 and gives a label another name (its names are held against those of contract 1), another name for an operation or a table, and a value for a new field that isn't optional. Taking something away or changing a type is not planned.
