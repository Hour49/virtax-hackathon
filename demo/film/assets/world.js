// The shapes that every scene shares. Nothing here reads a clock or a random number: the same frame is the same picture.
window.WT = (() => {
  const shared = ["#cfe6b0", "#bcdc9b", "#dcedc4"];
  const colours = { elia: "#5cc8a8", mira: "#f2b134", cai: "#a394f2", iona: "#f08aa6", everyone: "#f4f7f8", database: "#6fb1f7" };

  // A path with data-w="from,to" becomes a shape that is wide at its beginning and narrow at its end, as wood is.
  const wood = (path) => {
    const [w0, w1] = path.dataset.w.split(",").map(Number);
    const total = path.getTotalLength();
    const left = [];
    const right = [];
    const steps = 48;
    for (let i = 0; i <= steps; i++) {
      const at = (total * i) / steps;
      const p = path.getPointAtLength(at);
      const a = path.getPointAtLength(Math.max(0, at - 1));
      const b = path.getPointAtLength(Math.min(total, at + 1));
      const len = Math.hypot(b.x - a.x, b.y - a.y) || 1;
      const nx = -(b.y - a.y) / len;
      const ny = (b.x - a.x) / len;
      const half = (w0 + ((w1 - w0) * i) / steps) / 2;
      left.push((p.x + nx * half).toFixed(1) + " " + (p.y + ny * half).toFixed(1));
      right.push((p.x - nx * half).toFixed(1) + " " + (p.y - ny * half).toFixed(1));
    }
    return "M" + left.join("L") + "L" + right.reverse().join("L") + "Z";
  };

  // Leaves along a branch with data-leaf="whose". The numbers come from a fixed seed.
  const leaves = (path, into, next) => {
    const whose = path.dataset.leaf;
    const total = path.getTotalLength();
    const count = whose === "everyone" ? 9 : 11;
    for (let i = 0; i < count; i++) {
      const at = total * (0.3 + (0.7 * (i + next() * 0.6)) / count);
      const p = path.getPointAtLength(Math.min(total, at));
      const q = path.getPointAtLength(Math.min(total, at + 2));
      const along = (Math.atan2(q.y - p.y, q.x - p.x) * 180) / Math.PI;
      const turn = along + (i % 2 ? 1 : -1) * (48 + next() * 30);
      const size = 15 + next() * 9;
      const leaf = document.createElementNS("http://www.w3.org/2000/svg", "path");
      leaf.setAttribute(
        "d",
        `M0 0 C ${size * 0.5} ${-size * 0.7} ${size * 1.5} ${-size * 0.7} ${size * 2.1} 0 C ${size * 1.5} ${size * 0.7} ${size * 0.5} ${size * 0.7} 0 0 Z`,
      );
      leaf.setAttribute("transform", `translate(${p.x.toFixed(1)} ${p.y.toFixed(1)}) rotate(${turn.toFixed(1)})`);
      // the shared app's leaves are light green, three tones in turn (the website's tokens.json, "leaves")
      leaf.setAttribute("fill", whose === "everyone" ? shared[i % 3] : colours[whose]);
      leaf.setAttribute("stroke", "#1b2340");
      leaf.setAttribute("stroke-width", "3");
      into.appendChild(leaf);
    }
  };

  // Call once for a scene, with a selector for its drawings.
  const grow = (selector) => {
    let seed = 20261228;
    const next = () => {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      return seed / 4294967296;
    };
    document.querySelectorAll(selector).forEach((svg) => {
      const into = svg.querySelector(".wt-leaves");
      svg.querySelectorAll(".wt-wood").forEach((path) => {
        if (path.dataset.leaf && into) leaves(path, into, next);
        const line = path.getAttribute("d");
        const widest = Math.max(...path.dataset.w.split(",").map(Number));
        path.setAttribute("d", wood(path));
        path.setAttribute("fill", path.dataset.fill);
        // data-grows="id": the wood is seen only as far as the line #id is drawn (stroke-dashoffset from 1 to 0).
        if (path.dataset.grows) {
          const mask = document.createElementNS("http://www.w3.org/2000/svg", "mask");
          mask.setAttribute("id", path.dataset.grows + "-mask");
          mask.setAttribute("maskUnits", "userSpaceOnUse");
          mask.setAttribute("x", "0");
          mask.setAttribute("y", "0");
          mask.setAttribute("width", "1920");
          mask.setAttribute("height", "1080");
          const drawn = document.createElementNS("http://www.w3.org/2000/svg", "path");
          drawn.setAttribute("id", path.dataset.grows);
          drawn.setAttribute("d", line);
          drawn.setAttribute("pathLength", "1");
          drawn.setAttribute("fill", "none");
          drawn.setAttribute("stroke", "#fff");
          drawn.setAttribute("stroke-width", String(widest + 14));
          drawn.setAttribute("stroke-linecap", "round");
          drawn.setAttribute("stroke-dasharray", "1");
          drawn.setAttribute("stroke-dashoffset", "1");
          mask.appendChild(drawn);
          svg.insertBefore(mask, svg.firstChild);
          path.setAttribute("mask", "url(#" + path.dataset.grows + "-mask)");
        }
      });
    });
  };

  // When the sentences of a scene are said: { id: { at, end } }, in seconds of that scene (assets/film.js).
  const said = (scene) => window.FILM.scenes[scene].said;
  const length = (scene) => window.FILM.scenes[scene].length;

  // The phases, with the names of the one explanation (.agents/reports/the-phases.md). "Checking your wish" is one of them
  // only when the film's setting says that the wish itself is checked.
  const parts = () => ({
    wish: ["A wish", ["Ask", ...(window.FILM.with.okay ? ["Checking your wish"] : []), "The test first", "Build", "Try", "Keep"]],
    update: ["An update", ["Copy", "Move", "Compare", "Decide", "Switch"]],
  });

  // The row that says where we are: the part's name, then its phases with their numbers, the one that is on now lit.
  // `row` is an empty element with the class wt-phases, `part` is "wish" or "update", and the seconds come from the
  // sentences that begin a phase in this scene (assets/film.js). A phase before the scene's first one is done. In a
  // scene without such a sentence, `standing` is the phase that is on from its first frame to its last, and without
  // it none has begun yet.
  const phases = (tl, row, part, scene, standing) => {
    const [title, names] = parts()[part];
    const on = window.FILM.scenes[scene].phases;
    const first = names.indexOf(on.length ? on[0][0] : standing);
    row.innerHTML =
      `<b>${title}</b>` +
      names
        .map((name, i) => {
          const lit = !on.length && i === first;
          return `<span style="opacity: ${lit ? 1 : i < first ? 0.7 : 0.38}"><i${lit ? ' style="transform: none"' : ""}></i>${i + 1} ${name}</span>`;
        })
        .join("");
    const spans = [...row.querySelectorAll("span")];
    on.forEach(([name, at], k) => {
      const span = spans[names.indexOf(name)];
      const from = Math.max(at - 0.15, 0.001);
      tl.to(span, { opacity: 1, duration: 0.25, ease: "power2.out" }, from);
      tl.fromTo(span.querySelector("i"), { scaleX: 0 }, { scaleX: 1, duration: 0.3, ease: "power2.out" }, from);
      if (on[k + 1]) {
        tl.to(span, { opacity: 0.7, duration: 0.25, ease: "power2.in" }, on[k + 1][1] - 0.4);
        tl.to(span.querySelector("i"), { opacity: 0, duration: 0.25, ease: "power2.in" }, on[k + 1][1] - 0.4);
      }
    });
  };

  // A drawing that is a function of one number (the one tree, the one diagram): `into` is an <svg> or a <g>, and
  // `picture(p)` gives its inside. It returns to(p, at, duration): the number moves on the timeline, and every frame
  // draws the picture of the number that it has then, whichever way the film is wound.
  const draw = (tl, into, picture, from = 0) => {
    const now = { p: from };
    let shown = null;
    const show = () => {
      if (now.p === shown) return;
      shown = now.p;
      into.innerHTML = picture(now.p);
    };
    const before = tl.eventCallback("onUpdate");
    tl.eventCallback("onUpdate", () => {
      if (before) before();
      show();
    });
    show();
    return (p, at, duration, ease = "power1.inOut") => tl.to(now, { p, duration, ease }, at);
  };

  // The one tree and the one diagram as the film shows them: with the film's two settings, and about Mira.
  const tree = (p) => window.ONE_TREE.oneTree(p, { shared: window.FILM.with.shared, okay: window.FILM.with.okay, name: "Mira" });
  const diagram = (state, p) => window.ONE_DIAGRAM.oneDiagram(state, p, { okay: window.FILM.with.okay, name: "Mira" });

  return { grow, said, length, parts, phases, draw, tree, diagram };
})();
