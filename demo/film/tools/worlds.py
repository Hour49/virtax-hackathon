#!/usr/bin/env python3
"""worlds.py STORY.json HOOK.html OUT.html: the update's scene, played through run 16's ledger step by step.
The five worlds are those of step 115 (Mira's second try), and the script refuses another step. The far picture is the
opening's picture at its end. Numbers come from STORY.json (the website's story.py, from the ledger)."""
import json, pathlib, re, sys
story, hook, out = sys.argv[1:4]
AT = 115
h = open(hook).read()
d = json.load(open(story))
m = d['update']['machines']
assert len(m) == 168
so_far = [x for x in m if x['from'] <= AT]
alive = [x for x in so_far if x['to'] is None or x['to'] > AT]
worlds = [x for x in alive if x['world']]
assert (len(so_far), len(alive), len(worlds)) == (86, 16, 10), (len(so_far), len(alive), len(worlds))
roles = [x['role'] for x in worlds if x['what'] == 'app']
assert roles == ['old', 'old', 'old+wish', 'new', 'new+wish'] and {x['whose'] for x in worlds} == {'mira'}, roles
verdict = d['update']['people']['mira']
assert verdict['how'] == 'rebuilt' and verdict['asked_the_owner'] is True

# --- the far picture ------------------------------------------------------------------------------------------------
def between(a, b):
    return h[h.index(a):h.index(b)]
tree = between('      <svg id="hk-tree"', '      <div class="wt-strip" id="hk-strip-elia"')
wins = between('    <div class="wt-win" id="hk-win-elia"', '    <div id="hk-earth"')
under = between('      <svg id="hk-under"', '      <div class="wt-m hk-m" id="hk-m-elia"')
tiles = between('      <div class="wt-m hk-m" id="hk-m-elia"', '      <!-- our server lies right under the ground line')
under = re.sub(r'\n\s*<text x="150" y="471".*?</text>\n\s*<text x="1770" y="471".*?</text>', '', under, flags=re.S)
under = re.sub(r' data-grows="[^"]+"', '', under)
a = under.index('        <!-- what a person saves'); b = under.index('      </svg>')
under = under[:a] + under[b:]
old = '        <path class="wt-wood" data-w="64,24"'
assert under.count(old) == 1
under = under.replace(old, '''        <path class="wt-wood" data-w="16,7" data-fill="#f08aa6" d="M974 22 C 1040 130 1330 40 1424 124" />
        <path class="wt-wood" data-w="9,5" data-fill="#f08aa6" d="M1424 330 C 1418 430 1110 350 976 438" />
''' + old)
tiles += '''      <div class="wt-m hk-m" id="hk-m-iona" style="left: 1316px; background: var(--iona)">
        <div><img src="assets/pages/run16/parent-1-before.png" alt="" /></div>
        <b>Iona’s version</b>
      </div>
'''
wins = wins.replace('class="wt-win" id="hk-win-', 'class="wt-win wf-sunk" id="hk-win-')
far = ('      <div class="wt-above" style="transform: translateY(-680px)">\n' + tree + '      </div>\n'
       '      <div style="position: absolute; left: 0; top: 0; width: 1920px; height: 250px; overflow: hidden">\n' + wins + '      </div>\n'
       '      <div class="wt-above" style="transform: translateY(250px)">\n' + under + tiles + '      </div>\n').replace('hk-', 'wf-')
assert far.count('class="wt-m wf-m"') == 5 and 'wt-leaves' in far

# --- the five worlds ------------------------------------------------------------------------------------------------
cols = [(250, 'old', 'everyone', 'teacher-2-before'), (606, 'old again', 'everyone', 'teacher-2-before'),
        (962, 'old + wish', 'mira', 'teacher-1-before'), (1318, 'new', 'everyone', 'teacher-2-after'),
        (1674, 'new + wish', 'mira', 'teacher-1-after')]
svg, html = [], []
for cx, name, whose, page in cols:
    svg.append(f'        <path class="wt-wood" data-grows="wd-rope-{cols.index((cx, name, whose, page)) + 1}" data-w="13,6" data-fill="#6fb1f7" d="M800 372 C 800 420 {cx} 392 {cx} 446" />')
for i, (cx, name, whose, page) in enumerate(cols):
    svg.append(f'''        <g id="wd-world-{i + 1}">
          <rect x="{cx - 164}" y="442" width="328" height="356" rx="30" fill="#2a2e55" />
          <text x="{cx}" y="484" font-size="30" font-weight="700" fill="#eceffa" text-anchor="middle">{name}</text>
          <path d="M{cx} 690 V722" stroke="#6fb1f7" stroke-width="7" />
          <path d="M{cx - 104} 728 V760 A104 16 0 0 0 {cx + 104} 760 V728 Z" fill="#6fb1f7" />
          <ellipse cx="{cx}" cy="728" rx="104" ry="16" fill="#6fb1f7" stroke="#2a2e55" stroke-width="4" />
        </g>''')
    html.append(f'      <div class="wd-m" id="wd-m-{i + 1}" style="left: {cx - 144}px; background: var(--{whose})">'
                f'<div><img src="assets/pages/run16/{page}.png" alt="" /></div></div>')
# what the run stored about this comparison: its verdict, and that the owner was asked
svg.append('''        <g id="wd-twice">
          <path d="M92 816 V826 H764 V816" stroke="#b3b9da" stroke-width="3" />
          <text x="428" y="856" font-size="26" fill="#b3b9da" text-anchor="middle">the same app twice: what differs is noise</text>
        </g>
        <g id="wd-verdict">
          <text x="1674" y="840" font-size="28" font-weight="700" fill="#f2b134" text-anchor="middle">looks different</text>
          <text x="1674" y="872" font-size="26" fill="#eceffa" text-anchor="middle">so the owner is asked</text>
        </g>''')

# --- every machine of the update, in the order of the ledger ----------------------------------------------------------
col = {'elia': '#5cc8a8', 'mira': '#f2b134', 'cai': '#a394f2', 'iona': '#f08aa6', 'everyone': '#f4f7f8', 'database': '#6fb1f7'}
marks = [[x['from'], x['to'] or 0, x['whose'], {'database': 'd', 'app': 'a', 'workspace': 'w'}[x['what']]] for x in m]
last = max(max(a, b) for a, b, _, _ in marks)
removed = sum(1 for a, b, _, _ in marks if b)
assert removed == d['update']['removed'] == 162, removed

NL = '\n'
open(out, 'w').write(f'''<!-- "Behind it": the update of run 16 below the ground line, played through that run's ledger
     (evidence/golden-2/results/golden-2-2026-12-25-072530.ledger). The band is its 168 machines in the ledger's order:
     a mark fills at the step at which its machine was made, and is an outline again at the step at which it was
     removed. The count is the number made so far, and how many of them run. The picture stops at step {AT}:
     {len(so_far)} made, {len(alive)} running, and ten of those are the five worlds in which Mira's second try is compared.
     The verdict under them is that run's ("looks_different", and the owner was asked). The small picture at the upper
     left is the opening's picture, further away. Written by tools/worlds.py from the story.json that the website's
     branch reads from that ledger: change the script, not this file. -->
<template>
  <style>
    #root {{
      position: absolute;
      inset: 0;
    }}
    #wd-ground {{
      top: 90px;
    }}
    #wd-in {{
      position: absolute;
      left: 0;
      top: -98px;
      width: 1920px;
      height: 1080px;
    }}
    #wd-far {{
      position: absolute;
      left: 0;
      top: 0;
      width: 1920px;
      height: 1080px;
    }}
    .wf-m {{
      top: 120px;
    }}
    .wf-sunk {{
      top: 50px;
    }}
    .wd-m {{
      position: absolute;
      top: 498px;
      width: 288px;
      height: 192px;
      padding: 10px;
      border-radius: 26px;
    }}
    .wd-m div {{
      height: 172px;
      border-radius: 17px;
      overflow: hidden;
      background: #fff;
    }}
    .wd-m img {{
      display: block;
      width: 268px;
    }}
    #wd-line {{
      position: absolute;
      left: 1040px;
      top: 122px;
      font-size: 66px;
      font-weight: 700;
      line-height: 1.04;
      letter-spacing: -0.025em;
    }}
    #wd-count {{
      position: absolute;
      left: 1040px;
      top: 268px;
      font-size: 32px;
      font-weight: 500;
      line-height: 1.2;
      color: var(--on-earth-quiet);
    }}
    #wd-count b {{
      font-size: 84px;
      font-weight: 700;
      letter-spacing: -0.03em;
      color: var(--on-earth);
    }}
  </style>
  <div id="root" class="wt-scene" data-composition-id="worlds" data-width="1920" data-height="1080">
    <div id="wd-ground" class="wt-earth">
      <div id="wd-in">
        <svg id="wd-under" width="1920" height="1080" viewBox="0 0 1920 1080" fill="none" stroke-linecap="round" stroke-linejoin="round">
          <rect x="0" y="98" width="1920" height="24" fill="#2a2e55" />
          <!-- the snapshot of the running database: an outline alone -->
          <g id="wd-snapshot">
            <path d="M432 322 C 520 350 620 350 712 334" stroke="#6fb1f7" stroke-width="5" stroke-dasharray="2 12" />
            <path d="M722 316 V362 A78 14 0 0 0 878 362 V316" stroke="#6fb1f7" stroke-width="4" stroke-dasharray="12 8" />
            <ellipse cx="800" cy="316" rx="78" ry="14" stroke="#6fb1f7" stroke-width="4" stroke-dasharray="12 8" />
            <text x="800" y="286" font-size="26" font-weight="700" fill="#eceffa" text-anchor="middle">the snapshot</text>
          </g>
{NL.join(svg)}
          <g id="wd-band"></g>
        </svg>
{NL.join(html)}
        <div id="wd-line">
          <div class="wd-w">Five worlds.</div>
          <div class="wd-w">The same day in each.</div>
        </div>
        <div id="wd-count"><b id="wd-n">{len(so_far)}</b> of 168 machines so far, <span id="wd-run">{len(alive)}</span> running</div>
        <div id="wd-far" style="transform: translate(20px, 8px) scale(0.36); transform-origin: 0 0">
{far}        </div>
      </div>
    </div>
    <div class="wt-origin">replay · run 16, 25 December 2026 · its ledger, up to step {AT} of {last} · the pages are stored ones of that run · a drawing</div>
    <div class="wt-view behind"><i></i>behind it</div>
  </div>
  <script>
    (() => {{
      WT.grow("#wf-tree, #wf-under, #wd-under");
      const tl = gsap.timeline({{ paused: true }});
      const S = WT.said("worlds");
      const END = WT.length("worlds");
      const made = document.getElementById("wd-n");
      const running = document.getElementById("wd-run");
      const band = WT.band(document.getElementById("wd-band"), 902);
      const show = (step) => {{
        const count = band(step);
        made.textContent = count.made;
        running.textContent = count.running;
      }};
      const clock = {{ step: 0 }};
      show(0);
      // "On forks of it, every wish meets the new release": the ledger runs, up to the step of these five worlds,
      // and the worlds come while it runs.
      tl.fromTo("#wd-count", {{ opacity: 0 }}, {{ opacity: 1, duration: 0.25 }}, 0.1);
      tl.fromTo(clock, {{ step: 0 }}, {{ step: {AT}, duration: S.f1.end - 0.5, ease: "power1.inOut", onUpdate: () => show(Math.floor(clock.step)) }}, 0.15);
      // "The same day is played in five worlds."
      tl.fromTo(".wd-w", {{ opacity: 0, filter: "blur(6px)" }}, {{ opacity: 1, filter: "blur(0px)", duration: 0.22, stagger: 0.4, ease: "power2.out" }}, S.f2.at);
      [1, 2, 3, 4, 5].forEach((n, i) => {{
        const at = S.f1.at + 0.1 + i * 0.22;
        tl.to("#wd-rope-" + n, {{ strokeDashoffset: 0, duration: 0.5, ease: "power2.out" }}, at);
        tl.fromTo("#wd-world-" + n, {{ opacity: 0, y: -40 }}, {{ opacity: 1, y: 0, duration: 0.5, ease: "back.out(1.4)" }}, at + 0.25);
        tl.fromTo("#wd-m-" + n, {{ opacity: 0, y: -40 }}, {{ opacity: 1, y: 0, duration: 0.5, ease: "back.out(1.4)" }}, at + 0.25);
      }});
      // "The old app runs twice: what differs there is noise."
      tl.fromTo("#wd-twice", {{ opacity: 0 }}, {{ opacity: 1, duration: 0.3 }}, S.f3.at + 0.2);
      tl.fromTo("#wd-m-1, #wd-m-2", {{ scale: 1 }}, {{ scale: 1.04, duration: 0.2, yoyo: true, repeat: 1, ease: "power1.inOut", immediateRender: false }}, S.f3.at + 0.3);
      tl.fromTo("#wd-verdict", {{ opacity: 0 }}, {{ opacity: 1, duration: 0.3 }}, S.f3.end + 0.4);
      tl.fromTo("#wd-m-5", {{ scale: 1 }}, {{ scale: 1.04, duration: 0.2, yoyo: true, repeat: 1, ease: "power1.inOut", immediateRender: false }}, S.f3.end + 0.4);
      tl.set({{}}, {{}}, END);
      window.__timelines["worlds"] = tl;
    }})();
  </script>
</template>
''')
run = pathlib.Path(out).resolve().parent.parent / 'assets' / 'run16.js'
run.write_text('// Written by tools/worlds.py from the story.json that the website reads from the ledger of the update run of\n'
               '// 25 December 2026 (golden-2-2026-12-25-072530): its 168 machines in the ledger\'s order, each with the step at which\n'
               '// it was made, the step at which it was removed (0: it is still there), whose it is, and what it is\n'
               '// (d database, a app, w workspace).\n'
               'window.RUN16 = ' + json.dumps({'steps': last, 'marks': marks}, separators=(',', ':')) + ';\n')
print('written', out, 'and', run)
