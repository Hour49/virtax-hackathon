> Instructions for the AI that wrote the code, as it got them on 24 December 2026. Only the names of local folders are replaced,
> by words in square brackets. The `worker` skill holds general rules: do this task and nothing else, leave the files of others
> alone, and report what was run.

# rebuild-1: go

You may build, start containers and run tests now (steps 4 to 6 of rebuild-1.md). The timed measurements moved to later, so you don't have to wait for them.
- Commit the written code first, before the first build.
- Another agent builds a one-machine Pixelfed image at the same time. Use only your own server `rebuilt` (port 8094) and your own volumes and image tags. Never stop or prune containers, images, volumes or the build cache that aren't yours.
- At the end leave `rebuilt` seeded, without pickup times, and stopped. Report in [notes]/reports/rebuild-1.md. Then I run the check.
- The closed list in rebuild-1.md still applies. Your shell starts in [folder of the first wish], which is on that list: go to your own worktree first in every command.
