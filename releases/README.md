# The releases of the school app

What an update needs to know. The code of the app itself is in [guests](../guests/README.md).

| Here | What it is |
|---|---|
| [release-1](release-1), [release-2](release-2) | One folder for each release. `release.json` has its hashes, its database change and what it renames. `checks` has the tests of the app's owner |
| [release-1.facts.json](release-1.facts.json), [release-2.facts.json](release-2.facts.json) | What the owner says about each release: its pages, and the ways through the app that an update clicks to compare old and new |
| [make](make) | Fills in what follows from other files. `releases/make --check` changes nothing, and fails if something is old |
| [test](test) | Runs the owner's tests of both releases on the real app. It needs Docker |

**Only a person may confirm a rename,** in `reviewed_by`: a wrong pair would send the test of a wish to the wrong field.

**Next:** [the format](../contracts/release/README.md), or [what an update does with it](../docs/specs/05-update-tester.md).
