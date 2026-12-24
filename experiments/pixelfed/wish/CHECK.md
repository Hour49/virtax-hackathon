# What the bakery wish means, and how it is checked

"Turn my profile into a shop window for my bakery, with pickup times."

The meaning and the checks were written before any code for the wish (commit bfde490). Since then the checks only got the
addresses of more servers. What came out is in [README.md](README.md).

## What it means

1. On their own profile, the baker finds a button or link to edit the pickup times. Its name says so, for example
   "Edit pickup times".
2. Every day of the week has two fields, labelled with the day, for example "Saturday from" and "Saturday to". The baker
   fills in the days they want, leaves the others empty and presses "Save". The times are still there after a reload.
3. Anyone who opens the baker's profile, logged in or not, sees the photos in a grid and, without a click, a panel
   that says "Pickup" with each chosen day and its times. A day without times is not shown as open.
4. When the baker changes the times, visitors see the new ones. Visitors can't change them.
5. There are no orders, payments or messages to customers.
6. For everyone else nothing changes: no other profile says anything about pickup, not even to its own owner, and the
   home feed works as before. The baker keeps their photos, name, text and followers.

## The checks

They use a real browser, look only at what a person sees and does, and are the same for every release. Start the servers
in `../base` first, then:

```bash
npm ci && npx playwright install chromium
npx playwright test bakery untouched   # the wish, and what it must not touch
npx playwright test selftest           # is the wish check itself any good?
```

`--project` picks one server of [../base](../base/README.md): `old-or-updated` (port 8091), `new` (8092), `bakery` (8093, also for
`bakery-updated`), `rebuilt` (8094) or `merged` (8095).

This is what the unmodified releases give:

| Check | v0.15.2 | v0.16.0-beta1 | v0.15.2 after the update |
|---|---|---|---|
| `bakery`: the wish | Fails: "THE WISH IS MISSING: the baker finds nothing on their own profile to edit pickup times" | Same | Same |
| `untouched`: home feed, another profile, the bakery's posts and followers | Passes | Passes | Passes |

- **`bakery` fails only because of the wish.** Before that point, the baker and a visitor have logged in, someone without an
  account has opened the profile, and all three have seen the photos.
- **It can also pass.** `selftest` lays a pretend panel over the real pages, in the browser only. The check passes with it, and
  names each of seven faults, such as times that are lost after a reload or that only people with an account can see.
- **Days and times are random,** so a page that only prints the expected words fails.
- **Not covered:** someone who changes the times by talking to the server directly, without the page. The PHP tests in
  both patches cover that.

The new release already does a small part: the owner can write a line such as "Pickup: Sat 8:00 to 12:00" under Edit
profile, Links. Visitors see it only after a click on "More info", and it is plain text, not days and times.
