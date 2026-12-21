/**
 * The site that was at www.plodo.io until December 2020 (a Vue 2 app) was served without a `Cache-Control` header, so a browser may
 * keep its page for months by its own heuristics and never ask for the new one: the old page loads, asks for its old `/js/app.<hash>.js`
 * and `/css/app.<hash>.css`, and gets the new site's HTML instead (a script that is not a script), so the visitor sees a page where
 * nothing works. Those two kinds of URL are answered here with a script that makes the browser drop what it has of this site and load
 * the new page, once. They are never cached, and nothing else refers to them.
 */

const SCRIPT = `/* plodo has a new site: this file belonged to the old one. Drop the old page from the browser's cache and load the new one. */
(function () {
  try {
    if (sessionStorage.getItem("plodo-refreshed")) return;
    sessionStorage.setItem("plodo-refreshed", "1");
  } catch (e) {}
  var reload = function () { location.reload(); };
  fetch("/", { cache: "reload" }).then(reload, reload);
})();
`;

const HEADERS = {
  "cache-control": "no-store",
  // Asks the browser to empty its HTTP cache for this site (understood by Chrome and Firefox; the script above covers the rest).
  "clear-site-data": '"cache"',
  "x-content-type-options": "nosniff",
};

export const staleScript = (): Response =>
  new Response(SCRIPT, { headers: { ...HEADERS, "content-type": "text/javascript; charset=utf-8" } });

export const staleStyle = (): Response =>
  new Response("/* the old site's styles: nothing here */\n", { headers: { ...HEADERS, "content-type": "text/css; charset=utf-8" } });
