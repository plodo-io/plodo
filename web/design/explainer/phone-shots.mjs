// Takes the three phone pictures of the explainer from the real website: the join box empty and with the code typed in, and the page
// the audience reacts on. The pages are the real ones; only the API is answered here (so the code is the one in the app's
// scenes, ZIT-JH7, and no session has to exist).
//   usage: (cd web && npm run dev -- --host 127.0.0.1) and then: node design/explainer/phone-shots.mjs [http://127.0.0.1:5173]
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { openPage } from "./cdp.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const site = process.argv[2] ?? "http://127.0.0.1:5173";
const CODE = "ZIT-JH7";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// The answers of the API: a join gives the three reactions of the app's scenes, a vote is accepted.
const stub = `
  const realFetch = window.fetch.bind(window);
  window.fetch = (input, init) => {
    const url = String(input instanceof Request ? input.url : input);
    const method = (init && init.method) || "GET";
    if (url.includes("/v1/") && method === "POST") {
      const join = { votingOptions: ["❤️", "😂", "👏"], userId: "explainer", accessToken: { token: "explainer", type: "Bearer", expires: "3600" } };
      const isVote = /vote/i.test(url);
      return Promise.resolve(new Response(isVote ? null : JSON.stringify(join), { status: 200, headers: { "Content-Type": "application/json" } }));
    }
    return realFetch(input, init);
  };
`;

const page = await openPage({ width: 390, height: 760, scale: 3, mobile: true });
try {
  await page.preload(stub);
  await page.goto(`${site}/#/start`);
  await page.eval("document.fonts.ready.then(() => true)");
  await sleep(1500);

  // 1. The join box: empty, and with the code typed in.
  await page.eval(`(() => {
    const panel = document.querySelector("#join .join-panel").getBoundingClientRect();
    // Just under the menu bar, so that nothing of the section above shows.
    window.scrollTo({ top: window.scrollY + panel.top - 118, behavior: "instant" });
    return true;
  })()`);
  await sleep(600);
  writeFileSync(join(here, "assets", "phone-join-empty.png"), await page.shot());
  await page.eval(`(() => {
    const input = document.querySelector("#join .code-input");
    input.value = "${CODE}";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  })()`);
  await sleep(300);
  writeFileSync(join(here, "assets", "phone-join.png"), await page.shot());

  // 2. Join, and the page of the session.
  await page.eval(`document.querySelector("#join button.is-primary").click()`);
  await sleep(1500);
  const rects = await page.eval(`JSON.stringify([...document.querySelectorAll(".vote-button")].map((b) => {
    const r = b.getBoundingClientRect();
    return { x: r.x, y: r.y, w: r.width, h: r.height };
  }))`);
  writeFileSync(join(here, "assets", "phone-react.png"), await page.shot());
  console.log("phone-join-empty.png, phone-join.png, phone-react.png written; the vote buttons (CSS pixels of a 390 x 760 screen):", rects);
} finally {
  await page.close();
}
