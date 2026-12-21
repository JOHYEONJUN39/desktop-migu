// Small pictures for the drawn desktops, on a 20 by 20 grid. They only stand
// in for the ones the two systems use.
const draw = (body, extra = "") => `<svg viewBox="0 0 20 20" aria-hidden="true"${extra}>${body}</svg>`;
const line = (d) => `<path class="line" d="${d}"/>`;
const fill = (d, color = "currentColor") => `<path fill="${color}" d="${d}"/>`;
const ring = (x, y, r) => `<circle class="line" cx="${x}" cy="${y}" r="${r}"/>`;
const dot = (x, y, r, color = "currentColor") => `<circle fill="${color}" cx="${x}" cy="${y}" r="${r}"/>`;

const petals = (colors) => colors.map((color, i) =>
  `<ellipse cx="10" cy="6" rx="2.1" ry="3.4" fill="${color}" transform="rotate(${(i * 360) / colors.length} 10 10)"/>`).join("");

// The tiles of System Settings: their color, and what is on them.
const BLUE = "#0a7bf5";
const GRAY = "#8e8e93";
const TILES = {
  wifi: [BLUE, line("M3.5 8.2a9.2 9.2 0 0 1 13 0M6 11a5.7 5.7 0 0 1 8 0") + dot(10, 14.2, 1.6)],
  bluetooth: [BLUE, line("m6.3 6.8 7 6.2-3.3 3V4l3.3 3-7 6.2")],
  network: [BLUE, ring(10, 10, 6.3) + line("M3.7 10h12.6M10 3.7c-4 4-4 8.6 0 12.6M10 3.7c4 4 4 8.6 0 12.6")],
  battery: ["#34c759", line("M3.5 7.2h11v5.6h-11Z") + fill("M5 8.7h8v2.6H5ZM15.6 8.8h1.2v2.4h-1.2Z")],
  general: [GRAY, ring(10, 10, 5.2) + dot(10, 10, 1.6) + line("M10 3v2M10 15v2M3 10h2M15 10h2M5.1 5.1l1.4 1.4M13.5 13.5l1.4 1.4M14.9 5.1l-1.4 1.4M6.5 13.5l-1.4 1.4")],
  access: [BLUE, ring(10, 10, 6.6) + dot(10, 6.4, 1.2) + line("M6.4 8.6 10 9.3l3.6-.7M10 9.3v2.5l-1.7 3.2M10 11.8l1.7 3.2")],
  dock: ["#1d1d1f", line("M3.5 5h13v10h-13Z") + fill("M6 12h8v1.6H6Z")],
  display: [BLUE, dot(10, 10, 3) + line("M10 3.6v1.8M10 14.6v1.8M3.6 10h1.8M14.6 10h1.8M5.5 5.5l1.2 1.2M13.3 13.3l1.2 1.2M14.5 5.5l-1.2 1.2M6.7 13.3l-1.2 1.2")],
  menubar: [GRAY, line("M6.5 4.6h7a2.2 2.2 0 0 1 0 4.4h-7a2.2 2.2 0 0 1 0-4.4ZM6.5 11h7a2.2 2.2 0 0 1 0 4.4h-7a2.2 2.2 0 0 1 0-4.4Z") + dot(13.4, 6.8, 1.5) + dot(6.6, 13.2, 1.5)],
  wallpaper: ["#38b6dd", petals(["#fff", "#fff", "#fff", "#fff", "#fff", "#fff"]) + dot(10, 10, 1.7, "#38b6dd")],
  look: ["#1d1d1f", ring(10, 10, 5.8) + fill("M10 4.2a5.8 5.8 0 0 1 0 11.6Z")],
  siri: ["#1d1d1f", `<circle cx="10" cy="10" r="6" fill="none" stroke="#ff5f8f" stroke-width="1.5"/><path d="M4.6 11.4c3.4-5.4 7.4 2.6 10.8-2.8" fill="none" stroke="#4fc6f2" stroke-width="1.5"/>`],
  search: [GRAY, ring(9, 9, 4.2) + line("m12.2 12.2 3.6 3.6")],
  bell: ["#ff3b30", fill("M10 3.6c2.7 0 4.2 1.9 4.2 4.4 0 3.4 1.5 4 1.5 5.2H4.3c0-1.2 1.5-1.8 1.5-5.2 0-2.5 1.5-4.4 4.2-4.4ZM8.3 14.3h3.4a1.7 1.7 0 0 1-3.4 0Z")],
  sound: ["#ff2d55", fill("M4 8h2.6L10 5v10l-3.4-3H4Z") + line("M12 7.8a3.2 3.2 0 0 1 0 4.4M14 6a5.8 5.8 0 0 1 0 8")],
  focus: ["#5856d6", fill("M8.3 4a6.2 6.2 0 1 0 7.7 7.9A5.2 5.2 0 0 1 8.3 4Z")],
  time: ["#5856d6", line("M6 4h8M6 16h8M7 4c0 3.5 2 4.5 3 6-1 1.5-3 2.5-3 6M13 4c0 3.5-2 4.5-3 6 1 1.5 3 2.5 3 6")],
  lock: ["#1d1d1f", fill("M5.5 9h9v6.5h-9Z") + line("M7.3 9V7a2.7 2.7 0 0 1 5.4 0v2")],
  hand: [BLUE, line("M7 11V6.2M9.2 10V4.6M11.4 10V5M13.5 10.5V6.6") + fill("M6 10h8.5v1.5c0 3-1.5 5-4 5-2 0-3-1-4-2.6l-2-3.2c.7-.7 1.5-.5 2 .2Z")],
  touch: ["#f2f2f4", `<g fill="none" stroke="#ff3b5c" stroke-width="1.1" stroke-linecap="round"><path d="M4.8 8.5a5.5 5.5 0 0 1 10.4 0M5 12.5c.5-5.5 1.5-7 5-7s5 2.5 4.8 7M7.3 14.5c.7-5.5.7-6.5 2.7-6.5s2.6 2 2.3 6.5M10 10.5c0 2-.2 3.5-.6 5"/></g>`],
  users: [BLUE, dot(7.5, 7.5, 2) + dot(12.8, 7.5, 2) + fill("M3.5 14.5c0-2.5 1.7-4 4-4s3.5 1.5 3.5 4ZM12 14.5c0-1.5-.3-2.7-1-3.6.6-.3 1.2-.4 1.8-.4 2.2 0 3.7 1.5 3.7 4Z")],
  location: [BLUE, fill("M15.8 4.2 4 9.2l5.2 1.6 1.6 5.2Z")],
  calendar: ["#fff", `<path fill="#ff3b30" d="M0 0h20v6H0Z"/>${[8.5, 12, 15.5].map((y) => [5, 8.3, 11.7, 15].map((x) => dot(x, y, .9, "#6b6b70")).join("")).join("")}`],
  contacts: ["#b59a7c", dot(9.5, 8, 2.5) + fill("M4.5 15.5c0-3 2-4.5 5-4.5s5 1.5 5 4.5Z") + fill("M17 3h3v4.5h-3Z", "#ff9f0a") + fill("M17 8h3v4h-3Z", "#34c759")],
  reminders: ["#fff", dot(5, 6, 1.2, "#0a7bf5") + dot(5, 10, 1.2, "#ff3b30") + dot(5, 14, 1.2, "#ff9f0a") + `<path stroke="#b9b9be" stroke-width="1.2" d="M8 6h8M8 10h8M8 14h8"/>`],
  photos: ["#fff", petals(["#f7a928", "#f3d32c", "#7cc04a", "#39b2a4", "#4a8fe0", "#8a63c9", "#d9539a", "#ef5a4c"])],
  folder: ["#3fb0e8", fill("M4 6h4.2l1.3 1.5H16V14H4Z")],
  analytics: [BLUE, fill("M4.5 10h2v4.5h-2ZM7.6 6.5h2v8h-2ZM10.7 5h2v9.5h-2ZM13.8 8.5h2v6h-2Z")],
  ads: [BLUE, fill("M4 8h4l6.5-3v10L8 12H4ZM6 12.5h2l.8 3.5H6.8Z") + line("M16 8.5v3")],
  vault: [GRAY, line("M4 9.5 10 4.5l6 5M5.5 9v6.5h9V9") + ring(10, 11.5, 1.9)],
  accessories: [GRAY, line("M5.5 8h9a2 2 0 0 1 0 4h-9a2 2 0 0 1 0-4ZM7 10h6")],
  shield: [BLUE, line("M10 3.6c2 1.4 3.5 1.8 5.5 1.9 0 5-1.2 8.4-5.5 10.9-4.3-2.5-5.5-5.9-5.5-10.9 2-.1 3.5-.5 5.5-1.9Z") + fill("M10 3.6c2 1.4 3.5 1.8 5.5 1.9 0 5-1.2 8.4-5.5 10.9Z")],
};
export const tile = (name) => `<i class="tile" style="background:${TILES[name][0]}">${draw(TILES[name][1])}</i>`;

// Single line pictures, in the color of the text around them.
const LINES = {
  magnifier: ring(8.5, 8.5, 5) + line("m12.3 12.3 4.2 4.2"),
  back: line("M12.5 4 6.5 10l6 6"),
  next: line("m7.5 4 6 6-6 6"),
  down: line("m5 8 5 5 5-5"),
  updown: line("m6.5 8 3.5-3.5L13.5 8M6.5 12l3.5 3.5 3.5-3.5"),
  apps: line("M10 4 5 14M10 4l5 10M3.5 11.5h13M4 16l.7-1.3M16 16l-.7-1.3"),
  desktop: line("M3 4.5h14v11H3Z") + fill("M5.5 12h9v1.5h-9Z"),
  document: line("M5 3h6.5L15 6.5V17H5ZM11 3v4h4"),
  download: ring(10, 10, 7) + line("M10 6v7.5M7 10.7l3 3 3-3"),
  cloud: line("M6 15a3.5 3.5 0 0 1-.3-7 4.5 4.5 0 0 1 8.6-.5A3.8 3.8 0 0 1 14 15Z"),
  disk: line("M5.5 5h9l2.5 6v4H3v-4ZM3 11h14") + dot(14, 13, .9),
  grid: line("M4 4h4.5v4.5H4ZM11.5 4H16v4.5h-4.5ZM4 11.5h4.5V16H4ZM11.5 11.5H16V16h-4.5Z"),
  list: line("M4 5.5h.1M4 10h.1M4 14.5h.1M7.5 5.5H17M7.5 10H17M7.5 14.5H17"),
  columns: line("M3 4.5h14v11H3ZM7.7 4.5v11M12.3 4.5v11"),
  gallery: line("M3 4h14v8H3ZM3.5 15.5h.1M7.8 15.5h.1M12.1 15.5h.1M16.4 15.5h.1"),
  share: line("M7 8H5v9h10V8h-2M10 12V2.5M7 5.3l3-3 3 3"),
  tag: line("M9.5 3.5H16V10l-6.5 6.5L3 10Z") + dot(13, 6.5, 1.1),
  more: dot(5, 10, 1.3) + dot(10, 10, 1.3) + dot(15, 10, 1.3),
  controls: line("M6 4.5h8a2.5 2.5 0 0 1 0 5H6a2.5 2.5 0 0 1 0-5ZM6 11.5h8a2.5 2.5 0 0 1 0 5H6a2.5 2.5 0 0 1 0-5Z") + dot(14, 7, 1.5) + dot(6, 14, 1.5),
  up: line("M10 17V3.5M5 8.5l5-5 5 5"),
  left: line("M17 10H3.5M8.5 5l-5 5 5 5"),
  right: line("M3 10h13.5M11.5 5l5 5-5 5"),
  reload: line("M15.7 8A6.2 6.2 0 1 0 16 11.5M16 4v4h-4"),
  screen: line("M3 4h14v9.5H3ZM7 16.5h6M10 13.5v3"),
  plus: ring(10, 10, 7) + line("M10 7v6M7 10h6"),
  add: line("M10 4v12M4 10h12"),
  cut: ring(6.5, 14.5, 2.2) + ring(13.5, 14.5, 2.2) + line("m7.6 12.6 5.4-9.6M12.4 12.6 7 3"),
  copy: line("M7 3h8.5v10.5H7ZM7 5.5H4.5v11H13v-3"),
  paste: line("M7 4H4.5v13h6M13 4h2.5v3M7 3h6v2.5H7ZM10.5 8.5H16V17h-5.5Z"),
  rename: line("M9 5H3v10h6M13 5h4v10h-4M11 3v14M5 12.5l1.7-5 1.7 5"),
  send: line("M9 5H4v11.5h11.5V13M12 3l5 4.5-5 4.5V9.5C9 9.5 8 11 7.5 12.5 7.5 8.5 9 6 12 5.7Z"),
  bin: line("M3.5 5.5h13M8 5.5V3.5h4v2M5 5.5 6 17h8l1-11.5M8.5 8.5v5.5M11.5 8.5v5.5"),
  sort: line("M6.5 16V4M3.5 7l3-3 3 3M13.5 4v12M10.5 13l3 3 3-3"),
  lines: line("M3 5.5h14M3 10h14M3 14.5h14"),
  unzip: line("M3 5h5l1.5 2H17v4M3 5v11h6.5") + ring(14, 14.5, 3.5) + line("M12.3 14.5h3.3M14.3 13l1.5 1.5-1.5 1.5"),
  compress: line("M4 3h8l4 4v10H4ZM8 3v2M9.5 5v2M8 7v2M9.5 9v2M7.5 12h3v2.5h-3Z"),
  apply: line("M3 4h4v4H3ZM3 12h4v4H3ZM10 5h7M10 8h4") + ring(14, 14, 3) + line("m13 15 2-2M13.5 13H15v1.5"),
  tab: line("M6 3h11v11H6ZM6 6H3v11h11v-3M9.5 10.5l4-4M10.5 6.5h3v3"),
  window: line("M10 4H4v12h12v-6M12 3h5v5M17 3l-7 7"),
  pin: line("m11.5 3 5.5 5.5-2 .5-3 3 .5 3.5-1 1L3.5 8.5l1-1L8 8l3-3ZM7.5 12.5 3 17"),
  star: line("m10 2.8 2.2 4.6 5 .7-3.6 3.5.9 5-4.5-2.4-4.5 2.4.9-5L2.8 8.1l5-.7Z"),
  path: line("M3 4.5h14v11H3ZM6 7.5l2 5M9 7.5l2 5M13 12.5h1.5"),
  wrench: line("M16.5 6.5a4 4 0 0 1-5.5 4.7L6 16.2a1.6 1.6 0 0 1-2.3-2.3l5-5a4 4 0 0 1 4.8-5.4L11 6l.5 2.5L14 9Z"),
  expand: line("M8 4H4v12h12v-4M11 4h5v5M16 4l-6 6M4 12l4 4"),
  network: line("M3 4h11v8H3ZM17 8v8.5H8M6 15h4"),
  volume: line("M3 8h3l4-3.5v11L6 12H3ZM13 7.5a3.5 3.5 0 0 1 0 5M15 5.5a6.5 6.5 0 0 1 0 9"),
  shut: line("m5 5 10 10M15 5 5 15"),
};
export const glyph = (name) => draw(LINES[name], ` class="glyph g-${name}"`);

// Files and programs.
const PICTURES = {
  // Vault door with a warning, which macOS shows on both of its alerts.
  guard: `<rect x="1" y="1" width="46" height="46" rx="11" fill="#e9eaec" stroke="#c9cbd0"/><circle cx="24" cy="24" r="17" fill="#5d646e"/><circle cx="24" cy="24" r="14.5" fill="none" stroke="#d7dade" stroke-width="3.5" stroke-dasharray="1.1 2.7"/><circle cx="24" cy="24" r="9.5" fill="#b5bcc7"/><circle cx="24" cy="24" r="6.5" fill="#d6dbe2"/><path d="M39 28.5 51.5 50a1.5 1.5 0 0 1-1.3 2.3H25.8a1.5 1.5 0 0 1-1.3-2.3L37 28.5a1.2 1.2 0 0 1 2 0Z" fill="#f5c32c" stroke="#fff" stroke-width="1.8"/><path d="M38 36v8.5" stroke="#fff" stroke-width="2.8" stroke-linecap="round"/><circle cx="38" cy="48.6" r="1.7" fill="#fff"/>`,
  maczip: `<path d="M10 3h25l12 12v38H10Z" fill="#fff" stroke="#d5d5d8"/><path d="M35 3v12h12Z" fill="#ececef" stroke="#d5d5d8"/><path d="M26 5h4v3h-4ZM22 9h4v3h-4ZM26 13h4v3h-4ZM22 17h4v3h-4ZM26 21h4v3h-4ZM22 25h4v3h-4Z" fill="#a9a9ae"/><path d="M23.5 30h5v6h-5Z" fill="none" stroke="#a9a9ae" stroke-width="1.8"/><text x="28.5" y="48" text-anchor="middle" font-size="7.5" font-weight="600" fill="#a9a9ae">ZIP</text>`,
  folder: `<path d="M4 12h18l4 5h26v30H4Z" fill="#45a7e0"/><path d="M4 20h48v29a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2Z" fill="#74c5f2"/>`,
  finder: `<rect x="2" y="2" width="52" height="52" rx="13" fill="#e9f4fd"/><path d="M15 2h15c-4 8-5.5 17-5.5 26H31c0 9 1 18 3 26H15A13 13 0 0 1 2 41V15A13 13 0 0 1 15 2Z" fill="#2f9bf4"/><path d="M15.5 18v5M40.5 18v5M13 36c8 8 22 8 30 0" fill="none" stroke="#17354f" stroke-width="2.8" stroke-linecap="round"/>`,
  compass: `<rect x="2" y="2" width="52" height="52" rx="13" fill="#f4f5f7"/><circle cx="28" cy="28" r="20.5" fill="#2d8ff0"/><path d="m40 16-9 15-6-6Z" fill="#ff4a3d"/><path d="m16 40 9-15 6 6Z" fill="#fff"/>`,
  gear: `<rect x="2" y="2" width="52" height="52" rx="13" fill="#d9dade"/><circle cx="28" cy="28" r="17" fill="none" stroke="#5c5e63" stroke-width="5" stroke-dasharray="3.4 2.53"/><circle cx="28" cy="28" r="14.5" fill="#eeeef0" stroke="#5c5e63" stroke-width="3"/><path d="M28 28V14M28 28l12 7M28 28l-12 7" stroke="#5c5e63" stroke-width="3"/><circle cx="28" cy="28" r="4.5" fill="#5c5e63"/>`,
  trash: `<path d="M13 14h30l-3.5 36a3 3 0 0 1-3 2.7h-17a3 3 0 0 1-3-2.7Z" fill="#f0f1f3" stroke="#b9bcc2" stroke-width="1.5"/><ellipse cx="28" cy="14" rx="15.5" ry="4.5" fill="#dfe1e5" stroke="#b9bcc2" stroke-width="1.5"/><path d="M21 24l1.2 22M28 24v22M35 24l-1.2 22" stroke="#c6c9cf" stroke-width="1.5"/>`,
  finger: `<circle cx="24" cy="24" r="23" fill="#fff" stroke="#dcdce0"/><g fill="none" stroke="#f2385a" stroke-width="2" stroke-linecap="round"><path d="M10.5 20a14.5 14.5 0 0 1 27 0M11 29c.5-11 4.5-16 13-16s13 6 12.5 16M16 33c1.5-9 .5-15.5 8-15.5s7.8 6 7.3 14.5M20.5 35.5c1.5-6 0-13 3.5-13s3.3 6 2.2 13.5"/></g><rect x="29" y="29" width="23" height="23" rx="6" fill="#0a7bf5"/><g transform="translate(30.5 30.5)" fill="#fff" stroke="#fff">${TILES.hand[1]}</g>`,
  yellow: `<path d="M3 11h17l4 5h29v32H3Z" fill="#f0b429"/><path d="M3 21h50v27a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z" fill="#ffd664"/>`,
  winzip: `<path d="M3 11h17l4 5h29v32H3Z" fill="#f0b429"/><path d="M3 21h50v27a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z" fill="#ffd664"/><path d="M3 34h50" stroke="#7c7f86" stroke-width="5" stroke-dasharray="3 2"/><path d="M8 31h8v13H8Z" fill="#c9ccd2" stroke="#7c7f86" stroke-width="1.5"/>`,
  house: `<path d="M8 27v22h15V36h10v13h15V27Z" fill="#f4efe9" stroke="#9aa0a8" stroke-width="2"/><path d="M4 28 28 7l24 21" fill="none" stroke="#e2762f" stroke-width="6" stroke-linecap="round" stroke-linejoin="round"/>`,
  pictures: `<rect x="4" y="8" width="48" height="40" rx="5" fill="#1d7fd6"/><path d="m10 42 14-17 10 12 6-6 8 11Z" fill="#fff"/><circle cx="39" cy="19" r="4.5" fill="#fff"/>`,
  desk: `<rect x="4" y="9" width="48" height="38" rx="4" fill="#1fa3d8"/><path d="M4 38h48v5a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4Z" fill="#0c6aa3"/>`,
  arrow: `<path d="M28 8v32M14 27l14 14 14-14M12 49h32" fill="none" stroke="#12a37c" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>`,
  paper: `<rect x="9" y="5" width="38" height="46" rx="4" fill="#8ba3bd"/><path d="M17 16h22M17 24h22M17 32h14" stroke="#fff" stroke-width="4" stroke-linecap="round"/>`,
  pc: `<rect x="3" y="8" width="50" height="33" rx="3" fill="#1c8fd6"/><path d="M20 41h16v6H20ZM14 47h28v3H14Z" fill="#5c6570"/>`,
  start: `<path fill="#0f7fdb" d="M5 5h22v22H5ZM29 5h22v22H29ZM5 29h22v22H5ZM29 29h22v22H29Z"/>`,
  tasks: `<rect x="17" y="8" width="33" height="33" rx="3" fill="#c4c8ce"/><rect x="6" y="18" width="33" height="33" rx="3" fill="#33363b"/>`,
};
export const picture = (name) => `<svg class="picture" viewBox="0 0 56 56" aria-hidden="true">${PICTURES[name]}</svg>`;
