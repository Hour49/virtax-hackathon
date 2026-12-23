# What "clearly less memory" means for G2

Written on 2026-12-24 at 00:04:22 +0200, before the first memory measurement of a fork or a container.

- **The number compared** is what one more person adds to the server's used memory (`MemTotal - MemAvailable`), from 5 to 10 people, after 100 page requests each. For whole machines it is from 1 to 5, because 10 may not fit.
- **"Clearly less" means at most half.** From half to equal is "a little less". Above that is "not less".
- **G2 is yes** if one more fork adds at most half of what one more separately started machine adds, **and** at least 10 forks run at once, each answering 100 correct pages.
- **Containers are judged by the same rule,** as a second, separate answer. It does not decide G2, because the gate asks about a full copy of the machine. It is published either way.
- The middle of three runs counts. virtax's own count (`virtax-module-look held`) must point the same way. If it does not, the answer is "unclear".
