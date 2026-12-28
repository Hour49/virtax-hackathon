# Three wishes for Tidewater

Each folder has the wish and who makes it (`wish.json`), a check in the form of [contracts/check](../../../contracts/check/README.md), and a change in the form of [contracts/change](../../../contracts/change/README.md). **We wrote all three by hand, as a target and for tests.** They are no answers of the AI.

| Folder | Who | What it shows |
|---|---|---|
| `busy-people` | Gustav, admin | Counts over the data that everybody shares: open and late tasks of each person |
| `paste-a-list` | Emeka, member | Saves many shared rows at once, with the rights of a member. A guest doesn't get the form |
| `waiting-for` | Ravi, guest | Keeps small records that only he sees, and has a page of its own |

Each check fails on the app as it is, and passes with its change. The three checks of release 1 pass on every changed copy. To try it, copy the app, then:

    cargo build -p yours-wishes --example apply_change
    cargo build -p yours-checks --example play_package
    apply_change guests/team-app/wishes/busy-people/change.txt COPY
    play_package 127.0.0.1:8080 guests/team-app/package guests/team-app/wishes/busy-people/check.json

`waiting-for` needs `FAMILY=d4b1` in front of the last one: its change keeps its records under this ID.
