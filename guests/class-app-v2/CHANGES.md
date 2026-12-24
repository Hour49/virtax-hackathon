# Classroom, release 2

- An assignment now puts its instructions beside the due time and hand-in status.
  On a phone, everything fits in one column. The hand-in form stays below.
- “Deadline” is now “Due date and time”. All times are still shown in UTC.
- Pupils can mark a message “Only for the teacher”. Only the pupil who sent it
  and the receiving teacher can read it. Parents cannot read it, even in an older
  version of Classroom. Ordinary messages are still shared as before.
- New: “Upcoming work” puts future assignments in due order, helping families
  plan ahead. Earlier assignments remain in “Assignments”.

Work already handed in and existing messages stay available to their permitted
readers. Parents can read but cannot send messages. Late work is still accepted.

## Names that changed

- Field label and displayed due-time label: **Deadline → Due date and time**,
  on New assignment, Assignments, the assignment page and Submissions. The name
  now says explicitly that a time is required.
- No existing link names, headings or button names were renamed. Assignment
  titles, “Instructions”, “Hand in work”, “Work from …”, “View hand-ins”, “Work”,
  “Hand in”, “New message”, “Message” and “Send message” remain the same.
- Added names: **Upcoming work** (menu and heading), **View all assignments**
  (link), **No upcoming work** (empty-state heading), **Due date and time**
  (assignment summary heading), and **Only for the teacher** (checkbox label).

The privacy explanation and passed-due-time notice now reflect these changes.

## Corrected release 1 carried over

- Parents now see a separate “Work from …” section and hand-in status for each
  child in the assignment's class, including children who have not handed in.
- Pupils see a reminder that ordinary messages are visible to their parents;
  the “Only for the teacher” choice keeps its v2 privacy rules.
- Maximum-length multiline answers save correctly. A broken added page is
  unavailable at its own route, while other pages remain usable.

These corrections do not rename existing controls or headings. The generic
“Your child has not handed in this assignment yet” notice is replaced by each
child's named section and existing “Not handed in” status.

## Review corrections

- A broken assignment, message or upcoming-work helper now makes only its
  dependent page unavailable. Other pages stay usable and health reports failure.
- The parent Home card says “Your child's shared messages”, matching its count.
- HTML text now separates neighboring menu links with whitespace. Visible labels
  and layout stay the same.
