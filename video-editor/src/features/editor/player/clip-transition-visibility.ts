/**
 * clip-transition-visibility.ts
 *
 * Pure helper for determining clip visibility during WebGL transitions.
 * Extracted from composition.tsx for testability.
 *
 * Rules (BETWEEN transitions only — IN/OUT edge transitions have no
 * DOM incoming clip and already behave correctly):
 *
 * - Incoming clip B: hidden ONLY after compositorReady.  Before the
 *   compositor has a valid frame, B stays visible so the transparent
 *   canvas has a fallback behind it — preventing the black-screen
 *   condition during real-time playback.
 * - Outgoing clip A: hidden only AFTER compositorReady.  While the
 *   compositor is initialising, A remains visible so the viewer sees
 *   the correct last frames of A (the canvas's first frame is
 *   progress 0 = full A, making the handoff seamless).
 *
 * Edge (IN/OUT) transitions: the outgoing clip is hidden only after
 * compositorReady (current behaviour).  A nonexistent incoming clip
 * is never accidentally hidden.
 */
import type { Transition, TransitionSource } from "../engine/engine-core";

export function getClipTransitionVisibility(
  clip: { id: string },
  transitions: Array<{
    transition: Transition;
    incomingSource: TransitionSource;
  }>,
  inWebGLOverlap: boolean,
  compositorReady: boolean,
): { opacity: 0 } | null {
  if (!inWebGLOverlap) return null;

  for (const { transition, incomingSource } of transitions) {
    // BETWEEN transition — incoming clip B: hide only after compositor
    // has a valid frame.  Before that, B stays visible as a fallback
    // behind the transparent canvas (prevents black screen).
    if (incomingSource.type === "clip" && clip.id === incomingSource.clip.id) {
      // Hide B immediately at transition entry. Before compositorReady the
      // outgoing A clip remains visible behind the (still-transparent) canvas,
      // so hiding B avoids flashing B's first DOM frame — and there is no black
      // frame because A is still painted. B stays in the DOM (opacity only), so
      // the compositor can still resolve its source element.
      return { opacity: 0 };
    }
    // BETWEEN or IN/OUT — outgoing clip A: hide only when compositor ready
    if (clip.id === transition.outgoingClipId) {
      if (compositorReady) return { opacity: 0 };
      // compositor not ready yet — keep A visible
      return null;
    }
  }

  return null;
}
