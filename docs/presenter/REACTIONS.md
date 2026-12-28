# Reactions on the presenter's screen

How a reaction gets from the event stream to the screen, and what holds it back when there are many. The presenter is in
the middle of a talk: their slides must not stutter, and the reactions should still look like a celebration.

## The rules (owner, 2026-12-28)
- Under load, **sample** the incoming reactions. Never scale back how a reaction looks: its size, its flight and its glow
  are the same in a full hall as in an empty one. The edge glow matters most.
- **A small session is never sampled** at *Lively* or *Full*: normal load looks as if there were no limits at all.
  *Calm* is the presenter asking for less, and draws fewer in every session.
- Every reaction is **counted**, drawn or not: the session screen and the recap show all of them.

## The path
| Step | Where | What it does |
| --- | --- | --- |
| Stream | `plodo-api`, `plodo-app/src/net.rs` | Reads the reactions of the session. |
| State | `plodo-core/src/app` | Counts each one and asks for a spawn (`OverlayCmd::Spawn`). |
| Sample | `Sampler` in `plodo-core/src/throttle.rs`, asked by `plodo-app/src/overlay_wire.rs` | Picks which ones are drawn, **before** anything reaches the overlay's thread, so a flood costs nothing there. |
| Draw | `plodo-ui/src/overlay.rs` | One element per emoji, moved through `Live` values; a band of light at the edge where it comes in. |
| Move | `plodo-core/src/particles.rs`, `motion.rs` | The flight is a pure function of time, so the path is the same at any frame rate. |

## Sampling
A token bucket: up to `BURST` (60) at once, then a steady rate a second, the lowest of

- what the presenter chose (*Reactions on screen*),
- what the machine keeps up with (the limit of the throttle divided by `MEAN_LIFE_S`, never below `FLOOR_PER_S`, 8).

*Calm* also draws only nine of every sixteen reactions (`Density::share`), flood or not.

| Choice | Reactions a second in a flood | Roughly on screen |
| --- | --- | --- |
| Calm | 4.5 | 15 |
| Lively | 15 | 50 |
| Full (default) | 30 | 90 to 100 |

The figures are for a flood that keeps going. Its first moment can put up to 60 emoji up at once, whatever the choice.

- **Small** means by rate, not by headcount: about 5 a second, with a round of applause of some forty now and then. That
  stays under the floor with room to spare, so the burst is there again for the next round. A few people tapping hard for
  long is a flood.
- **Representative:** the sample follows the mix that arrives. A kind that has not been drawn for `REPRESENT_S` (2 s at the
  full rate, longer in proportion at a lower one) is drawn when it comes, so a rare one is not drowned out.
- The control is a segmented one. A choice takes effect at once and removes nothing that is flying. It is saved (`density` in the settings file, "full"
  when missing) and, with the user's yes, reported as `setting_changed`.

## Load protection
Once a second the throttle is told how many frames the overlay drew and how many were late (over 1.5 refresh periods).
Lateness that lasts (2 bad seconds) or is heavy (over 20 % of a second) multiplies the limit by 0.8, down to 60; three
clean seconds raise it again. The first seconds after a pause do not count. It moves only the sampling rate, and only at
*Full*: at its lowest it still allows about 18 a second, more than *Lively* and *Calm* ask for.

Rune cannot cap an overlay's frame rate, so this is the only lever under load.

## Fixed limits, at any load
- At most 100 emoji in flight (`DEFAULT_CAP`; 50 is meant for a machine without a GPU, which the app cannot yet detect).
  A reaction that comes when the screen is full is not drawn; those in flight finish.
- At most 9 glows at once, a new one at most every 0.12 s, so in a burst not every reaction has its own. A glow image is
  made once for each side and pair of colours.
- With *reduce motion*, an emoji fades in and out where it came in, and there is no glow.
- After 3 s with nothing to draw the overlay window is hidden until the next reaction.

## Checking it
`cargo test -p plodo-core throttle` holds the sampling rules. To watch it, run the app against the stub, which sends
reactions at the rate given: `cargo run -p plodo-mock -- --demo-votes 50` (`presenter/CLAUDE.md`, *Commands*; more in the skill `run-presenter-app`).
