// The cardboard box she hides in, and the moment she bursts out of it.
const $ = (id) => document.getElementById(id);
const stage = $("stage");

// The front of the box lies on the page. Everything behind it shrinks toward
// the point (170, -105). Lengths are in the units of the drawing.
const VIEW = { x: 170, y: -105 };
const FAR = 515;
const [LEFT, RIGHT, TOP, DEEP] = [45, 295, 38, 84];
const FLAP = DEEP / 2;
const point = (x, y, z) => {
  const s = FAR / (FAR + z);
  return `${(VIEW.x + (x - VIEW.x) * s).toFixed(2)} ${(VIEW.y + (y - VIEW.y) * s).toFixed(2)}`;
};
const draw = (id, ...points) => $(id).setAttribute("d", `M${points.map((p) => point(...p)).join(" ")}Z`);

// How far each flap has turned from lying shut, in degrees. The near one is
// pushed down into the box, so that it never hides the sign.
const OPEN = { rear: 158, sides: 172, near: -80 };
function flaps(open, crack = 0) {
  const turn = (degrees) => (degrees * Math.PI) / 180;
  // The flaps at the sides are tucked under the other two, and follow them.
  const after = Math.max((open - 0.45) / 0.55, 0);
  const [rear, sides, near] = [turn(OPEN.rear * open + crack), turn(OPEN.sides * after), turn(OPEN.near * open + crack)];
  const at = (angle) => [FLAP * Math.cos(angle), TOP - FLAP * Math.sin(angle)];
  const [back, high] = at(rear);
  draw("rear", [LEFT, TOP, DEEP], [RIGHT, TOP, DEEP], [RIGHT, high, DEEP - back], [LEFT, high, DEEP - back]);
  const [inward, up] = at(sides);
  draw("left", [LEFT, TOP, 0], [LEFT, TOP, DEEP], [LEFT + inward, up, DEEP], [LEFT + inward, up, 0]);
  draw("right", [RIGHT, TOP, 0], [RIGHT, TOP, DEEP], [RIGHT - inward, up, DEEP], [RIGHT - inward, up, 0]);
  const [forth, lift] = at(near);
  draw("near", [LEFT, TOP, 0], [RIGHT, TOP, 0], [RIGHT, lift, forth], [LEFT, lift, forth]);
}
// How deep she hides, in units of her own height scale.
const sink = (depth) => stage.style.setProperty("--sink", depth);
const HIDDEN = 1.6;

const run = (ms, step) => new Promise((done) => {
  let spent = 0;
  let last = performance.now();
  const tick = (now) => {
    spent += Math.min(Math.max(now - last, 0), 50);
    last = now;
    step?.(Math.min(spent / ms, 1));
    if (spent < ms) requestAnimationFrame(tick);
    else done();
  };
  requestAnimationFrame(tick);
});
const fast = (t) => 1 - (1 - t) ** 3;

const voice = new Audio("sounds/mik.wav");
voice.preload = "auto";
voice.volume = 0.6;

export function still() {
  flaps(1);
  sink(0);
}
export function shut() {
  flaps(0);
  sink(HIDDEN);
}
export async function hide() {
  await run(240, (t) => sink(HIDDEN * t * t));
  await run(200, (t) => flaps(1 - t * t));
  await run(350);
}
// `call` starts her clock. She opens her mouth a third of a second later.
export async function burst(call) {
  for (const side of [1, -1]) {
    await run(190, (t) => {
      const push = Math.sin(Math.PI * t);
      flaps(0, 9 * push);
      stage.style.setProperty("--tilt", `${1.6 * side * push}deg`);
    });
    await run(side > 0 ? 170 : 60);
  }
  call?.();
  await run(210);
  let quiet = true;
  await run(300, (t) => {
    flaps(fast(Math.min(t / 0.6, 1)));
    sink(HIDDEN * (1 - fast(Math.max((t - 0.1) / 0.9, 0))));
    if (!quiet || t < 0.36) return;
    quiet = false;
    // Browsers only let a page speak up once someone has touched it.
    voice.currentTime = 0;
    voice.play().catch(() => {});
  });
}
