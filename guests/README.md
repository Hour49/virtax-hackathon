# The apps that run inside

A guest is an app that runs in a machine of virtax. People change these apps with their wishes. An app here has no database of its own: it asks our server for each piece of data.

| Folder | What it is |
|---|---|
| [class-app](class-app/README.md) | A small school app for pupils, teachers and parents, release 1. Most runs use it |
| [class-app-v2](class-app-v2/README.md) | Its release 2: the update that the wishes have to survive. [What it changes](class-app-v2/CHANGES.md) |
| [team-app](team-app/README.md) | Tidewater, a workspace for teams: our second app. It comes as [a package](../docs/specs/10-app-packages.md) with its own rules |
| [team-app-v2](team-app-v2/README.md) | Its release 2 |
| [hostile](hostile/full/README.md) | The school app with a page that attacks us, for the tests only. A [smaller one](hostile/minimal/README.md) is for golden path 3 |

All of them are PHP without a framework. The people and the data in them are invented. Each app has a `test` that needs Docker, for example `guests/class-app/test`.

**Next:** [what a wish may ask the server for](../contracts/class-app-v1/README.md), [how the releases are packed](../releases/README.md), or [what hostile code tried](../evidence/attacks/README.md).
