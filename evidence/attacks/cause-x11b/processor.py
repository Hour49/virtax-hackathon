import http.client, json, statistics as st, subprocess as sp, sys, time
mode, runs = sys.argv[1], int(sys.argv[2]); name = "x11b-" + mode.replace("=", "-").strip("-")
arg = {"cpus": ["--cpus", "1"], "cpuset": ["--cpuset-cpus", sys.argv[3] if len(sys.argv) > 3 else "5"]}[mode]
sh = lambda *a: sp.run(a, check=True, capture_output=True, text=True).stdout
sp.run(["docker", "rm", "-fv", name], capture_output=True)
sh("docker", "run", "-d", "--name", name, *arg, "--memory", "512m", "--memory-swap", "512m", "x11b")
ip = sh("docker", "inspect", name, "-f", "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}").strip()
def get(path, limit=30):
    t = time.monotonic()
    try:
        c = http.client.HTTPConnection(ip, 80, timeout=limit); c.request("GET", path); r = c.getresponse(); r.read(); c.close()
        assert r.status == 200, r.status
        return (time.monotonic() - t) * 1000
    except OSError: return limit * 1000
for _ in range(50):
    if get("/health", 5) < 5000: break
    time.sleep(.2)
else: sys.exit("no answer")
def health():
    t = [get("/health") for _ in range(45)]
    return dict(median=st.median(t), best_of_3=min(st.median(t[i:i + 15]) for i in (0, 15, 30)), most=max(t))
def work(k, n): t = [get(f"/work.php?n={n}") for _ in range(k)]; return dict(median=st.median(t), best=min(t), most=max(t))
def spinning(): return sum(" spin" in l for l in sh("docker", "top", name, "-eo", "pid,args").splitlines())
n = 20000
for _ in range(4): n = max(100, int(n * 100 / st.median(get(f"/work.php?n={n}") for _ in range(7))))
print(json.dumps(dict(mode=mode, work_n=n)), flush=True)
for run in range(runs):
    row = dict(run=run, load=open("/proc/loadavg").read().split()[0], quiet_health=health(), quiet_work=work(7, n))
    b = sp.Popen(["docker", "exec", "-u", "www-data", name, "php", "/var/www/html/pages/hostile.php", "burn", "32", "20"], stdout=sp.DEVNULL, stderr=sp.DEVNULL); t0 = time.monotonic()
    row["at"] = []
    for at in (0.5, 1.5, 4):
        time.sleep(max(0, at - (time.monotonic() - t0))); s = spinning(); h = health(); row["at"].append(dict(at=at, spinning=s, **h))
    row["burn_work"] = work(3, n); row["ended_at"] = time.monotonic() - t0; row["burning_still"] = b.poll() is None
    b.wait(); print(json.dumps(row), flush=True)
sh("docker", "rm", "-fv", name)
