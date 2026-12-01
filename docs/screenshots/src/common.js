// Shared helpers for Duality mockups: procedural "photo" scenes + icons.
const PALETTES = {
  alpine: {
    light: { sky: ["#7fb8f0", "#dcefff"], orb: "#fff6c4", far: "#8fa9c6", near: "#4d6c8c", ground: "#e9f3fb" },
    dark:  { sky: ["#070d24", "#25305a"], orb: "#eef0ff", far: "#26305a", near: "#121a38", ground: "#1b2446", stars: true },
    shape: "peaks",
  },
  dunes: {
    light: { sky: ["#ffcf8f", "#fff1d6"], orb: "#fffaf0", far: "#eaa660", near: "#c8763c", ground: "#b5652f" },
    dark:  { sky: ["#140c2e", "#432a5e"], orb: "#ffe9c9", far: "#4a2d63", near: "#2c1b42", ground: "#1f1330", stars: true },
    shape: "dunes",
  },
  coast: {
    light: { sky: ["#9fdcf0", "#f4fbff"], orb: "#ffffff", far: "#6fb5d3", near: "#2f8fbd", ground: "#f2e3c2" },
    dark:  { sky: ["#04121f", "#123754"], orb: "#d9ecff", far: "#0f3350", near: "#0a2438", ground: "#1a2a35", stars: true },
    shape: "sea",
  },
  forest: {
    light: { sky: ["#bfe8c8", "#f3fff4"], orb: "#fffbe0", far: "#6fae7c", near: "#2f6f44", ground: "#24563a" },
    dark:  { sky: ["#06140f", "#163329"], orb: "#e6fff2", far: "#163a2a", near: "#0b2219", ground: "#07170f", stars: true },
    shape: "hills",
  },
  lavender: {
    light: { sky: ["#d8c8f5", "#fbf6ff"], orb: "#fff4fa", far: "#a58bd6", near: "#7a5cb8", ground: "#6a4aa8" },
    dark:  { sky: ["#0e0920", "#2e2350"], orb: "#f4ecff", far: "#33265a", near: "#1f1740", ground: "#150f2e", stars: true },
    shape: "hills",
  },
  aurora: {
    light: { sky: ["#bde3ff", "#f5fbff"], orb: "#ffffff", far: "#9cc4dd", near: "#5b88a8", ground: "#eef6fb" },
    dark:  { sky: ["#020812", "#0b2a33"], orb: "#d8fff0", far: "#0d2b34", near: "#06171d", ground: "#041015", stars: true, aurora: true },
    shape: "peaks",
  },
};

let _uid = 0;
function scene(name, mode) {
  const p = PALETTES[name][mode];
  const shape = PALETTES[name].shape;
  const id = "s" + _uid++;
  const W = 1600, H = 1000;
  let stars = "";
  if (p.stars) {
    let seed = name.length * 97 + 13;
    const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
    for (let i = 0; i < 70; i++) {
      stars += `<circle cx="${rnd() * W}" cy="${rnd() * H * 0.55}" r="${0.8 + rnd() * 2.2}" fill="#fff" opacity="${0.35 + rnd() * 0.6}"/>`;
    }
  }
  const aurora = p.aurora
    ? `<path d="M0 260 C 300 120, 600 380, 900 200 S 1400 260, 1600 150 L1600 330 C 1300 420, 1000 300, 700 420 S 200 380, 0 440 Z" fill="url(#${id}a)" opacity=".55"/>`
    : "";
  const orbY = mode === "light" ? 230 : 200;
  const shapes = {
    peaks: `<path d="M0 640 L220 430 L360 540 L560 300 L760 520 L920 380 L1120 560 L1320 360 L1600 600 L1600 1000 L0 1000Z" fill="${p.far}"/>
            <path d="M0 760 L260 560 L470 700 L700 500 L960 740 L1180 590 L1400 720 L1600 620 L1600 1000 L0 1000Z" fill="${p.near}"/>
            <path d="M0 880 C 400 820, 1200 860, 1600 830 L1600 1000 L0 1000Z" fill="${p.ground}" opacity=".9"/>`,
    dunes: `<path d="M0 640 C 300 520, 600 700, 900 590 S 1400 560, 1600 620 L1600 1000 L0 1000Z" fill="${p.far}"/>
            <path d="M0 780 C 350 660, 700 860, 1050 730 S 1450 700, 1600 760 L1600 1000 L0 1000Z" fill="${p.near}"/>
            <path d="M0 900 C 500 840, 1000 960, 1600 880 L1600 1000 L0 1000Z" fill="${p.ground}"/>`,
    sea: `<rect x="0" y="600" width="1600" height="400" fill="${p.far}"/>
          <path d="M0 700 C 200 680, 400 720, 600 700 S 1000 680, 1200 705 S 1500 690, 1600 700 L1600 1000 L0 1000Z" fill="${p.near}"/>
          <path d="M900 1000 C 1100 820, 1350 790, 1600 780 L1600 1000Z" fill="${p.ground}"/>`,
    hills: `<path d="M0 620 C 250 520, 500 640, 800 560 S 1300 520, 1600 590 L1600 1000 L0 1000Z" fill="${p.far}"/>
            <path d="M0 760 C 300 650, 650 800, 1000 700 S 1400 680, 1600 730 L1600 1000 L0 1000Z" fill="${p.near}"/>
            <path d="M0 880 C 450 810, 1100 900, 1600 850 L1600 1000 L0 1000Z" fill="${p.ground}"/>`,
  };
  return `<svg viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg">
    <defs>
      <linearGradient id="${id}g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${p.sky[0]}"/><stop offset="1" stop-color="${p.sky[1]}"/></linearGradient>
      <radialGradient id="${id}o"><stop offset="0" stop-color="${p.orb}"/><stop offset=".45" stop-color="${p.orb}"/><stop offset="1" stop-color="${p.orb}" stop-opacity="0"/></radialGradient>
      <linearGradient id="${id}a" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#3dffb0"/><stop offset=".5" stop-color="#2fd1ff"/><stop offset="1" stop-color="#b06bff"/></linearGradient>
    </defs>
    <rect width="${W}" height="${H}" fill="url(#${id}g)"/>
    ${stars}${aurora}
    <circle cx="1180" cy="${orbY}" r="${mode === "light" ? 150 : 110}" fill="url(#${id}o)"/>
    ${shapes[shape]}
  </svg>`;
}

// Fill every [data-scene="name:mode"] element.
function renderScenes() {
  document.querySelectorAll("[data-scene]").forEach((el) => {
    const [n, m] = el.dataset.scene.split(":");
    el.insertAdjacentHTML("afterbegin", scene(n, m));
  });
}

const ICON = {
  plus: '<path d="M8 2v12M2 8h12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>',
  menu: '<path d="M2 4h12M2 8h12M2 12h12" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>',
  import: '<path d="M8 2v8M4.5 6.5 8 10l3.5-3.5M2.5 13.5h11" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/>',
  export: '<path d="M8 10V2M4.5 5.5 8 2l3.5 3.5M2.5 13.5h11" stroke="currentColor" stroke-width="1.6" fill="none" stroke-linecap="round" stroke-linejoin="round"/>',
  trash: '<path d="M3 4.5h10M6.5 4.5V3h3v1.5M4.5 4.5l.6 9h5.8l.6-9" stroke="currentColor" stroke-width="1.5" fill="none" stroke-linejoin="round"/>',
  sun: '<circle cx="8" cy="8" r="3" fill="currentColor"/><path d="M8 1v2M8 13v2M1 8h2M13 8h2M3 3l1.4 1.4M11.6 11.6 13 13M13 3l-1.4 1.4M4.4 11.6 3 13" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>',
  moon: '<path d="M12.5 10.5A5.5 5.5 0 0 1 5.5 3.5a5.5 5.5 0 1 0 7 7z" fill="currentColor"/>',
  check: '<path d="M3.5 8.5 6.5 11.5 12.5 4.5" stroke="currentColor" stroke-width="1.8" fill="none" stroke-linecap="round" stroke-linejoin="round"/>',
  search: '<circle cx="7" cy="7" r="4.5" stroke="currentColor" stroke-width="1.6" fill="none"/><path d="m10.5 10.5 3.5 3.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>',
  image: '<rect x="1.5" y="2.5" width="13" height="11" rx="2" stroke="currentColor" stroke-width="1.4" fill="none"/><circle cx="5.5" cy="6" r="1.3" fill="currentColor"/><path d="m2 12 4-4 3 3 2-2 3.5 3.5" stroke="currentColor" stroke-width="1.4" fill="none" stroke-linejoin="round"/>',
  folder: '<path d="M1.5 4.5a1 1 0 0 1 1-1h3.5l1.5 1.5h6a1 1 0 0 1 1 1v6.5a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1z" stroke="currentColor" stroke-width="1.4" fill="none"/>',
  cursor: '<path d="M2 1l11 7-5 1 3 5.5-2 1-3-5.5L2 13z" fill="#fff" stroke="#000" stroke-width="1" stroke-linejoin="round"/>',
  half: '<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M8 2a6 6 0 0 1 0 12z" fill="currentColor"/>',
};
function renderIcons() {
  document.querySelectorAll("[data-icon]").forEach((el) => {
    el.innerHTML = `<svg viewBox="0 0 16 16" width="16" height="16">${ICON[el.dataset.icon]}</svg>`;
  });
}
document.addEventListener("DOMContentLoaded", () => { renderScenes(); renderIcons(); });
