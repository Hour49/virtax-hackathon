# Known issues and limits

State them plainly. The README and the video script are written from this file.

- Nothing is built or measured yet. The numbers in SPEC.md are targets.
- A wish check can be satisfied by a page that simply prints the expected text. Reading the check and the four-way
  comparison lower this risk and do not remove it.
- Checks see pages built on the server. Wishes that need scripts in the browser are not supported at first.
- A hostile page can misuse saves its user is allowed to make, and can show a fake login form inside its frame.
- Without Chrome 152 or later, a link opened in a new tab can carry data out of a hostile page.
- Approved shared code that hides well could still show one person's data to another.
- Our crash tests cover a crash of our controller, not a power cut.

## Declare in the submission

- CLAUDE.md and the files in docs/ were adapted from a set of working rules written before the event. No code was
  brought in.
