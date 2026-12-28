# 03. Router and our own pages

**Job:** bring each person to their version, and protect their browser.
**Code:** `apps/control` (routes), `crates/core` (choice of version). **Needs:** 01, 02.

## Four kinds of address

| Address | Shows | Runs code from |
|---|---|---|
| `app.<host>` | Sign-in, and one frame with the person's version | Us only |
| `try.<host>` | The same for a trial, with a bar that leads to "yes" or "no" on `manage` | Us only |
| `<random>.<host>` | One session's view of one version, inside that frame | **A version, so possibly hostile** |
| `manage.<host>` | Wishes, approvals, the live map. It can never be shown in a frame | Us only |

- **Every new version, epoch or trial gets a new random address.** Anything a hostile page stored in the browser stays behind on the old one.
- The random address belongs to one session, person, version and epoch. For a trial, it also ends when the trial ends.
- Our page opens the frame with a one-time code. The router changes it into a cookie for that address only.
- Every change on `manage` needs a one-time token, and must come from a page of `manage` itself.

**Whoever mounts `control` may hand over one sentence** (`mount_with`), such as "Demo without virtax: containers stand in for its machines." It stands on top of every page of ours on `app`, `try` and `manage`, also before the sign-in and when something failed. It is text, so it is escaped. It never stands in the frame: neither in the app nor in what we say there in its place. Both our profiles hand over none, and then the pages are as before. "The app is starting" comes before `mount`, so it doesn't have the sentence.

We need a wildcard name and certificate for this. On a development machine, `*.v.localhost` works.

**The name without a label** (`localhost:8080` say) is what everybody types first. `GET /` there answers with a short page of ours: the name with "Apps that become yours", one sentence ("A school app that everybody can change for themselves: write a wish, try what comes out, and keep it if you like it."), and one link, "Open Wishtree", to `app`. Its title is "Welcome · Wishtree". The link comes from the settings and never from the request. The page knows nobody, sets no cookie, has no form, and there is nothing else at this name: every other path and every form gets a 404. While the program starts, it says so like all our addresses. The shell hands this name to the site of `app`. Every other host, also `127.0.0.1`, still gets an empty 404.

**The start says what to open.** `control` prints `ready public=... data=...` for scripts, and then a line for people: `Open http://app.localhost:8080/ in a browser.` If one of its two addresses can't be used, it ends with code 1 before anything is made. It names the address and the setting, and for a port that is taken it says what to do: "127.0.0.1:8080 is taken. Stop the program that uses it, or change public_address in <the profile>."

**The sign-in page** has the people in groups: "Pupils", "Teachers" and "Parents", each a `fieldset` with its people in the order of the settings. A group without people is left out. The role stands in the heading and no longer behind each name. Above them stands: "This is a school app to try out. All people in it are invented, so there is no password. Everybody can choose the same person as you. Choose anybody, for example Ana Mără." The example is the first person on the page. Nothing says "not signed in yet": the page also comes after "Sign out".

**The name is Wishtree,** with "Apps that become yours" beside it (the owner's choice, 24 December). Both stand above the heading of the sign-in page and of "The app is starting". The title of each page of ours ends in " · Wishtree", such as "Your app · Wishtree". What we say in the frame, in place of the app, has no name of ours: it is the app's place.

**Each button says who somebody is,** so that a stranger knows whom to choose. Under the name stand, in this order:

| Words | When | Known from |
|---|---|---|
| "Class 7a", "Teaches 7a and 7b", "Children: Ana Mără, Lina Mără" ("Child:" for one) | Always. A pupil has a class, a teacher the classes they teach, a parent their children, in the order of the school | The invented school, with the list of people (`TestPerson::about`) |
| "Uses their own version" | Their row has a version of a wish | The live database, now |
| "Is trying a new version" | Their row has a trial that still runs | The same |

- **It never says what a wish is about.** Everybody can open this page, and a wish can name somebody.
- **It asks the database once for everybody** (`LiveStore::everyone`), and never the ledger or a machine. For somebody who is signed in it asks nothing more than before.
- **Without an answer within 1 second (starting value), or after an error, the page comes without the last two,** says "We can't say right now who has a version of their own.", and everybody can sign in. The reason goes into the log. Silence would mean that nobody has one.

**"The app is starting"** stands at all our addresses until `control` is ready. With virtax, it has a list of what the start does, and marks what is over, what runs now and what comes later:

| Step (`StartStep`) | Begins when `control` | Later | Now | Over |
|---|---|---|---|---|
| `Virtax` | connects to virtax | Connect to virtax | Connecting to virtax | Connected to virtax |
| `Database` | connects to the live database | Open the database | Opening the database | The database is open |
| `Unfinished` | ends what an earlier run left in the middle | Look for work that was cut off | Looking for work that was cut off | Looked for work that was cut off |
| `School` | makes the test school of the live release | Only the first time: make a test school | Making a test school | The test school is ready |
| `App` | makes the base of the live release | Only the first time: prepare the school app | Preparing the school app: virtax writes its first disk | The school app is ready |

- **These five are all that `control` knows.** `wiring` says when one begins (`StartSteps::begins`), and that ends the one before. A step that comes again changes nothing: after a way back, the database is opened twice.
- `School` and `App` begin only if the live release has no base. A later start is over before them, so their lines say "Only the first time".
- **No time, no percentage and no bar.** virtax doesn't say how far a disk is, so every number would be invented.
- The list looks like the steps of a wish: `ol.steps`, with `aria-current="step"` on the present one and a sign on each, so that nobody needs the colours.
- Before the first step, and always with the `offline` profile, the page has no list. That start takes no time.
- The page looks again every 5 seconds, as before, and nobody has to be signed in for it.

## Which machine answers?

A pure function decides from the person's current version:

| The person | Goes to |
|---|---|
| Has no version | Main app |
| Uses a shared version | Its shared VM |
| Uses a personal version, or a version not approved for sharing | Their private fork |
| Is trying a new version | A trial fork, on `try.<host>`, until they answer yes or no |
| Has a version that cannot start | Main app, with a small notice from us |
| Uses or tries somebody else's change, and an owner has taken it back ([13](13-shared-branch.md)) | Main app, with "This change was taken back, so this is the normal app." and a link to choose another one. On `try`, a page of ours that says so |
| Was brought to the main app by the update that made this release live, and has chosen nothing since | Main app, with a notice that says why, see below |

### Our bar

Our page around the app has one bar. It says whose version stands below it, and it is the only place where that can be believed.

- **First comes the label:** "Your version: " and the words of the wish, or "The normal app". What it says belongs to what the frame shows, so `/normal`, and the main app in place of a version that cannot start, are "The normal app".
- **For somebody else's change it is "Mira's change: "** and the words. The name comes from our list of people (`View::made_by`), and never from the app.
- **The words are the wish of the ledger** (`View::words`, from the same look that chooses the machine). An app can write anything into its own page and nothing into our bar.
- **They are one short line:** every line end, tab and control character becomes a space, several spaces become one, and the marks that turn the direction of a text are left out. Over 60 characters (starting value), the first 60 stay, with "…" after them. Then they are escaped, and stand in a `<bdi>`. If nothing is left, the label is "Your version".
- **Whoever has never made a wish gets the button "Make a wish",** to `/` on `manage`, in the colour of our main buttons. It takes the place of the link "My wishes". It is there only if the ledger says that they have no wish, an AI is set up, and they use the normal app or a version of their own. If we can't know one of these, the link "My wishes" stands there as before.
- Then come the links "The normal app", "Try your new version", "My wishes" and "Open again", the name of the person, and "Sign out".
- **On a phone, the bar is one line too** (at most 56 px at 390 and at 360 px of width). The label gives way with "…", "Make a wish" stays, and everything else is behind one button, "More". It works with the keyboard, Escape closes it, and nothing in it needs a script (the attribute `popover` does that). In a browser that doesn't know `popover`, everything is shown, and the bar may be higher.

`npm run bar` in `evidence/browser` measures it in Chromium and Firefox.

### What a person hears after an update

An update changes the app of everybody at one moment. Each person hears in one plain sentence what it did with **their** app.

| What happened | The sentence | Known from |
|---|---|---|
| `VersionCameAlong` | "The app was updated, and your version came along." | Their row has the new build that this update made of their version |
| `OldVersionStays(why)` | "The app was updated. You keep your old version for now, because ..." | Their row still has the version from before |
| `VersionLeftBehind(why)` | "The app was updated, and your version could not come along, because ... This is the normal app. Your wish and everything you saved are kept." | They used a version, and their row says main app |
| `AppUpdated` | "The app was updated." | They used no version, or we know no more than that |

| Why | They keep the old one, because | It could not come along, because | In the ledger |
|---|---|---|---|
| `DidNotWork` | the new one did not work in our tests. | it did not work in our tests. | The last try made nothing usable, or one of its tests failed, also if it was about somebody else's records |
| `LooksDifferent` | a page of the new one looks different. | a page of it looks different now. | No test failed, the comparison says "looks different", and the owner has not said yes |
| `BuiltOnAnother` | it is built on another version that could not come along. | the same | No try has begun |
| `NotSure` | we could not test the new one completely. | we could not test it completely. | Everything else, also a version that was in no test |

- **Where the facts come from.** `choice::after_the_update` gets the person's row in the live database, the live release, and the updates of the ledger, and nothing else. An app can't make us say any of these sentences: we never read its pages for them.
- **It has to be the work of the switch.** The update is `done`, its release is live, and the person's epoch is the one right after `used_before.last_epoch`. As soon as they choose something themselves, that is over. If their row has a version that is neither the old one nor its new build, we say nothing about it.
- **The reason only explains.** Where the person is now says the live database.
- **If nobody can know more, we say less.** The release changed, and the ledger can't be read: the open page says only "The app was updated."

**In the page that is still open.** The next click in it can't be answered any more: its address belongs to the old release. If the live release is another one than that of the view, the answer is `OurPage::AfterUpdate` with the sentence (status 409). Its heading says the same in short: "Your version came along", "You keep your old version for now", "Your version could not come along", "The app is newer now". Next to the version, the normal app of somebody (`/normal`) says only "The app was updated." In all other cases it stays `OurPage::Moved`, "This page is out of date": they moved by themselves, opened too many pages, or tried a version and the trial is over.

**In our bar.** The next time our page is opened, the sentence stands under the bar, as a `role="status"`.

- **What is good, or changes nothing for the person, is said once** (`VersionCameAlong`, `OldVersionStays`, `AppUpdated`). It counts as said when our page came with it and with the app. An error page, `/normal` and `try` don't count.
- **`VersionLeftBehind` stays until the person chooses a version,** so that nobody has to wonder where theirs is.
- **What was said is remembered in the browser,** in a cookie of ours on `app` (`__Host-told`) that lasts for a year. It says which person saw which release here last, as two hashes. So it needs no table, and after another person signs in at the same computer, they hear their own news. Whoever deletes it hears the sentence about their version once more.
- **"The app was updated." is said only in a browser in which this person has seen another release.** Somebody new has nothing to compare it with.
- There is no button to close it. It would have to load the page again, and what somebody has typed in the app would be gone.

**"Open again" is a link in our bar,** and on a phone it is behind "More". Nothing moves by itself, because somebody may be typing. Pages in the frame can't move the tab, so each of them names the link: "Press "Open again" above. On a phone it is behind "More"." The page about a version with a problem says the same of "The normal app". Our bar can't show it only when it is needed: it was made when the page was opened, and the reason comes later, in the frame.

**Typed text.** A save that comes after the switch gets the text back, as in "The gate". "Open again" opens a new page and takes that text away, so the page says first: "Copy it before you press "Open again"." What somebody is still typing stays in their page until they send it.

### What a person hears about their wish

It stands in the same line under the bar, when our page on `app` is opened. A page that is open already doesn't change. `/normal` and `try` never have it.

| When | The line | Until |
|---|---|---|
| Their row in the live database has a trial that still runs | "Your wish is ready." and the link "Try it", to `try` | They say yes or no, or the time is up |
| Their latest wish is `NotBuilt` in the ledger | "We didn't build your wish." and the link "See why", to `/` on `manage` | It was said once in this browser, remembered like the news of an update |
| The same, and the wish ended because the app can do it (`No::Already`) | "Your wish: the app can do this already." and the link "See where", to the same page | The same |

**One line at a time.** The first that fits is said:

1. "Your version could not start", or "This change was taken back": it says what stands below.
2. News of an update that this browser has not said yet.
3. "Your wish is ready.", or "You are trying a change that somebody else has made."
4. `VersionLeftBehind`, again.
5. "We didn't build your wish.", or "the app can do this already".

What was not said waits for the next time. The line has no words of the wish and no reason: whoever looks over a shoulder reads neither. If the ledger can't be read, there is no line about a wish that was not built, and it is said the next time. **Why a wish was not built stands in its operation,** which has the ID of the version. If that can't be read, or there is none, the line is "We didn't build your wish.", which is true for both.

"Their latest wish" is the family that they made last, as on the first page of `manage`: a new version that an update made of an older wish is no new wish.

### The bar of a trial

"New on the first page: "Steps"." stands in place of "Look around, then decide." if we are certain of it ([04](04-wish-builder.md), "Where the new thing is"). Otherwise the bar is as before. **The words come from the AI's check, so they are text from outside:** made one short line like the words of a wish in our bar, escaped, in a `<bdi>`, and never a link.

## A request

1. Find the session, person, version and epoch from the address and its cookie. A page that was opened outside our frame is sent back into it. If we don't know the address, or its cookie doesn't fit, everybody reads the same page of ours, "This page is not open here", so nobody learns whether there is such an address. That happens after a restart, because open pages are only in memory. If the cookie fits and the session is over, the page says "You are not signed in here any more", as on `manage`. Both name "Open again", and a form that was sent from the page itself gets its text back.
2. Read the request: 1 MB, 1,000 form fields and 10 seconds at most. Over that, nothing is saved, and the page says so. We don't have the text then. "Back" in the browser still has it in Chromium, but not in Firefox, because our pages are `no-store`. That stays: without it, "back" on a shared computer could show a page of somebody who has signed out. So the page doesn't promise the text, and says to copy it before sending again. If the gate is closed, wait (see "The gate").
3. **Now** look up the version again, get a lease on a machine, and sign the pass. Wait at most 10 seconds for the machine, then show our "starting" page. In place of a page view, it loads itself again every 5 seconds and says so. In place of a form that was sent, it never does: it holds what they typed, and a save must not be sent twice. The log says why the page came: the fleet did not answer in time, the machine is still starting, or there is no room. Each reason gets a line at once and then at most one in 10 seconds (starting value), with the number of those in between, and nothing of the request. Many requests for one sleeping fork wake it once.
4. Open a new connection to the VM and send the request. Connections are never reused, because virtax gives addresses out again.
5. Request and answer headers come from a **list of allowed ones**. Everything else is dropped.
6. Read the whole answer, 5 MB at most, before sending it on. Then give the lease back.

All limits are starting values.

A page that fails in a private fork offers "open this page in the normal app". A broken version therefore never locks anyone out. "Cannot start" in the table above is a lasting state, which only the update tester sets. A fork that does not start right now may start in a minute, so it only gets the offer. **A save that fails is never sent again by us.** We tell the person that we don't know whether it worked. The app can't say it, because its machine hears "refused" for everything. So when a page ends, the access check tells the router whether one of its saves is uncertain, and then we show our own page instead of the app's.

We write this ourselves on `axum` and `hyper`. A proxy framework brings much that we don't need and little that we do.

### When the data takes too long

In a live run on 24 December 2026, a person got "Page unavailable" because the server stood still for some seconds. Half a second later the same page worked. The app can't tell such a stall from a refusal, but we can: `control` gives up a read after 1.5 seconds and remembers it for the page ([02](02-data-service.md), "A read has 1.5 seconds").

**If a page view fails and we gave up one of its reads, we show our own page, "This is taking longer than usual"** (status 503, `OurPage::SlowData`). It loads the same address once more by itself, after 2 seconds (starting value, the header `Refresh`). If that fails in the same way, the same page comes with "Please try again", and it does not load itself.

| What the app answers | Its data was in time | We gave up a read |
|---|---|---|
| A page or a redirect (status under 400) | The app's | The app's: it could do without |
| An error page of its own, 400 to 499 | The app's | **Ours** |
| 500 and more, an answer we can't use, or none | "This page could not be shown" | **Ours** |

The second line is needed because the machine hears only "refused" when we give up a read. The class app then says that the person has no access, which is wrong.

- **Never for a save,** also not for one whose form we gave back. A save has its own pages, and we never send it again.
- **A page view can't have saved anything,** so loading it again is safe. The router opens it as one that may not write and without a form, and the data service refuses every save before the store is asked.
- **It counts only what we saw ourselves.** A version that answers with an error, or slowly, or closes its connections, gets no second try from us.
- **One repeat, and the count is in the router's memory, with the view.** It is not in the address, a cookie or the page, where the version could reset it. There is a new repeat only after the view has shown a page of the app. A redirect doesn't count as one, so a version can't get more repeats by sending the browser from address to address. During a long stall, nobody's browser asks again and again.
- **Only the page itself loads again.** A picture, a style file or a request of a script in the page gets our answer without a repeat. It uses up none, and gives none back.
- **The person has typed nothing here,** because the page that they came from is already gone.
- The page has a title of its own, so that a live run can count it apart. Golden path 2 passes only with none of them.

## The gate

**For the switch of an update** ([05](05-update-tester.md)), the router holds whole requests:

- New ones wait, at most 10 seconds and at most 200 of them (starting values). After that, people see "one moment, we are updating". If it was a save, that page gives back what they typed. The same goes for the "starting" page.
- Running **page views** end at once and wait like new ones, because a page view can't save. One page that hangs must not make everybody miss the switch.
- Running **saves** get 5 seconds to finish (starting value). After that, the page's pass is closed first, so that nothing can be saved any more, and the person sees "we don't know whether this was saved". Only then does the switch begin. The other order would lock up: the router would wait for a page, and the page for its save.
- When the gate opens, pages go to the person's new version. A held **save** goes through only if the person's version and the release are still the same. Otherwise they get their text back with "the app was updated, please check and send again". Old forms sent to new code could save the wrong thing.
- After a crash during a switch, the gate starts closed.

**For a copy of the live system** ([05](05-update-tester.md), "Copy"), it holds only the requests that can save:

- New ones wait, with the same limits and the same places as above: 10 seconds, 200 of them, then our page that gives back what they typed. Page views go on, because a page view can't save.
- Running saves get 1 second to finish (starting value). Nobody is cut off for a copy: a save that is still running then goes on, and the database's gate refuses it. Nothing is stored, and the person can send it again. So a version whose pages never end costs an update 1 second, and can't stop it.
- When the copy is over, also if it failed or was given up, the held saves go on by themselves, each one once, with a new pass. The version is looked up only now, and the rule above holds: if the person's version or the release has changed meanwhile, they get their text back.
- **The two holds are independent.** Letting saves go does not open a gate that a switch has closed, and opening that gate does not let saves go that a copy holds. After a crash, the copy is repaired before the switch, and must not let anybody in too early.
- After a restart, no saves are held.

## Browser protection

A content security policy alone is **not enough**. We tried a hostile page in Chromium 160 and Firefox 159 on 23 December 2026 (one run each, on one computer). With only a policy, it could still send data out by going to another address, by clicking its own links, by opening windows, and in Chromium through WebRTC. With all layers below, nothing got out. On 24 December we tried again with our real router and a stand-in for our outer page (Chromium 159 and Firefox 159, more ways, four runs on one computer): again nothing got out. On 26 December once more, with a policy that also names an earlier address of the frame (Chromium 153 and Firefox 162, two runs on one computer): nothing got out. Preconnect and DNS prefetch in both browsers, and WebRTC in Firefox, also failed without protection, so for those we know nothing.

| Layer | What it does |
|---|---|
| **1. Content security policy** | Images, styles, forms and connections only to the same address. **No scripts** (below). No service workers, no frames and no `<object>` or `<embed>` |
| **2. A closed frame** (`sandbox`) | The page cannot move the whole tab, open windows or leave its random address. **No scripts** here either |
| **`frame-src` on our own page** | The frame can only show the random address it was made for, and the last ones that it had before ("Back", below). Firefox needs this to stop four ways: moving the frame, a refresh, and two kinds of link clicks |
| **3. `Connection-Allowlist`** | Chrome 152 and later: no connection to any other address, WebRTC and lookups included |

**No scripts, unless the app needs them.** What people type is in the pages of others: a pupil's hand-in is in the teacher's. A version that forgets to
escape it would run the pupil's script in the teacher's page, and that script can read what the teacher sees and send messages in their name. So the
router's setting `app_has_scripts` is `false`, for the policy (`script-src 'none'`, also for `onerror` and `javascript:`) and for the frame
(no `allow-scripts`). Each of the two is enough alone. The class app has no script, and `control` can't be told otherwise in its settings file. Another app would
need `true`, and then this protection is gone for it. The hostile pages of `evidence/browser` run with `true`, or most of their attacks would not even begin.
The attack with and without the rule is X12 (spec 09).

**"Back" in the browser** loads our page anew, which has a new random address for the app, but it gives the frame the address that it had before. So
`frame-src` names the new address first, and then the newest 8 (starting value) that the same page of ours gave its frame in this browser before, and that
somebody asked for. `/`, `/normal` and `try` have a list each. The browser keeps them in a cookie that only this address of ours can set, so it works also
after a restart and when somebody else has signed in. Whatever the cookie says, only whole random names count, always under our own host.
A browser has one person at a time: a sign-in ends the session before it. If two people are chosen in two tabs at the same moment, both sessions run. So our
page also ends the open pages of any other session that it finds in the list, or the app of one person would stand below the name of the other.

What a hostile page gains by it: if it knows an earlier address of this frame, it can move the frame there, with data in the address. No app hears an address
from us; only a script in a page can read its own. If that view still runs, it is the same version of the same person. In every other case (another version, an
update, the session is over, a restart) a page of ours answers there and says how to go on, and no app hears of the request. It can't move the frame to the
normal app, to a trial, to a frame of another browser or to a made-up name.

Also:

- **Saves** must come from the same random address. The router checks where a form was sent from, because the app has no cookies and can't do this itself.
- **Redirects:** the router checks every one and allows only the same address.
- **Cookies** set by the app are dropped. The session cookie belongs to the router, and scripts cannot read it.
- **No referrer** is sent to other sites (`Referrer-Policy: same-origin`). Not `no-referrer`: with that, browsers hide where a form comes from, even on the same address, and every save would be refused.
- **Cookies for the parent domain.** A hostile page can set cookies that every later random address receives. They can't replace ours (`__Host-`), and the router ignores them. But enough of them make every request too large, and the person is locked out of all versions. So the random addresses must sit directly under a name for which browsers accept no cookies: `localhost` for the demo, or a domain on the Public Suffix List. Tried on 24 December 2026 with Chromium 159 and Firefox 159, one run each: on `v.localhost` one page locked the person out, on `localhost` both refused such cookies. But there each random address is a site of its own, so our cookie is `SameSite=None; Partitioned`: with `Strict`, browsers drop it inside the frame. `Strict` protects nothing here, because a save is checked by its `Origin`.

**What this does not stop:** misuse of saves the user is allowed to make, such as sending a message in their name, and a fake login form inside the frame. In browsers without layer 3, a link opened in a new tab can also carry data out. All of this goes into `docs/KNOWN.md`.

**If time is short,** we drop the frame, keep the random addresses and layer 3, and say "Chrome 152 or later only".

## Pages on `manage`

| Page | For | Content |
|---|---|---|
| My version | User | My wishes, make a new one, try it, go back to the normal app |
| Approvals | Owner | Factory results, the code change, approve or refuse |
| Updates | Owner | Each version's result, and what differs |
| Map | Owner, demo | The live tree: versions, machines, who sleeps, memory |
| Tree | Owner, demo | The past of every wish: each release, and how the wish came through it |

Plain pages built on the server. The map refreshes itself (see "The live map").

**What every page there shares** (`apps/control/src/frame/manage.rs`):

- Our look and our policy, and no script.
- **A form works only from our own page, for one session and one deed.** Its hidden ID follows from the session key, the deed and what the deed is about, for example "yes" and the version. So nothing is stored, nobody else can know it, and a button on an old page can't act on something newer. The request has to come from `manage` itself, as a form. Otherwise nothing changes, and the page says so.
- **A button whose session has ended says so** (403), with a link to the first page: somebody has signed out in another tab, or chosen another person. `Frame::session` answers that itself, for every form from `manage`. It can't send the browser to `app` as it does for a page, because our own `form-action 'self'` stops a form there, and the browser says nothing about it.
- A page can load itself again after some seconds (the header `Refresh`). One with something to type or choose in never does, because that would be lost.
- The status is one of a short list: 200, 400, 403, 404, 409, 502 and 503.
- A bar says who somebody is and leads to "My wishes" (`/` on `manage`) and to their app, but not to the page that they are on. An owner also gets "The map" and "Updates". Nobody else has these links, because for them there are no such pages. The bar ends with the button "Sign out".
- **"Sign out" is a deed like every other one** (`POST /sign-out` on `manage`). It ends the session, so `app` and `try` are signed out too. The answer is a page, "You are signed out", with the link "Sign in" to `app`. It can't send the browser there, for the reason above. The hidden fields of its form don't stop a page from loading itself again.
- If a form was refused, the page may show the typed text again only when the form came from `manage` itself. Otherwise another page could put words into ours.

**The way there:** our bar has a link "My wishes" for everybody who is signed in, also around the normal app ("Our bar" above). It never stands in the closed frame.

### The owner's page about updates

`/updates` on `manage` (`apps/control/src/manage/updates/`). How an update goes on by itself is in [05](05-update-tester.md), "Who calls the run".

**Who the owner is** says the setting `owners`: a list of person IDs, in both profiles. If it is missing or empty, nobody is one. An ID that is there twice or is not an ID ends the start. The committed `offline` profile names an invented teacher, and the `live` one names nobody. Whoever is signed in and is no owner gets the same answer as for an address that does not exist, for a page and for a button, and nothing is read or changed for them.

| The page shows | When |
|---|---|
| A field for the ID of a release, and "Begin" | No update is going on |
| From which release to which, and how far it is | An update is going on |
| Each version in the wish's own words, with its result, how often it was tried, why each try failed, which label its check looked for in place of another one, and which pages and journeys the comparison did not reach | While versions are tested, and afterwards until everything is cleared up |
| Why it waits, and in how many seconds it tries again | After "not now" |
| Which wishes wait for an answer, each with a link to its two pages, and what happens without one: "We are still checking whether the old version can stay.", or that its people keep the old version, or that they get the normal app | As soon as a page looks different, also while something else is tested ([05](05-update-tester.md), "The owner is asked first") |
| "Go on without an answer" | Everything else is done, and it waits for the owner |
| "Stop" | An update is going on and its switch has not begun |
| How the last update ended, and why it stopped | Until the next one begins. It comes from the ledger, so it is there after a restart too |
| "Wishes that we couldn't finish": the newest 5 (starting value) that ended because the owner has to look at them, each with its ID and why it ended | No update is going on, and there is one among the newest 50 (guess) that were not built |

- **A button never does more than its page said.** "Begin" belongs to the number of updates there were, and the other two to the one update that was shown. If something else has happened meanwhile, nothing changes, and the page says so.
- **After a button comes the page again** (303), so a reload sends nothing twice.
- **A refusal says why** in our own words: the release does not exist, can't be used, is live already or follows another release than the live one; a piece of work is running; the switch has begun. If we can't know whether it was done, we say that, and never "it did not work".
- **What a version's page showed is never on our page,** also not as text. A check that failed keeps it for the next try, so the owner only sees which step it was. Everything else that comes from outside is escaped.
- **Why a wish ended is one of the sentences in `crates/wishes/src/owner.rs`,** stored with its end. The text of the error is not on the page and not in the log, because it can quote what the AI wrote. The page never shows the words of the wish or whose it is. The log has one line with the same ID and the same sentence, unless the wish ended while a start that was cut off was being tidied up: then only the page says it. For an older wish without a stored reason both say so, and if we can't read one now, the page says that too.
- While an update is going on, the page loads itself again every 5 seconds (starting value). Otherwise it does not, because somebody may be typing the ID of a release. It always has a link "Look again", and the bar that all pages on `manage` have.

### Two pages side by side

`/updates/look?version=<ID>` on `manage`, for the owners, as long as the update waits for an answer about this version. Otherwise there is no such page. What is kept, and why, is in [05](05-update-tester.md), "Side by side". If we can't read whether it waits, the page says that, and so does the answer to a button. Nothing is changed then.

It shows the words of the wish, and for each pair its place, the page as people have it now, and the page with the new release. Next to each other if there is room, and otherwise the old one first. Under them are the two answers: "It is fine", and "Not like this", which builds the version again if a try is left.

- **If something could not be shown, there is another yes in place of "It is fine":** "Yes, also to what I have not seen". That is so if steps were left out, and if there is no pair because the pages are missing, damaged or can't be read. It has an address of its own, so its form can't be used for the other yes, nor the other way round. It counts for what was on the page then, also if the pages can be read a moment later. In the list of the versions it says afterwards: "The owner said yes, also to pages that could not be shown."
- **We don't know whether a frame has opened.** Each frame reads its page again a moment after the question was made. If that fails, the frame says "We can't show you this page now", but "It is fine" is still under it, and that yes is stored like any other. After "back" in the browser both frames stay empty, because it asks for the addresses of the look before, and `frame-src` names only the new ones. The page says what helps: "If a frame stays empty, load this page again."
- **There is no answer without this page.** The list only leads here.
- **An answer counts for the build that was shown.** The form ID follows from the update, the version and the build. After another try the old button does nothing (403).
- **If the pages are too large, missing, damaged or can't be read, the page says so, and the owner can still answer.** What was left out is named, under "What else is different". The update must not wait for something that nobody has any more.
- **If the version reads a list in smaller pieces, the page says so,** because neither of the two pages has to show it ([05](05-update-tester.md), "Four-way check"). At each pair with such a step, and at no other one: "The two pages can look the same. This version reads a list in smaller pieces now, so please look if anything is missing." A step that was left out says it at its own line: "journey check, step 9, on /assignments: it reads a list in smaller pieces, and it may look different too".
- **Nobody finds out whether such a page looks different as well, so the sentence at the top is true either way:** "This wish works with the new release, but it looks different there, or it reads a list in smaller pieces." After a check that proves nothing it is: "And a page of it looks different now, or it reads a list in smaller pieces." The same sentence is there if the two pages are missing or can't be read, because then nobody knows which of the two it was. If the pages are there and no list is read in pieces, the top says only that the wish looks different.
- It never loads itself again: that would throw away the place that somebody has scrolled to.

**The question can be another one:** without the wish, its check passes in the new app too, or fails only in a way that proves nothing ([05](05-update-tester.md), "Does the check still prove something?"). In the update's row, `OwnCheck` of the last build is `LooksDifferent` then. The row does not say which of the two it was, so the sentence has to be true for both. Everywhere, "a page looks different" would be wrong for it, unless the comparison says so as well. Then both sentences are there.

| Where | What it says |
|---|---|
| In the list of what waits for the owner, for each wish, and on the page of the question | "Without this wish, its check does not fail in the way that it should. Perhaps the new app does this by itself now, or the check does not see the difference." |
| How the version stands | "Its check does not show whether it works with the new release." After a yes: "It comes along, because the owner said yes." After a no: "It stays behind, because the owner said no." |
| In place of the two pages, if the comparison says that none looks different | "The comparison found no page that looks different." |
| The two answers | "Take it along", and "Leave it behind". If a page looks different too and something of it could not be shown, the yes is "Yes, also to what I have not seen" |
| Under them | "If you leave it behind, we don't build it again: its check would say the same. Its people keep the old version if it is safe with the new data. Otherwise they get the normal app. The wish is kept." |

**The pages are hostile,** because a version wrote them. So nothing of them is on `manage`:

| | |
|---|---|
| Address | Each page has a random address of its own, new for each look. Only the two of a pair can be seen next to each other, and neither can read the other one or us |
| Way in | A code that works once, for 60 seconds. It becomes a cookie for this address only, as for an app. The address is there for 10 minutes, and at most 64 are there at once (starting values) |
| Frame | `sandbox="allow-same-origin"`: no scripts, no forms, no windows, and it can't move the tab. With this word the page keeps its own random address, which the cookie needs. `frame-src` names exactly these addresses |
| Policy of the page | `default-src 'none'`, its own style files, pictures only if they are in the page itself, no form, no `base`, the same `sandbox`, and only `manage` may put it into a frame. Layer 3 too |
| What it can reach | Itself and its recorded style files. A link of the app leads to a page of ours that says so. A link to another site opens nothing: Firefox stays on the page, and Chromium shows an error page of its own. No request ever goes to an app or the router |

**The program does not hold the pages,** only which page an address is for. It reads the file for every request, so when an update is cleared up, an address that is still open shows nothing any more.

**The owner does not see everything:** no pictures from the app, and nothing that a script would do. The page says that.

### The live map

`/map` on `manage` (`apps/control/src/manage/map/`), for the owners, with the same rule as the page about updates: for everybody else there is no such page, and nothing is read for them. It only reads, and has no form.

**What it shows.** A picture, and under it the same facts in words. In the middle stands the main app with its release. Around it stand the wishes, each joined by a line to what it is built on, and beside each wish its machines. **While an update is going on, a second tree grows next to the first:** the new release, with every wish in the same place, first dotted, then marked with its result. When the switch has happened, the new tree moves into the place of the old one, and says that it is live now.

A wish is marked as failed only when no try is left. Until then it is still being tested. After a no to a check that proves nothing, none is left. Then the words are "Update: it stays behind, because the owner said no.", because nothing shows that it does not work.

| Fact | Where it comes from |
|---|---|
| The wishes and what they are built on, the machines and their state, the update | The ledger |
| How a wish stands in the update | `Results`, as on the page about updates |
| Which release is live | The live database. Nobody else knows it, so the map never concludes it from an update |
| Memory in use on the server | virtax. We don't measure the memory of a single machine, so the map says nothing about it |

**One wish is one place,** however often it was built again: its place is its family. Its number is the family's place among all families in the ledger, so it never changes. For the facts we take the build that people get:

- Before the switch, the one that is not of the new release. The new one belongs to the second tree.
- After the switch, until everything is cleared up: the new one if it passed, otherwise the old one.
- Otherwise the last one that has a build. Without any, the last one.

If a twig stays behind, the old build of what it is built on is kept for it, and the next update tests both builds. **Only the result of the build that people use speaks for the wish,** never the one of the kept build.

| The wish | On the map |
|---|---|
| Asked, sorted, building, checking, trying | In the making |
| Accepted or live, with a build | Ready, or "can't start" if the update tester says so |
| Refused, not built, or replaced | Only while a machine of it is left |

If what a wish is built on is missing in the ledger, or wishes are built on each other in a circle, it stands at the main app, and the words say so. No wish is lost, and none is there twice.

**Machines.** `gone` is not shown. The others count as awake (`running`), asleep (`sleeping`), on the way (`starting`, `waking`, `draining`, `retiring`) or without an answer (`unknown`). Each machine counts once, so the four numbers together are all machines, also databases and those that nobody can assign to a wish. "In tests" says how many of them are in a test world or build a change. When a machine was last used is only shown while it sleeps: for one that is awake, the ledger's time is old.

**What we don't know is called unknown,** and never 0. If virtax or the live database gives no answer within 2 seconds (starting value), the rest of the page comes without it. If the ledger fails, there is no map, but a page that says so and looks again. The time on the page is the time when we looked.

**It can hang on a wall.**

- **It never shows who somebody is:** no name, no ID of a person and no page content. The bar names only the owner.
- **The words of the wishes are hidden** until the owner asks for them with a link (`?words`), because a wish can name somebody and other people may see the screen. Then each has 80 characters at most.
- It loads itself again every 3 seconds (starting value), also after a failure. The link "Hold still" (`?still`) ends that, for whoever reads with a keyboard or a screen reader: a reload loses their place.

**No script.** We tried it in Chromium 156 on 24 December 2026 (headless, an invented page that loads every second, one run of 7 seconds with 200 and one with 502 in between). If a page loads the same address again with the header `Refresh`, none of the 18 pictures that we captured was blank, the scroll position stayed, and the history did not grow, also after a 502. Only the keyboard focus was lost, and "Hold still" is for that. A script could keep the focus and move each circle by itself. For that, `manage` would need `script-src` and `connect-src`, and we could not say any more that no page of ours has a script. That is not worth it.

**Movement means that something is going on.** Whatever starts, falls asleep or is being tested moves. What stands still is still. Every movement that repeats fits a whole number of times into the 3 seconds, so a reload does not interrupt it. With `prefers-reduced-motion` nothing moves.

**Before the new app is tested, nobody knows which wishes come along.** Until then, every wish that people can use stands dotted in the second tree. After that, those that the update carries over.

**What has just changed is marked,** so that it can move once: a machine that woke up, a result, and the switch. The program remembers what the last map showed, in memory only. A mark lasts 3 seconds from when we first saw the change, so every viewer gets it about once. After a restart, or if nobody looked for 30 seconds, nothing is marked: we would not know when it happened.

**Everything has a sign and words.** Each result has a shape of its own, the same at every size, so nobody needs the colours:

| Result | Sign |
|---|---|
| Not tested yet | Dotted circle |
| Being built and tested | Half-filled disc |
| Works, or the owner said yes | Full disc |
| A person decides: a page looks different, or its check proves nothing | Diamond |
| Does not work, or the owner said no and its check proves nothing | Cross |
| What it is built on does not come along | Bar |
| The tests did not say | Triangle |

A legend under the picture explains the signs of the machines (each with a shape of its own too) and of a shared wish, and those of the results as long as there is a second tree. Under each tree stands which release it is: "Live: release-1" and "Tested on a copy: release-2". After the switch, until everything is cleared up: "Live now: release-2. Before: release-1.", and the last step of the update says "release-2 is live". Only the live database can make the map say "live".

**We film it,** so at 1920x1080 the whole picture, both lines under the trees and the legend are on the first screen, with 1, 12 and 200 wishes, before, during and after an update.

**The picture** is SVG that the server draws. Wishes that nothing is built on stand on the outer ring, so 200 of them fit without touching. If the words are shown and there are 12 wishes or fewer, a wide screen has them in the picture too: next to the circles, or in a narrow list beside the two trees while an update is going on. Screen readers skip the picture. The policy forbids `style` attributes, so positions are SVG attributes, and the style of the map comes with the page, in our one `<style>`. At 360 px the second tree stands below the first.

### The tree

`/map/tree` on `manage` (`apps/control/src/manage/map/`), beside the map and with the same rules: for the owners only, it only reads, it has no form of its own and no script, and it never shows who somebody is. The map shows what runs **now**. The tree shows **the whole life of the app**: which wish came along by itself, which one the AI rebuilt, which one stayed behind and why. Each of the two pages has a link to the other.

**It is the picture of the name:** the app is called Wishtree (owner, 24 December 2026). The app is the trunk, the wishes are the branches. The heading of the page is "Wishtree".

**What it shows.** The normal app is the trunk. Each release is a level, the oldest at the bottom. Each wish is a branch that leaves the trunk at the release it was made on, and a wish that is built on another one is a twig of that branch. On each level the branch has a sign that says how it got there. While an update is going on, one more level grows on top, dotted.

| Way | On the branch | In words | When |
|---|---|---|---|
| `made` | Open circle, in the colour of the trunk | "Made on release-1." | The first level of the wish |
| `self` | Whole line, disc | "release-2: came along by itself." | It passed, and `Candidate::how` is `carried_over` |
| `ai` | The line is cut and begins anew, a square with the number of the try | "release-2: rebuilt by the AI, 2nd try." | It passed, and `how` is `rebuilt`, or the try is the 2nd or 3rd: these always ask the AI |
| `along` | Whole line, an open shape: half a square, half a disc, because it was one of the two | "release-2: came along. Nobody wrote down how." | It passed at the 1st try, in a row from before `how` was stored |
| `old` | The line ends one level below. Dotted from there, two bars | "release-2: kept the old version, because ..." | It did not pass, and the old version is safe with the new data |
| `main` | The same, with an arrow back down to the trunk. A cross already means "does not work" on the level that grows | "release-2: the normal app for now, because ..." | It did not pass, and no test shows that the old version is safe |

The four reasons are those of "What a person hears after an update", with the same rules: "it did not work in our tests", "a page of it looks different", "it is built on another version that could not come along", "we could not test it completely".

**A try that did not pass** is a dead twig with a cross, at most three on the way to a level, also if the wish came along later. It comes from `TestedVersion::failures` of a done update. The last try of a wish that came along has passed, so it never has a cross, also if the ledger has kept a failure of it. In words: "2 tries did not pass." With more than 12 wishes there is no room for them beside the other branches, and only the words say it. When the version that a wish is built on is built again, the wish's tries begin again and the earlier ones are not known any more. A try can also fail through trouble of our own, such as a page that ended with a 502. So the page doesn't say that our tests stopped it, and never that a mistake was planted.

**Where the facts come from.** Everything is stored already, and nothing is guessed.

| Fact | Where it comes from |
|---|---|
| The levels | The updates of the ledger that are done, oldest first: `from` of the first one, then each `to`. Without any, one level: `from` of the update that is going on, or else the live release, or else the one that the builds name, or else "unknown". An update that was stopped makes no level. **No update has a date, so the tree shows none** |
| Which level is live | The live database, as on the map. If it gives no answer, no level is called live. It switches a moment before the ledger hears of it: from then on the new level is live, and the page no longer says that it is tested on a copy |
| What an update did with a wish | The `TestedVersion` of that update, also long after it is cleared up. The rows of old versions say nothing about it: they lose their build |
| On which release a wish was made | The lowest one that anything names: the release of a build that it still has, or `from` of a done update that tested it |
| The level that grows | `Results` and the update, as in the second tree of the map |
| Machines | The ledger, as on the map: a leaf for each one that serves the wish in the live world |
| How many people use it | The live database, through the port `People`, which gives numbers and no names |

- **"It passed" means what it meant in the update** (`updates::plan`): every part of the test passed, or a page looked different and the owner said yes. The parts of a done update are those in its row. Its people are those who used the version when the switch began (`used_before`), and the author. Somebody without an answer about their records is one of them: then nobody went to the new version, and the tree says that we could not test it completely. A wish that is built on another one passed only if it was tested on the build of that one that came along itself.
- **Which wishes:** those that people can use, and those in the making, which are a dotted bud on the live level. The numbers and the parents are those of the map. A wish that was refused is not on the tree, also if a machine of it is left: the map shows that.
- **A wish without a row in a done update** gets no sign on that level, only a dotted line, and is counted nowhere. In words: "release-2: it was not part of this update." We don't know more than that.
- **A wish can have two rows in one update.** If a twig stays behind, the old build of its parent is kept for it, and the next update carries both builds over (`needed` in `run/clear.rs`). The branch follows the wish from build to build: in each update it takes the row of the version that came out of the one before. The kept build is not on the tree and is not counted.
- **A wish that stayed behind can come back.** The next update tries again. Then its branch goes on at that level, and the gap stays visible.
- **While an update is going on, nobody has moved.** So the level on top never says that a wish came along. A wish that passed has its way (`self`, `ai`, `along`) with the words "works by itself", "works, rebuilt by the AI, 1st try" or "works". If its check proves nothing and the owner said yes, nobody has shown that it works. Then the words are "the owner said yes" or "rebuilt by the AI, 1st try, and the owner said yes", and it is not counted among those that work. All others have the results of the map: `waits`, `tested`, `failed`, `differs`, `parent-failed`, `unsure`. The words of a question about the check are "its check does not show whether it works", and after a no to it "stays behind, because the owner said no". As soon as the update is done, the level is one like the others.
- **What we don't know is called unknown.** If the live database does not say who uses what within 2 seconds, all branches are equally thin, and the words say that we don't know how many people use them. Never 0. If the results of an update that is going on can't be read, the level on top has no signs, and the page says why. If the switch has begun and the live database does not say which release is live, nobody knows whether people have moved. Then the page says only that the switch has begun.

**Thickness** is the number of people, by its root, so that 50 people don't cover their neighbours. Above the trunk stands how many use the normal app. In words: "1 person uses it.", "24 people use it.", "Nobody uses it now." or "We don't know how many people use it."

**The item of the normal app** (`#main-app`) says "release-1 is live", while an update is going on also "release-2 is being tested on a copy", and how many people use it.

**Above the picture** stands in numbers how often, over all updates that are done, a wish came along by itself, was rebuilt by the AI, kept its old version, or got the normal app. How often nobody knows how stands there only if it happened.

**With one and with three wishes** it has to look finished, because that is what we film. With 4 wishes or fewer, the lines, signs and words are drawn larger. With 12 or fewer, each branch says beside its end how it came through the last update, and its words if the owner asked for them (`?words`). With more there is a list beside the picture of those that are not on the newest level, at most 13, and how many more there are.

**The sizes.** The picture is made for a wide screen, for a laptop and for a phone. All of them show the same, and CSS chooses one. With more than 40 wishes, one drawing serves a wide screen and a laptop. At 1920x1080, picture and legend are on the first screen. The same facts in words stand below: one item for each wish, and with more than 40 wishes folded into a `details`.

**With 200 wishes** the page stays under 400 KB after one update and under 1 MB after five (starting values).

**It loads itself again** every 3 seconds while an update is not cleared up, and otherwise every 30 seconds (starting values), because history only changes with an update. `?still` and `?words` do what they do on the map. A result that has just come in is marked, by the same memory as the map's.

**`?grow` shows how the tree grew,** release by release, once, about 1.6 seconds for each level (starting value). It is CSS alone, it does not load itself again, and with `prefers-reduced-motion` the whole tree is there at once. We film this one.

## Done when

- [ ] Two people open the same address and see two different versions.
- [ ] A person without a version never causes a fork to start.
- [ ] A hostile page cannot load from or send to another site, or reach `manage`. Each way out is tested by name in Chromium and Firefox, next to a run without protection in which it **does** get out.
- [ ] What a version stored in the browser is not visible to the next version.
- [ ] With the gate closed, running pages finish, new ones wait, and nothing locks up.
- [ ] A page view whose data takes too long shows our page and loads again once. A save never does, and no answer of a version gets a repeat out of us.
- [ ] A dead fork shows the notice and the normal app, not an error page.
- [ ] A forged identity header from the browser changes nothing.
- [ ] A hostile page that the owner compares can run no script, send nothing and leave its frame in no way, and its style files work. Tried in Chromium and Firefox with `npm run shown` in `evidence/browser`.
- [ ] Every wish and every machine of the ledger is on the map exactly once, with 1, 12 and 200 wishes.
- [ ] The map shows nobody's name or ID, and what it can't read is called unknown.
- [ ] At 1920x1080 the picture, the lines under it and the legend need no scrolling, measured in a browser with 1, 12 and 200 wishes, before, during and after an update.
- [ ] The tree says of every wish and every update what the ledger has stored, also after three more updates, and guesses nothing.
- [ ] At 1920x1080 the tree and its legend need no scrolling, measured in a browser with 1, 3, 12 and 200 wishes, with and without an update, and somebody has looked at the pictures, also at 1280 and 390 px.
