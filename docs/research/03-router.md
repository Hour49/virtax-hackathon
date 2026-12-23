> Research result for [spec 03](../specs/03-router.md), December 2026. Ideas only, no copied code. What we decided is in the spec. It can differ from this text.

# R-3: Router and browser protection (spec 03)

## 1. The answer

Write the router ourselves on **axum + hyper**, with one new connection per request through the `Dialer` port, and no proxy framework. During a release switch, hold whole requests **in the router**, with a time and a queue limit, and look up the version again before sending them. A content security policy (CSP) alone does **not** stop a page from sending data out: show each version in a **sandboxed frame on its own random address**, inside a small page of ours, and add Chrome's `Connection-Allowlist` header.

## 2. The three best options

| Option | What it does | Licence, how alive | Fits? |
|---|---|---|---|
| **[hyper](https://github.com/hyperium/hyper) + [axum](https://github.com/tokio-rs/axum)** | HTTP building blocks | MIT. hyper 1.13.1, 7 Dec 2026 | **Yes.** virtax's own ingress uses hyper and holds requests up to 10 s while a machine wakes (`ingress/bin/src/proxy/`; noncommercial licence, idea only) |
| [axum-reverse-proxy](https://github.com/tom-lubenow/axum-reverse-proxy) | Proxy library. Can send one request on a stream we opened, without pool or retry | MIT. 3.0.0, 15 Dec 2026, 42 stars, mostly one author | Second choice: 8 days old, and we replace most headers anyway |
| [Pingora](https://github.com/cloudflare/pingora) | Cloudflare's proxy framework | Apache-2.0. 0.9.1, 3 Nov 2026 | No. Too large for one routing decision inside `control` |

**For the hold:** [kamal-proxy](https://github.com/basecamp/kamal-proxy) (Go, MIT) can pause a service, with [separate limits for draining and waiting](https://github.com/basecamp/kamal-proxy/blob/main/internal/cmd/pause.go), and its [pause state can be saved and restored](https://github.com/basecamp/kamal-proxy/blob/main/internal/server/pause_controller.go).

## 3. State of the art for untrusted pages, and our test

Best known: a separate domain, a sandboxed frame and a network allowlist. [Connection Allowlists](https://developer.chrome.com/blog/connection-allowlist-announcement.md) (Chrome 152 and later) also cover navigation, WebRTC and DNS prefetch, which CSP misses. Google advises using them on a cross-origin or sandboxed frame. [Firefox is positive, Safari has no position](https://chromestatus.com/feature/5175745573945344).

**Test, 23 Dec 2026:** a hostile page tried 12 ways to reach another server. Headless, one run, `*.localhost`.

| Setup | What got out, Chromium 160 | Firefox 159 |
|---|---|---|
| CSP only (**current spec**) | `location`, meta refresh, scripted link click, `window.open`, `top.location`, own-server redirect, WebRTC | The same, without WebRTC |
| CSP + allowlist, no frame | Own-server redirect only | The same as CSP only |
| CSP + frame | WebRTC only | Nothing |
| **CSP + frame + allowlist** | **Nothing** | **Nothing** |

- Preconnect, and WebRTC in Firefox, failed even without protection, so they are **untested**. DNS was not observed.
- The allowlist blocks all redirects by default, which broke "save, then redirect". We need `redirects=allow`, plus a router check of every `Location`.
- CSP's [`webrtc 'block'`](https://www.w3.org/TR/CSP3/#directive-webrtc) had no effect in Chromium 160.
- Ctrl-click opens a tab outside the frame and got out. With the allowlist, Chromium blocked it.

Scripts: (local script, not kept).

**How far we go:** frame and allowlist now, separate domain later. Chromium separates processes by [site, not subdomain](https://chromium.googlesource.com/chromium/src/+/main/docs/process_model_and_site_isolation.md), so `manage` and a hostile page may share one; [`Origin-Agent-Cluster`](https://web.dev/articles/origin-agent-cluster) is only a hint. But on a separate site the frame's `SameSite=Strict` cookie was not sent in our test.

## 4. How our version works

| Address | Code | Purpose |
|---|---|---|
| `app.<host>` | Ours | Sign-in, and one frame with the current version |
| `try.<host>` | Ours | The same for a trial, with a bar that links to yes/no on `manage` |
| `<random>.<host>` | **Hostile** | One session's view of one version. Row: label, session, person, version, epoch, trial, expiry |
| `manage.<host>` | Ours | As now. Can never be framed |

Each new version, epoch or trial gets a new label, so storage and service workers of a hostile version never reach the next one.

**A request**

1. Our page opens the frame with a one-time code. The router swaps it for a `__Host-` cookie for that label only.
2. Check cookie, label and epoch. If `Sec-Fetch-Dest` is `document`, redirect to our page: it was opened outside the frame.
3. Read the body (limit 1 MB). Wait if the gate is closed.
4. Look up the version **now**, lease the machine, sign the pass, open a new connection. No pool, because virtax reuses addresses.
5. Build request and response headers from **allowlists**. This drops `Set-Cookie`, `Refresh`, `Link`, `Alt-Svc` and reporting headers.
6. Read the whole answer (limit 5 MB) before sending it, so a broken one can still become our notice.
7. A failed page view may fall back to the main app. A failed **save is never repeated**; we say its result is unknown.

**The gate during a switch**

1. Write "closed" to the ledger. After a crash, `control` starts closed.
2. New requests wait, at most 10 s and 200 of them. After that: our "one moment" page (503).
3. Requests already sent finish, including their data calls. Then the switch starts.
4. On opening, page views go to the new version. A held save goes through only if its label still matches the current version and release. Otherwise: "the app was updated, please check and send again", with the typed text.

Point 4 differs from an outside review: an old form sent to new code can save the wrong thing. All limits are proposals.

**Dependencies:** `axum`, `hyper`, `hyper-util`, `http-body-util` (MIT), `cookie` (MIT or Apache-2.0).

## 5. Changes

1. **03 and ARCHITECTURE D5:** the four addresses. **03 "Browser protection":** frame with `allow-scripts allow-forms allow-same-origin` (safe only because our page has another origin), `frame-src` naming one label, `Connection-Allowlist: (response-origin); redirects=allow`, `worker-src 'none'`, header allowlists.
2. **03 `manage`:** also refuse changes whose `Origin` is not `manage.<host>`. `SameSite` does not help between subdomains.
3. **03 "Done when", 09 X8:** test each way out by name, in Chromium and Firefox, each with a control that leaks. The defence is all three layers, not CSP.
4. **05 "Switch" step 1:** close the gate, drain, then pause saves. The copy pause holds only saves.
5. **02:** sign the pass after the hold. The label's row is the trial grant.
6. **08:** dropping app cookies will probably break Pixelfed's login. Keep them in the router per label, or show it outside the router and say so.
7. **W0-5:** wildcard DNS and certificate. For development use `app.v.localhost`: under plain `app.localhost`, Chromium withheld the frame's cookie.
8. **KNOWN.md:** WebRTC and ctrl-click leaks without the allowlist, fake login forms inside the frame, and an address bar that does not follow clicks.

**If time is short:** drop the frame, keep random addresses and the allowlist, and say "Chrome 152 or later only".

## 6. Traps

- **Deadlock:** if the data service holds saves while the router drains, both wait for each other. Close the router first.
- **Sibling subdomains** can [plant cookies](https://github.blog/engineering/yummy-cookies-across-domains/). `__Host-` prevents overwriting ours.
- **Many requests for one sleeping fork** must cause one wake call. **A visitor who leaves** must free their place and lease.

**Not checked:** Safari, branded Chrome, phones, a real domain with TLS, partitioned cookies, Pixelfed behind these headers. The router and gate are a design, not built. The GitHub article was read only as a search summary; Pingora only through its README and package data.
