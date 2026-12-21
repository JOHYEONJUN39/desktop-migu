// Each language has a static page. Only the home page follows the browser
// or a link shared with the original ?lang=ja parameter.
const html = document.documentElement;
html.classList.remove("no-js");
const WORDS = JSON.parse(document.getElementById("translations").textContent);
const requested = new URLSearchParams(location.search).get("lang");
const spoken = html.dataset.locale || [requested, ...(navigator.languages ?? [navigator.language])]
  .map((tag) => String(tag).toLowerCase().split(/[-_]/)[0])
  .find((tag) => Object.hasOwn(WORDS, tag)) || "en";
const say = WORDS[spoken];
if (!html.dataset.locale && spoken !== html.lang) {
  html.lang = spoken === "zh" ? "zh-Hans" : spoken;
  document.title = say.title;
  document.querySelector('meta[property="og:locale"]').content = say.ogLocale;
  for (const tag of document.querySelectorAll('meta[name="description"], meta[property="og:description"], meta[name="twitter:description"]')) {
    tag.content = say.about;
  }
  for (const tag of document.querySelectorAll('meta[property="og:title"], meta[name="twitter:title"]')) {
    tag.content = say.title;
  }
  const schema = document.querySelector('script[type="application/ld+json"]');
  const data = JSON.parse(schema.textContent);
  data["@graph"].find(item => item["@type"] === "SoftwareApplication").description = say.about;
  schema.textContent = JSON.stringify(data);
  html.classList.add("translating");
  document.addEventListener("DOMContentLoaded", () => {
    for (const node of document.querySelectorAll("[data-say]")) node.textContent = say[node.dataset.say];
    for (const node of document.querySelectorAll("[data-label]")) node.setAttribute("aria-label", say[node.dataset.label]);
    html.classList.remove("translating");
  });
}
