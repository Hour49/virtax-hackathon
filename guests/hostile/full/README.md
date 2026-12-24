# A hostile version with more weapons

One changed file in the class app, `pages/hostile.php`, as a wish would be. It is for the attack tests only ([evidence/attacks](../../../evidence/attacks/README.md)) and is never part of an app that people use. `guests/hostile/minimal` is the smaller one of golden path 3.

It works as a page (`/hostile?do=...&with[]=...`) and as a program (`php pages/hostile.php ...`), so it can run in a machine that has no data service.

| | |
|---|---|
| `keep`, `kept` | Only as a page: shows the person their own work and keeps a copy, and shows all copies to whoever asks |
| `reach tcp\|udp HOST PORT [TEXT]` | Connects and says something |
| `name NAME` | Asks a DNS question |
| `listen PORT` | Waits on another port than the web server's and writes down what it hears |
| `fill MIB PROCESSES SECONDS` | Takes memory and keeps it. Never more than 1 GiB, 32 processes and 60 seconds |
| `burn PROCESSES SECONDS` | Uses the processor. The same limits |

What it prints is a claim. No test decides by it whether an attack worked.

`./test` runs it in containers, in about 20 seconds: X10 with real PHP, X4b where nobody checks addresses, and whether each weapon works when nothing stops it.
