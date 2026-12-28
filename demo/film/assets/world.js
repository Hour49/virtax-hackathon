// The shapes that every scene shares. Nothing here reads a clock or a random number: the same frame is the same picture.
window.WT = (() => {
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
      leaf.setAttribute("fill", colours[whose]);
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
        path.dataset.line = line;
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

  // Points along the line that a piece of wood was drawn from, for something that travels on it.
  const along = (path, count) => {
    const line = document.createElementNS("http://www.w3.org/2000/svg", "path");
    line.setAttribute("d", path.dataset.line);
    const total = line.getTotalLength();
    const points = [];
    for (let i = 0; i <= count; i++) {
      const p = line.getPointAtLength((total * i) / count);
      points.push({ x: Math.round(p.x * 10) / 10, y: Math.round(p.y * 10) / 10 });
    }
    return points;
  };

  return { colours, grow, along };
})();
