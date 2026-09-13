/**
 * connector/src/classifier/classifier.ts
 *
 * Pure function: ExportSnapshot → TransferPlan
 * Every object gets exactly one TransferDecision with a reasoned audit trail.
 */
import { assertPlanCoverage } from "../utils/validation.js";
import { ALWAYS_BAKED_CLIP_TYPES, TRANSLATABLE_EFFECT_KINDS, TRANSLATABLE_TRANSITION_FAMILIES, TRANSLATABLE_TRANSITION_KINDS, hasUnsupportedMasks, hasTimeRemap, } from "./rules.js";
import { buildBakeGroups } from "./bake-groups.js";
const DEFAULT_HANDLES = 24;
export function classify(snapshot, opts) {
    const destination = opts.destination;
    const handles = opts.handles ?? DEFAULT_HANDLES;
    const decisions = [];
    const warnings = [];
    const textPlans = [];
    const bakeCandidates = [];
    const clipById = new Map(snapshot.clips.map((c) => [c.id, c]));
    // ── Clips ──────────────────────────────────────────────────────────
    for (const clip of snapshot.clips) {
        const res = classifyClip(clip, snapshot, destination, warnings, textPlans);
        if (res.transfer === "BAKE" && res.bakeCandidate) {
            bakeCandidates.push(res.bakeCandidate);
        }
        decisions.push(res.decision);
    }
    // ── Transitions ───────────────────────────────────────────────────
    for (const tr of snapshot.transitions) {
        const res = classifyTransition(tr, destination, warnings, clipById);
        if (res.transfer === "BAKE" && res.bakeCandidate) {
            bakeCandidates.push(res.bakeCandidate);
        }
        decisions.push(res.decision);
    }
    // ── Build bake groups (overlap-merge) ─────────────────────────────
    const bakeGroups = buildBakeGroups(bakeCandidates, handles);
    // Map bakeGroupId back onto decisions
    const clipToGroup = new Map();
    const trToGroup = new Map();
    for (const g of bakeGroups) {
        for (const id of g.clipIds)
            clipToGroup.set(id, g.id);
        for (const id of g.transitionIds)
            trToGroup.set(id, g.id);
    }
    for (const d of decisions) {
        if (d.transfer === "BAKE") {
            if (d.objectKind === "clip")
                d.bakeGroupId = clipToGroup.get(d.objectId);
            else
                d.bakeGroupId = trToGroup.get(d.objectId);
        }
    }
    // ── Summary + invariant ───────────────────────────────────────────
    const counts = {
        total: decisions.length,
        native: decisions.filter((d) => d.transfer === "NATIVE").length,
        translate: decisions.filter((d) => d.transfer === "TRANSLATE").length,
        baked: decisions.filter((d) => d.transfer === "BAKE").length,
        manual: decisions.filter((d) => d.transfer === "MANUAL").length,
    };
    const plan = {
        destination,
        fps: snapshot.fps,
        width: snapshot.width,
        height: snapshot.height,
        durationMs: snapshot.durationMs,
        totalFrames: snapshot.totalFrames,
        objects: decisions,
        nativeIds: decisions.filter((d) => d.transfer === "NATIVE").map((d) => d.objectId),
        translatedIds: decisions.filter((d) => d.transfer === "TRANSLATE").map((d) => d.objectId),
        bakedIds: decisions.filter((d) => d.transfer === "BAKE").map((d) => d.objectId),
        manualIds: decisions.filter((d) => d.transfer === "MANUAL").map((d) => d.objectId),
        bakeGroups,
        textPlans,
        warnings,
        summary: counts,
    };
    assertPlanCoverage(snapshot, plan);
    return plan;
}
// ── Helpers ─────────────────────────────────────────────────────────
function classifyClip(clip, snapshot, destination, warnings, textPlans) {
    const base = {
        objectId: clip.id,
        objectKind: "clip",
        target: destination,
    };
    // ── Text / caption semantics (dual representation) ─────────────────
    if (clip.type === "caption") {
        // Captions get BOTH representations: visual baked + SRT.
        textPlans.push({
            clipId: clip.id,
            clipType: "caption",
            representation: "both",
            reason: "caption_requires_dual_representation",
        });
        const decision = {
            ...base,
            transfer: "BAKE",
            bakeType: "CLIP_BAKE",
            reason: "caption_visual_requires_bake",
            detail: `Caption "${clip.name}" — SRT for editability, baked overlay for visual fidelity`,
            confidence: "deterministic",
        };
        return {
            decision,
            transfer: "BAKE",
            bakeCandidate: {
                id: clip.id,
                kind: "clip",
                bakeType: "CLIP_BAKE",
                windowMs: [clip.display.from, clip.display.to],
                reasons: ["caption_visual_requires_bake"],
                alpha: true,
            },
        };
    }
    if (clip.type === "text" || clip.type === "motion-graphic") {
        textPlans.push({
            clipId: clip.id,
            clipType: clip.type,
            representation: "baked",
            reason: "visual_text_no_xmeml_equivalent",
        });
        const decision = {
            ...base,
            transfer: "BAKE",
            bakeType: "CLIP_BAKE",
            reason: clip.type === "motion-graphic" ? "motion_graphic_no_xmeml_equivalent" : "text_no_xmeml_equivalent",
            detail: `${clip.type} "${clip.name}" has no xmeml equivalent — rendered as alpha MOV`,
            confidence: "deterministic",
        };
        return {
            decision,
            transfer: "BAKE",
            bakeCandidate: {
                id: clip.id,
                kind: "clip",
                bakeType: "CLIP_BAKE",
                windowMs: [clip.display.from, clip.display.to],
                reasons: [decision.reason],
                alpha: true,
            },
        };
    }
    if (ALWAYS_BAKED_CLIP_TYPES.has(clip.type)) {
        // shape, colormatte, adjustment, overlay
        const bakeType = clip.type === "adjustment" || clip.type === "colormatte" ? "OVERLAY_BAKE" : "CLIP_BAKE";
        const alpha = clip.type !== "colormatte"; // colormatte is opaque
        const decision = {
            ...base,
            transfer: "BAKE",
            bakeType,
            reason: `${clip.type}_no_xmeml_equivalent`,
            detail: `${clip.type} "${clip.name}" — requires baked render`,
            confidence: "deterministic",
        };
        return {
            decision,
            transfer: "BAKE",
            bakeCandidate: {
                id: clip.id,
                kind: "clip",
                bakeType,
                windowMs: [clip.display.from, clip.display.to],
                reasons: [decision.reason],
                alpha,
            },
        };
    }
    // ── Unsupported masks → OVERLAY_BAKE ──────────────────────────────
    if (hasUnsupportedMasks(clip.details)) {
        const decision = {
            ...base,
            transfer: "BAKE",
            bakeType: "OVERLAY_BAKE",
            reason: "unsupported_mask",
            detail: `Clip "${clip.name}" has a custom/bezier mask with no xmeml equivalent`,
            confidence: "deterministic",
        };
        return {
            decision,
            transfer: "BAKE",
            bakeCandidate: {
                id: clip.id,
                kind: "clip",
                bakeType: "OVERLAY_BAKE",
                windowMs: [clip.display.from, clip.display.to],
                reasons: ["unsupported_mask"],
                alpha: true,
            },
        };
    }
    // ── Time remap → MANUAL ───────────────────────────────────────────
    if (hasTimeRemap(snapshot.keyframesByClip, clip.id)) {
        warnings.push({
            code: "UNSUPPORTED_TIME_REMAP",
            objectId: clip.id,
            message: `Clip "${clip.name}" has time-remap keyframes — xmeml timeRemap is limited to constant-rate. Manual fix required.`,
            severity: "warning",
        });
        return {
            decision: {
                ...base,
                transfer: "MANUAL",
                reason: "unsupported_time_remap",
                detail: `Clip "${clip.name}" time-remap requires manual conform`,
                confidence: "deterministic",
            },
            transfer: "MANUAL",
        };
    }
    // ── Check applied effects ─────────────────────────────────────────
    const enabledEffects = clip.appliedEffects.filter((e) => e.enabled);
    const unsupported = enabledEffects.filter((e) => !TRANSLATABLE_EFFECT_KINDS.has(e.kind));
    if (unsupported.length > 0) {
        const kinds = unsupported.map((e) => e.kind).join(", ");
        const decision = {
            ...base,
            transfer: "BAKE",
            bakeType: "CLIP_BAKE",
            reason: `unsupported_effect:${kinds}`,
            detail: `Clip "${clip.name}" has unsupported effects (${kinds}) — baked`,
            confidence: "deterministic",
        };
        return {
            decision,
            transfer: "BAKE",
            bakeCandidate: {
                id: clip.id,
                kind: "clip",
                bakeType: "CLIP_BAKE",
                windowMs: [clip.display.from, clip.display.to],
                reasons: [decision.reason],
                alpha: false,
            },
        };
    }
    // ── Keyframe interpolation warnings (bezier/hold -> linearize) ────
    const kfs = snapshot.keyframesByClip[clip.id];
    if (kfs) {
        for (const track of Object.values(kfs)) {
            const hasBezier = track.keyframes.some((k) => k.interpolation === "bezier" || k.interpolation === "ease" || k.interpolation === "ease-in" || k.interpolation === "ease-out");
            if (hasBezier) {
                warnings.push({
                    code: "BEZIER_LINEARIZED",
                    objectId: clip.id,
                    message: `Clip "${clip.name}" property "${track.property}" has bezier keyframes — linearized for xmeml.`,
                    severity: "info",
                });
            }
        }
    }
    // ── Remaining: NATIVE or TRANSLATE ────────────────────────────────
    const hasTransform = clip.transform.x !== 0 ||
        clip.transform.y !== 0 ||
        clip.transform.scaleX !== 1 ||
        clip.transform.scaleY !== 1 ||
        clip.transform.rotate !== 0 ||
        clip.transform.opacity !== 1 ||
        clip.transform.flipX ||
        clip.transform.flipY;
    const hasTranslatableEffects = enabledEffects.length > 0; // all remaining are translatable
    if (hasTransform || hasTranslatableEffects) {
        return {
            decision: {
                ...base,
                transfer: "TRANSLATE",
                reason: hasTranslatableEffects ? "translatable_effect" : "transform_requires_motion_filter",
                detail: `Clip "${clip.name}" — translated via Motion/effect filters`,
                confidence: "approximate",
            },
            transfer: "TRANSLATE",
        };
    }
    return {
        decision: {
            ...base,
            transfer: "NATIVE",
            reason: "plain_clip",
            detail: `Clip "${clip.name}" — native cut with no transform/effect`,
            confidence: "deterministic",
        },
        transfer: "NATIVE",
    };
}
function classifyTransition(tr, destination, warnings, clipById) {
    const base = {
        objectId: tr.id,
        objectKind: "transition",
        target: destination,
    };
    const isTranslatable = TRANSLATABLE_TRANSITION_FAMILIES.has(tr.family) || TRANSLATABLE_TRANSITION_KINDS.has(tr.kind);
    if (isTranslatable) {
        return {
            decision: {
                ...base,
                transfer: "TRANSLATE",
                reason: `translatable_transition:${tr.family}`,
                detail: `Transition "${tr.kind}" (${tr.family}) — Cross Dissolve in xmeml`,
                confidence: "approximate",
            },
            transfer: "TRANSLATE",
        };
    }
    // Shader / custom transition → TRANSITION_BAKE
    const outgoing = tr.outgoingClipId ? clipById.get(tr.outgoingClipId) : undefined;
    // Compute window from placement/alignment contract (engine-core.ts:287-310)
    // We use the outgoing clip's display.to as the cut point; alignment determines window.
    let windowMs;
    const cut = outgoing ? outgoing.display.to : 0;
    if (tr.placement === "IN" && outgoing) {
        windowMs = [outgoing.display.from, outgoing.display.from + tr.durationMs];
    }
    else if (tr.placement === "OUT" && outgoing) {
        windowMs = [outgoing.display.to - tr.durationMs, outgoing.display.to];
    }
    else if (tr.alignment === "start") {
        windowMs = [cut, cut + tr.durationMs];
    }
    else if (tr.alignment === "end") {
        windowMs = [cut - tr.durationMs, cut];
    }
    else {
        const half = tr.durationMs / 2;
        windowMs = [cut - half, cut + half];
    }
    warnings.push({
        code: "SHADER_TRANSITION_BAKED",
        objectId: tr.id,
        message: `Transition "${tr.kind}" (${tr.family}) has no xmeml equivalent — baked as alpha overlay over native cuts.`,
        severity: "info",
    });
    return {
        decision: {
            ...base,
            transfer: "BAKE",
            bakeType: "TRANSITION_BAKE",
            reason: `shader_transition:${tr.family}:${tr.kind}`,
            detail: `Shader transition "${tr.kind}" — baked overlay`,
            confidence: "deterministic",
        },
        transfer: "BAKE",
        bakeCandidate: {
            id: tr.id,
            kind: "transition",
            bakeType: "TRANSITION_BAKE",
            windowMs,
            reasons: [`shader_transition:${tr.family}:${tr.kind}`],
            alpha: true,
        },
    };
}
