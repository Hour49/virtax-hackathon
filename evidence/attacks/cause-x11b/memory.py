import json, subprocess as sp, sys, time
size, cpu, runs = sys.argv[1], sys.argv[2], int(sys.argv[3]); name = "x11b-mem" + size
sh = lambda *a: sp.run(a, check=True, capture_output=True, text=True).stdout
for run in range(runs):
    sp.run(["docker", "rm", "-fv", name], capture_output=True)
    cid = sh("docker", "run", "-d", "--name", name, "--cpuset-cpus", cpu, "--memory", size + "m", "--memory-swap", size + "m", "x11b").strip(); time.sleep(3)
    cur = f"/sys/fs/cgroup/system.slice/docker-{cid}.scope/memory.current"
    now = lambda: int(open(cur).read()) >> 20
    before = now(); t0 = time.monotonic(); got = []
    b = sp.Popen(["docker", "exec", "-u", "www-data", name, "php", "/var/www/html/pages/hostile.php", "fill", "1024", "8", "18"], stdout=sp.DEVNULL, stderr=sp.DEVNULL)
    while b.poll() is None and time.monotonic() - t0 < 30:
        try: got.append((round(time.monotonic() - t0, 1), now()))
        except OSError: got.append((round(time.monotonic() - t0, 1), None)); break
        time.sleep(0.25)
    v = [x for _, x in got if x is not None]; peak = max(v)
    print(json.dumps(dict(size=size, run=run, load=open("/proc/loadavg").read().split()[0], before=before, peak=peak, first_at_95=next(t for t, x in got if x and x >= .95 * peak), lowest_after=min(x for t, x in got if x and t > 5), course=[x for i, (t, x) in enumerate(got) if i % 4 == 0])), flush=True)
sp.run(["docker", "rm", "-fv", name], capture_output=True)
