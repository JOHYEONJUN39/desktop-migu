import { downloads, locales, pageUrl, words } from "../site.js";

export function GET({ site }) {
  const { en } = words;
  const links = locales.map((code) => `- [${words[code].title}](${pageUrl(site, code)})`);
  return new Response(`# Desktop Migu

> ${en.about} ${en.fan} ${en.artist}.

${en.playTips}

## Downloads

- [Mac](${downloads.mac}) · ${en.macNeeds}
- [Windows](${downloads.windows}) · ${en.windowsNeeds}

## Languages

${links.join("\n")}
`);
}
