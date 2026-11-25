# Charter — behavioral parity program

## Why this exists

The GPUI port was attempted feature-by-feature, but the result still does not
*behave* like the React editor. A static screenshot cannot explain why: timing,
event order, layout reflow, animation, store mutation and silent no-ops are where
the difference lives. Previous atlases already flagged this: `06_SUPERIMPOSITION_REGISTRY.md:179`
puts honest UX parity at 25–35%, `AUDIT_SIGNOFF.md:38-49` says the substantive gate
is not met despite `AUTONOMOUS_STATE.json` being `accepted: true`, and
`docs/10_UI_PORT_ATLAS/DEEP_ANALYSIS/05_VERIFICATION_SYSTEM/README.md` states dual-bag behavioral
logging was designed but never implemented.

## What this program does

1. **Drive the React editor as a real session.** Inject a realistic 30-minute,
   multi-track project (video/audio/text/caption clips, effects, keyframes,
   markers, media assets) through the app's own `localStorage` project schema,
   then perform a scripted but genuine editing session: add media, play/pause,
   seek, select/split/trim, double-click panels open, tab through every panel,
   apply effects, edit text/subtitles, transitions, keyframes, open context menus,
   stress the timeline at 30 minutes.
2. **Log behavior at computer-engineering resolution.** For every action record:
   CDP timestamp, event dispatched, DOM target, rects, computed styles, WAAPI
   animation objects (property, duration, easing, delay, currentTime, playState),
   relevant store/localStorage delta, console message, exception, long tasks,
   frame cadence, and a screenshot at each named checkpoint.
3. **Study the source in parallel.** Four threads independently document the
   React mechanics and the GPUI counterpart for timeline/data, expansion/motion,
   import/transport, and the remaining editing feature set.
4. **Measure the difference.** Superimpose matched React/GPUI checkpoints, compute
   indicative pixel difference, and combine it with behavioral and data-contract
   deltas into a gap register that ranks work by user-visible impact.
5. **Close the gap.** Remediate the highest-impact findings in the GPUI port with
   targeted tests, then re-run the same session and compare against the baseline.

## Definition of done (this program)

- Every action in the session script has a log entry, a screenshot, and an
  observable expected behavior recorded before the GPUI comparison.
- A 30-minute project loads and is interacted with; load time, interaction
  latency, DOM count, long tasks and frame cadence are measured, not estimated.
- Each React behavior is mapped to a GPUI status: correct / approximation /
  placeholder / missing, with file:line evidence on both sides.
- A quantified gap report exists, with a concrete remediation order.
- Remediated items are re-tested and the delta is shown against the first run.

## Explicit non-goals

- No commits (standing user rule; historical docs are uncommitted by explicit prohibition).
- No changes to existing user work; all output goes into this new tree and new tool files.
- No claims of ≤1 px geometry or crash-safety from image metrics alone.
- The unrelated audio-engine mission in `docs/AGENTS.md` is out of scope for this program.
  The user's explicit in-conversation request is authoritative (same resolution as
  `UI_PARITY_ATLAS/DECISIONS_R13.md`).
