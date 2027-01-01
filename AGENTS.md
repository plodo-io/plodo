# plodo: instructions for coding agents

The instructions were written for Claude Code, which loads them by itself. Any other agent: read them yourself, in this order.

1. [`CLAUDE.md`](CLAUDE.md): the rules for every task. Then [`presenter/CLAUDE.md`](presenter/CLAUDE.md) or
   [`web/CLAUDE.md`](web/CLAUDE.md) before you work in that folder.
2. **Rules for particular files**, in [`.claude/rules/`](.claude/rules). Each file starts with a `paths:` list: read the rule
   before you open or change a file that matches.

   | Rule | Applies to |
   | --- | --- |
   | [`design.md`](.claude/rules/design.md) | what people see: the site's client, the app's UI, screenshots, the video |
   | [`presenter-app.md`](.claude/rules/presenter-app.md) | the app's code and manifests |
   | [`web-worker.md`](.claude/rules/web-worker.md) | the Worker, the collector and their tests |
   | [`usage-events.md`](.claude/rules/usage-events.md) | the analytics code, in the app, the Worker and the collector |
   | [`reactions.md`](.claude/rules/reactions.md) | sampling, motion and the overlay |
   | [`release-pipeline.md`](.claude/rules/release-pipeline.md) | workflows, CI scripts, signing and packaging |

3. **Procedures**, in [`.claude/skills/`](.claude/skills)`/<name>/SKILL.md`. Read one when the task is its subject.

   | Skill | For |
   | --- | --- |
   | [`mockup`](.claude/skills/mockup/SKILL.md) | a quick mockup and a verdict before building anything people see |
   | [`render-screens`](.claude/skills/render-screens/SKILL.md) | rendering the app's screens and looking at them |
   | [`run-presenter-app`](.claude/skills/run-presenter-app/SKILL.md) | running and driving the app locally |
   | [`try-update-locally`](.claude/skills/try-update-locally/SKILL.md) | trying the self-update with a throwaway key |
   | [`change-impact`](.claude/skills/change-impact/SKILL.md) | finding everything a change reaches, before it is done |
   | [`add-usage-event`](.claude/skills/add-usage-event/SKILL.md) | adding or changing a usage analytics event |
   | [`add-presenter-setting`](.claude/skills/add-presenter-setting/SKILL.md) | adding or changing a setting of the app |
   | [`release-guide`](.claude/skills/release-guide/SKILL.md) | finding the release and signing steps (it publishes nothing) |
   | [`release-notes`](.claude/skills/release-notes/SKILL.md) | drafting the notes for the next release of the app |
