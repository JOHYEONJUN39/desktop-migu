import { locales, pageUrl } from "../site.js";

export function GET({ site }) {
  const entries = ["", ...locales].map((code) =>
    `  <url><loc>${pageUrl(site, code)}</loc></url>`
  );
  return new Response(`<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${entries.join("\n")}
</urlset>
`);
}
