// Cloudflare's own counts, per completed UTC day. Only counts by day, host and status are asked for: no query names a
// visitor, a path (but `/`, as a filter) or a log.
import type { CollectorEnv, Point, Result } from "./index";

interface Row {
  day: string;
  host?: string;
  status?: string | number;
  requests: string | number;
}

const HOSTS = ["plodo.io", "www.plodo.io", "api.plodo.io"];
const DAY = "toStartOfInterval(timestamp, INTERVAL '1' DAY)";
const TIME = "timestamp >= $start AND timestamp < $end";
const quoted = (values: string[]) => values.map((v) => `'${v}'`).join(", ");

const http = (where: string) =>
  `SELECT ${DAY} AS day, clientRequestHttpHost AS host, edgeResponseStatus AS status, COUNT(*) AS requests ` +
  `FROM events.httpRequests WHERE ${TIME} AND requestSource = 'eyeball' AND ${where} ` +
  `GROUP BY ${DAY}, clientRequestHttpHost, edgeResponseStatus`;

const script = (dataset: string, ...by: string[]) =>
  `SELECT ${[`${DAY} AS day`, ...by, "COUNT(*) AS requests"].join(", ")} ` +
  `FROM ${dataset} WHERE ${TIME} AND scriptName = 'plodo-web' ` +
  `GROUP BY ${[DAY, ...by].join(", ")}`;

interface Metric {
  metric: string;
  query: string;
  /** The host and status a row is counted under, or undefined to skip it. */
  dims(row: Row): { host?: string; status?: string } | undefined;
}

const listed = (row: Row, hosts: string[]) => row.host !== undefined && hosts.includes(row.host);

const METRICS: Metric[] = [
  {
    // Views of the front page: one figure a day.
    metric: "front",
    query: http("clientRequestPath = '/' AND clientRequestHttpHost = 'www.plodo.io' AND edgeResponseStatus IN (200, 304)"),
    dims: (row) => (listed(row, ["www.plodo.io"]) && [200, 304].includes(Number(row.status)) ? { host: row.host } : undefined),
  },
  {
    metric: "requests",
    query: http(`clientRequestHttpHost IN (${quoted(HOSTS)})`),
    dims: (row) => {
      const hundreds = Math.floor(Number(row.status) / 100);
      return listed(row, HOSTS) && hundreds >= 1 && hundreds <= 5 ? { host: row.host, status: `${hundreds}xx` } : undefined;
    },
  },
  {
    metric: "errors",
    query: http(`clientRequestHttpHost IN (${quoted(HOSTS)}) AND edgeResponseStatus >= 400`),
    dims: (row) => (listed(row, HOSTS) && Number(row.status) >= 400 ? { host: row.host, status: String(row.status) } : undefined),
  },
  { metric: "worker", query: script("events.workersInvocations", "status"), dims: (row) => ({ status: String(row.status) }) },
  // Calls into the session objects: one figure a day.
  { metric: "object_calls", query: script("events.durableObjectsInvocations"), dims: () => ({}) },
];

export async function metrics(env: CollectorEnv, now: number): Promise<Result> {
  const days = Number(env.DAYS);
  const end = new Date(now);
  end.setUTCHours(0, 0, 0, 0);
  const start = new Date(end.getTime() - (Number.isInteger(days) && days > 0 ? days : 3) * 86_400_000);
  const params = { start: start.toISOString(), end: end.toISOString() };

  const result: Result = { points: [], failures: [] };
  const answers = await Promise.allSettled(METRICS.map(async (m) => (await env.ANALYTICS_SQL.query<Row>({ query: m.query, params })).data));
  answers.forEach((answer, i) => {
    const { metric, dims } = METRICS[i]!;
    if (answer.status === "rejected") {
      result.failures.push(new Error(`query ${metric}: ${(answer.reason as Error)?.message}`));
      return;
    }
    // Rows that count under the same day, host and status are added up.
    const points = new Map<string, Point>();
    for (const row of answer.value) {
      const d = dims(row);
      if (!d) continue;
      const day = String(row.day).slice(0, 10);
      const values = [metric, d.host ?? "", d.status ?? ""];
      const key = [day, ...values].join("|");
      const point = points.get(key) ?? { day, event: "cloudflare_day", dims: values, properties: { metric, ...d, count: 0 } };
      point.properties.count = (point.properties.count as number) + Number(row.requests);
      points.set(key, point);
    }
    result.points.push(...points.values());
  });
  return result;
}
