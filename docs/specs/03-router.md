# 03. Router and our own pages

**Job:** bring each person to their version, and protect their browser.
**Code:** `apps/control` (routes), `crates/core` (choice of version). **Needs:** 01, 02.

## Two addresses

| Address | Shows | Runs code from |
|---|---|---|
| `app.<host>` | The app, in the person's version | A version, so possibly hostile |
| `manage.<host>` | Wishes, trying a version, approvals, the live map | Us only |

They use different cookies. A page on `app` can neither read `manage` nor press its buttons. Every change on `manage` also needs a one-time token from the page.

## Which machine answers?

A pure function decides from the person's current version:

| The person | Goes to |
|---|---|
| Has no version | Main app |
| Uses a shared version | Its shared VM |
| Uses a personal version, or a version not approved for sharing | Their private fork |
| Is trying a new version | A trial fork, on a separate trial address, until they answer yes or no |
| Has a version that cannot start | Main app, with a small notice from us |

## A request

1. Find the session, person, version and epoch.
2. Get a machine from the fleet, and wait at most 10 seconds (starting value). After that, show our "starting" page.
3. Remove all incoming identity headers, add the pass, and send the request.
4. Limit the answer's size and time.
5. Add the protection headers and send it to the browser.

A page that fails in a private fork offers "open this page in the normal app". A broken version therefore never locks anyone out.

## Browser protection

The router sets these itself and drops any the app sends:

- **Content security policy:** scripts, images, styles, forms and connections only to the same address, and no embedding in other sites.
- **Redirects** to other sites are blocked.
- **Cookies** set by the app are dropped. The session cookie belongs to the router, and scripts cannot read it.
- **No referrer** is sent to other sites.

**What this does not stop:** a link that the user clicks, and misuse of saves the user is allowed to make, such as sending a message in their name. Both go into `docs/KNOWN.md`.

## Pages on `manage`

| Page | For | Content |
|---|---|---|
| My version | User | My wishes, make a new one, try it, go back to the normal app |
| Approvals | Owner | Factory results, the code change, approve or refuse |
| Updates | Owner | Each version's result, and what differs |
| Map | Owner, demo | The live tree: versions, machines, who sleeps, memory |

Plain pages built on the server. The map refreshes itself.

## Done when

- [ ] Two people open the same address and see two different versions.
- [ ] A person without a version never causes a fork to start.
- [ ] A hostile page cannot load from or send to another site, or reach `manage`. Tested in a real browser.
- [ ] A dead fork shows the notice and the normal app, not an error page.
- [ ] A forged identity header from the browser changes nothing.
