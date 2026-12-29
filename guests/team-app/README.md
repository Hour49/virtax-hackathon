# Tidewater, a workspace for teams

The second app for Wishtree, bigger than the class app and about something else: 60 invented people in four teams prepare a festival at a harbour. Five of them are in two teams. There are 13 projects, 84 tasks on boards, comments, a calendar and a list of what happened.

**State, 28 December 2026.** The app runs on Wishtree from its package ([spec 10](../../docs/specs/10-contract-format.md)), with the real data service and Postgres, in containers and on virtax. It had two runs on virtax: the first one failed at the first page, by a mistake of ours, and the second one passed, with one wish ([both runs](../../evidence/team-app-wishes/README.md#on-virtax)). An update of it has passed in containers only ([the runs](../../evidence/team-app-update/README.md)). By itself it runs with its own stand-in for the data service.

PHP on the server, HTML and CSS. No framework, scripts, database, sessions or clock.

```sh
guests/team-app/test           # the tests, in containers
guests/team-app/test --serve   # to click through it: choose a person on /__dev
```

## What is where

| Place | What it is |
|---|---|
| `package/contract.json` | The tables, the reads and writes, and who may do what |
| `package/data.json` | The invented people and their work. `stub/make_data.py` makes it |
| `package/names.json`, `package/about.md` | The names the app keeps, and what the AI is told about it |
| `package/releases/release-1/checks` | The owner's checks |
| `pages`, `lib`, `public`, `config`, `Dockerfile` | The app. Only this goes into the image |
| `stub` | The stand-in: it runs any contract in the format of spec 10, in memory. `contract.py` names no table of this app |
| `tests` | `test_*.py` need nothing but Python. `journeys.py` uses the running app over HTTP |

## How it behaves

- **Everybody sees only their own teams.** The data service decides that, and not the app. The app hides buttons that somebody can't use, and that is only a courtesy.
- **Nobody overwrites what they haven't seen.** Moving a task, giving it to somebody and changing a role each send the value that was on the page. If somebody else was faster, the page says so and shows how it is now.
- **A failure never looks like an empty list.** A wrong, missing or refused answer gives an error page.
- **No transitions between pages.** Until 28 December 2026 a moved card glided into its new column. Wishtree shows the app in a frame, and there `@view-transition` ended the tab in Chromium 159 at the first click on the board (`evidence/browser/team-app-framed.js`). 156 and 160 were fine.

A new page is a file in `pages/`. `package/about.md` says how.

## Not done

- [Release 2](../team-app-v2/README.md) (a renamed field and a new page) has not run on virtax. The update to it passed in containers only.
- Nothing can be deleted, and a person can't be added: the contract format has no operation for that.
- Lists hold at most 1,000 rows, and the activity 200.
