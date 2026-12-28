// How often each file of each release has been downloaded, from GitHub: a running total, recorded once a day.
import type { CollectorEnv, Result } from "./index";

interface Release {
  tag_name: string;
  draft?: boolean;
  assets: { name: string; download_count: number }[];
}

/** By the file names in docs/presenter/RELEASING.md. The first match counts: `.app.zip` is also a `.zip`. */
const KINDS: [RegExp, string][] = [
  [/\.dmg$/, "macos_dmg"],
  [/-setup\.exe$/, "windows_setup"],
  [/\.app\.zip$/, "macos_update"],
  [/windows.*\.zip$/, "windows_zip"],
  [/^latest\.json$/, "update_check"],
];

export async function downloads(env: CollectorEnv, now: number): Promise<Result> {
  const answer = await fetch(`https://api.github.com/repos/${env.RELEASE_REPO}/releases?per_page=100`, {
    headers: {
      "User-Agent": "plodo-web",
      Accept: "application/vnd.github+json",
      ...(env.GITHUB_TOKEN && { Authorization: `Bearer ${env.GITHUB_TOKEN}` }),
    },
  });
  if (!answer.ok) throw new Error(`GitHub answered ${answer.status}`);

  const totals = new Map<string, { asset: string; version: string; total: number }>();
  for (const release of (await answer.json()) as Release[]) {
    // A token that may push also sees drafts.
    if (release.draft) continue;
    const version = release.tag_name.replace(/^v/, "");
    for (const file of release.assets) {
      const asset = KINDS.find(([pattern]) => pattern.test(file.name))?.[1];
      if (!asset) continue;
      const key = `${asset}|${version}`;
      totals.set(key, { asset, version, total: (totals.get(key)?.total ?? 0) + file.download_count });
    }
  }
  if (totals.size === 0) throw new Error("GitHub lists no recognised release file");

  // The total as of the end of yesterday.
  const day = new Date(now - 86_400_000).toISOString().slice(0, 10);
  return {
    points: [...totals.values()].map((t) => ({ day, event: "download_total", dims: [t.asset, t.version], properties: t })),
    failures: [],
  };
}
