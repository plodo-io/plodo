// Load checks against QA, from one machine, so that everything comes from one address, like a hall behind one router.
// Never point it at production. It costs a little (Workers and Durable Object requests) and counts against QA's limits.
//
//   node scripts/load-qa.mjs hall            2,000 join in 30 s, vote steadily, then all at once
//   node scripts/load-qa.mjs over [people]   far more join than the limit allows, each retrying as the join page does
//   node scripts/load-qa.mjs stall [seconds] a second stream that is never read, under heavy voting: is it cut?
//   node scripts/load-qa.mjs soak [minutes]  a few votes a second for a long time: is any lost, does the stream drop?
import https from "node:https";
import { JOIN_WAITS, isPassing, waitMs, sleep } from "../src/client/lib/retry.ts";

const HOST = "api-qa.plodo.io";
const agent = new https.Agent({ keepAlive: true, maxSockets: 256, family: 4 });
const log = (...a) => console.log(new Date().toISOString().slice(11, 19), ...a);
const bump = (o, k) => (o[k] = (o[k] ?? 0) + 1);
let faults = 0;

/** One request. Never throws: status 0 with the cause when there is no answer. */
function call(method, path, body, token) {
  const started = Date.now();
  return new Promise((resolve) => {
    const data = body === undefined ? undefined : JSON.stringify(body);
    const headers = {
      ...(data && { "content-type": "application/json", "content-length": Buffer.byteLength(data) }),
      ...(token && { authorization: `Bearer ${token}` }),
    };
    const req = https.request({ host: HOST, method, path, headers, agent, timeout: 20_000 }, (res) => {
      let text = "";
      res.setEncoding("utf8");
      res.on("data", (d) => (text += d));
      res.on("end", () => done(res.statusCode, text, res.headers["content-type"]));
      res.on("error", (e) => done(0, "", "", e.code ?? e.message));
    });
    req.on("timeout", () => req.destroy(Object.assign(new Error("timeout"), { code: "TIMEOUT" })));
    req.on("error", (e) => done(0, "", "", e.code ?? e.message));
    req.end(data);
    function done(status, text, type = "", cause) {
      // The Worker's refusals have a problem body; Cloudflare's own do not.
      const by = status === 429 ? (type.includes("problem+json") ? "429-worker" : "429-edge") : status || `no answer (${cause})`;
      if (status >= 500 || status === 0 || by === "429-edge") faults++;
      resolve({ status, by, text, ms: Date.now() - started });
    }
  });
}

function guard() {
  if (faults > 200) throw new Error("stopped: too many server faults, lost requests or edge blocks");
}

async function createSession(option) {
  const r = await call("POST", "/v1/sessions", { votingOptions: [option] });
  if (r.status !== 200 && r.status !== 201) throw new Error(`create: ${r.by} ${r.text}`);
  const s = JSON.parse(r.text);
  log("session", s.sessionId);
  return { id: s.sessionId, host: s.accessToken.token };
}
const endSession = async (s) => log("end", (await call("DELETE", `/v1/sessions/${s.id}`, undefined, s.host)).by);
const join = (s) => call("POST", `/v1/sessions/${s.id}/audience`);
const vote = (s, token, text) => call("POST", `/v1/sessions/${s.id}/votes`, { vote: text }, token);

/** A presenter's stream. `read: false` leaves it unread until `resume()`. */
function openStream(s, { read = true } = {}) {
  const st = { votes: 0, keepalives: 0, terminate: false, closed: null, lastData: Date.now(), bytes: 0 };
  let rest = "";
  return new Promise((resolve, reject) => {
    const req = https.get(
      { host: HOST, path: "/session-stream", headers: { authorization: `Bearer ${s.host}` }, agent: false, family: 4 },
      (res) => {
        if (res.statusCode !== 200) return reject(new Error(`stream: ${res.statusCode}`));
        res.setEncoding("utf8");
        res.on("data", (d) => {
          st.lastData = Date.now();
          st.bytes += Buffer.byteLength(d);
          const lines = (rest + d).split("\n");
          rest = lines.pop();
          for (const line of lines) {
            if (line === "event: vote") st.votes++;
            else if (line === "event: terminate") st.terminate = true;
            else if (line.startsWith(": keep-alive")) st.keepalives++;
          }
        });
        res.on("end", () => (st.closed ??= "ended"));
        res.on("aborted", () => (st.closed ??= "aborted"));
        res.on("error", (e) => (st.closed ??= `error ${e.code ?? e.message}`));
        if (!read) res.pause();
        resolve({ st, resume: () => res.resume(), close: () => req.destroy() });
      },
    );
    req.on("error", reject);
  });
}

/** `count` requests at `rate` a second; `request(i)` makes each. Returns the tally. */
async function paced(label, count, rate, request) {
  const tally = {};
  const ms = [];
  const pending = [];
  const start = Date.now();
  let sent = 0;
  while (sent < count) {
    guard();
    const due = Math.min(count, Math.ceil(((Date.now() - start) / 1000) * rate));
    for (; sent < due; sent++) {
      pending.push(
        request(sent).then((r) => {
          bump(tally, r.by);
          ms.push(r.ms);
          return r;
        }),
      );
    }
    await sleep(10);
  }
  const results = await Promise.all(pending);
  ms.sort((a, b) => a - b);
  const took = (Date.now() - start) / 1000;
  log(label, JSON.stringify({ sent, took, tally, p50: ms[ms.length >> 1], p99: ms[Math.floor(ms.length * 0.99)], max: ms.at(-1) }));
  return { tally, results };
}

async function hall(s) {
  const reader = await openStream(s);
  const { results, tally } = await paced("2,000 joins in 30 s", 2000, 67, () => join(s));
  const members = results.filter((r) => r.status === 200).map((r) => JSON.parse(r.text).accessToken.token);
  log("members", members.length, tally[200] === 2000 ? "PASS" : "FAIL");
  let accepted = 0;
  const react = async (label, count, rate) => {
    const { tally } = await paced(label, count, rate, (i) => vote(s, members[i % members.length], "👍"));
    accepted += tally[200] ?? 0;
    await sleep(5000);
    log("accepted so far", accepted, "received", reader.st.votes);
  };
  await react("steady 400/s for 30 s", 12_000, 400);
  await react("steady 700/s for 30 s", 21_000, 700);
  await react("everyone taps once, at once", members.length, 1e6);
  log("votes", accepted === reader.st.votes ? "PASS: every accepted vote arrived" : "FAIL", { accepted, received: reader.st.votes, stream: reader.st.closed ?? "open" });
  reader.close();
}

async function over(s, people) {
  const outcome = {};
  const tries = [];
  const one = async () => {
    for (let n = 0; ; n++) {
      const r = await join(s);
      bump(outcome, r.by);
      if (r.status === 200 || !isPassing(r.status) || n === JOIN_WAITS.length) {
        tries.push({ ok: r.status === 200, n });
        return r;
      }
      await sleep(waitMs(JOIN_WAITS[n]));
    }
  };
  const start = Date.now();
  await paced(`${people} people at 200 a second, retrying`, people, 200, one);
  const failed = tries.filter((t) => !t.ok).length;
  const retries = {};
  for (const t of tries) bump(retries, t.n);
  log("answers to all attempts", JSON.stringify(outcome));
  log("people by number of retries", JSON.stringify(retries), "gave up", failed, failed ? "FAIL" : "PASS", `after ${(Date.now() - start) / 1000} s`);
}

async function manyMembers(s, n) {
  const { results } = await paced(`${n} joins`, n, 40, () => join(s));
  return results.filter((r) => r.status === 200).map((r) => JSON.parse(r.text).accessToken.token);
}

// The longest reaction the server takes (64 UTF-16 units, three bytes each), so that a stream holds as much as it can.
const BIG = "漢".repeat(64);

async function stall(s, seconds) {
  const members = await manyMembers(s, 200);
  const reader = await openStream(s);
  const stalled = await openStream(s, { read: false });
  let accepted = 0;
  for (let t = 0; t < seconds; t += 30) {
    const { tally } = await paced(`stall ${t + 30}/${seconds} s`, 22_500, 750, (i) => vote(s, members[i % members.length], BIG));
    accepted += tally[200] ?? 0;
  }
  await sleep(5000);
  if (!accepted) throw new Error("no vote was accepted: nothing was tested");
  log("healthy stream", JSON.stringify({ accepted, received: reader.st.votes, MB: (reader.st.bytes / 1e6).toFixed(1), closed: reader.st.closed }));
  stalled.resume();
  await sleep(90_000);
  const { votes, closed, keepalives, terminate } = stalled.st;
  const quiet = Math.round((Date.now() - stalled.st.lastData) / 1000);
  log("stalled stream", JSON.stringify({ received: votes, keepalives, terminate, closed, secondsSinceData: quiet }));
  const cut = votes < reader.st.votes && !terminate && (closed !== null || quiet > 45);
  log(cut ? "PASS: the unread stream was cut" : "NOT CUT: it caught up or is still open", { behind: reader.st.votes - votes });
  stalled.close();
  reader.close();
}

async function soak(s, minutes) {
  const members = await manyMembers(s, 100);
  let reader = await openStream(s);
  let accepted = 0;
  let received = 0;
  let drops = 0;
  const end = Date.now() + minutes * 60_000;
  for (let minute = 1; Date.now() < end; minute++) {
    // Five a second, for a minute.
    const { tally } = await paced(`minute ${minute}/${minutes}`, 300, 5, (i) => vote(s, members[i % members.length], "👍"));
    accepted += tally[200] ?? 0;
    await sleep(1000);
    const quiet = Math.round((Date.now() - reader.st.lastData) / 1000);
    if (reader.st.closed || quiet > 50) {
      drops++;
      log("stream dropped", reader.st.closed, `silent ${quiet} s`);
      received += reader.st.votes;
      reader.close();
      reader = await openStream(s);
    }
    log("accepted", accepted, "received", received + reader.st.votes, "keep-alives", reader.st.keepalives, "drops", drops);
  }
  const total = received + reader.st.votes;
  log(total === accepted && drops === 0 ? "PASS" : "LOOK", { accepted, received: total, drops });
  reader.close();
}

const [mode, arg] = process.argv.slice(2);
const modes = { hall: (s) => hall(s), over: (s) => over(s, Number(arg ?? 12_000)), stall: (s) => stall(s, Number(arg ?? 240)), soak: (s) => soak(s, Number(arg ?? 120)) };
if (!modes[mode]) {
  console.error("usage: node scripts/load-qa.mjs hall | over | stall [seconds] | soak [minutes]");
  process.exit(2);
}
const session = await createSession(mode === "stall" ? BIG : "👍");
let ending = false;
const finish = async (code) => {
  if (ending) return;
  ending = true;
  await endSession(session);
  process.exit(code);
};
process.on("SIGINT", () => finish(130));
process.on("SIGTERM", () => finish(143));
try {
  await modes[mode](session);
  await finish(0);
} catch (e) {
  console.error(e);
  await finish(1);
}
