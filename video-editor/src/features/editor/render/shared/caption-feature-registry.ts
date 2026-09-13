/**
 * caption-feature-registry.ts — embedded mirror of
 * specs/canonical-text-schema/feature-registry.json (the single source of truth).
 *
 * Every editor caption/text feature MUST be registered here before it is
 * rendered or evaluated anywhere. The Phase 1 sync test asserts this module and
 * the Rust registry both match the JSON exactly (same keys).
 */

export interface CaptionFeatureEntry {
  readonly editorKey: string;
  readonly canonicalTarget: string;
  readonly type: string;
  readonly source: string;
  readonly status: "mapped" | "reserved";
}

export const CAPTION_FEATURE_ENTRIES: readonly CaptionFeatureEntry[] = [
  { editorKey: "text", canonicalTarget: "canonicalWord.text", type: "string", source: "caption-layout", status: "mapped" },
  { editorKey: "words", canonicalTarget: "canonicalWord.text/startMs/endMs", type: "array<{word,start,end,is_keyword,is_power}>", source: "word-state", status: "mapped" },
  { editorKey: "wordBehavior", canonicalTarget: "layout.wordBehavior", type: "string", source: "caption-layout", status: "mapped" },
  { editorKey: "wordColors", canonicalTarget: "canonicalWord.fillColor", type: "record<number,string>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordDecorations", canonicalTarget: "canonicalWord.underline/strikethrough", type: "record<number,string>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordWeights", canonicalTarget: "canonicalWord.fontWeight", type: "record<number,number|string>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordSizes", canonicalTarget: "canonicalWord.fontSize", type: "record<number,number>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordLetterSpacings", canonicalTarget: "canonicalWord.letterSpacing", type: "record<number,number>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordWordSpacings", canonicalTarget: "canonicalWord.wordSpacing", type: "record<number,number>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordOpacities", canonicalTarget: "canonicalWord.opacity", type: "record<number,number>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordFontFamilies", canonicalTarget: "canonicalWord.fontFamily", type: "record<number,string>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordFontStyles", canonicalTarget: "canonicalWord.fontStyle", type: "record<number,string>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordTextTransforms", canonicalTarget: "canonicalWord.text", type: "record<number,string>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordTextAligns", canonicalTarget: "canonicalWord.textAlign", type: "record<number,string>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordXs", canonicalTarget: "canonicalWord.offsetX", type: "record<number,number>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordYs", canonicalTarget: "canonicalWord.offsetY", type: "record<number,number>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordRotations", canonicalTarget: "canonicalWord.rotationDeg", type: "record<number,number>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordScales", canonicalTarget: "canonicalWord.scale", type: "record<number,number>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordShadows", canonicalTarget: "canonicalWord.shadow", type: "record<number,array<layer>>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordGlows", canonicalTarget: "canonicalWord.glow", type: "record<number,array<layer>>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordStrokes", canonicalTarget: "canonicalWord.stroke", type: "record<number,array<layer>>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordOutlines", canonicalTarget: "canonicalWord.stroke", type: "record<number,array<layer>>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordGradients", canonicalTarget: "canonicalWord.fillGradient", type: "record<number,object>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordBackgrounds", canonicalTarget: "canonicalWord.backgroundColor/backgroundOpacity", type: "record<number,object>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordBoxes", canonicalTarget: "canonicalWord.backgroundColor/borderRadius/padding", type: "record<number,object>", source: "word-resolve", status: "mapped" },
  { editorKey: "wordBlurAmount", canonicalTarget: "canonicalWord.blur", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "activeColor", canonicalTarget: "canonicalWord.fillColor", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "appearedColor", canonicalTarget: "canonicalWord.fillColor", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "isKeywordColor", canonicalTarget: "canonicalWord.fillColor", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "activeFillColor", canonicalTarget: "canonicalWord.fillColor", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "color", canonicalTarget: "canonicalWord.fillColor/canonicalTypography.color", type: "string", source: "typography-eval", status: "mapped" },
  { editorKey: "fontFamily", canonicalTarget: "canonicalWord.fontFamily/canonicalTypography.fontFamily", type: "string", source: "typography-eval", status: "mapped" },
  { editorKey: "fontSize", canonicalTarget: "canonicalWord.fontSize/canonicalTypography.fontSize", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "fontWeight", canonicalTarget: "canonicalWord.fontWeight/canonicalTypography.fontWeight", type: "number|string", source: "typography-eval", status: "mapped" },
  { editorKey: "fontStyle", canonicalTarget: "canonicalWord.fontStyle/canonicalTypography.fontStyle", type: "string", source: "typography-eval", status: "mapped" },
  { editorKey: "letterSpacing", canonicalTarget: "canonicalWord.letterSpacing/canonicalTypography.letterSpacing", type: "number|string", source: "typography-eval", status: "mapped" },
  { editorKey: "lineHeight", canonicalTarget: "canonicalWord.lineHeight/canonicalTypography.lineHeight", type: "number|string", source: "typography-eval", status: "mapped" },
  { editorKey: "lineGap", canonicalTarget: "canonicalWord.lineHeight", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "lineBreaks", canonicalTarget: "layout.lines", type: "array<number>", source: "caption-layout", status: "mapped" },
  { editorKey: "textAlign", canonicalTarget: "canonicalWord.textAlign/canonicalTypography.textAlign", type: "string", source: "typography-eval", status: "mapped" },
  { editorKey: "textTransform", canonicalTarget: "canonicalWord.text/canonicalTypography.textTransform", type: "string", source: "typography-eval", status: "mapped" },
  { editorKey: "textDecoration", canonicalTarget: "canonicalWord.underline/strikethrough", type: "string", source: "typography-eval", status: "mapped" },
  { editorKey: "wordSpacing", canonicalTarget: "canonicalWord.wordSpacing/canonicalTypography.wordSpacing", type: "number|string", source: "typography-eval", status: "mapped" },
  { editorKey: "textPosition", canonicalTarget: "layout.startY", type: "string", source: "caption-layout", status: "mapped" },
  { editorKey: "maxWidth", canonicalTarget: "canonicalTypography.maxWidth", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "width", canonicalTarget: "canonicalTypography.maxWidth", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "backdropBlur", canonicalTarget: "canonicalWord.blur", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "blur", canonicalTarget: "canonicalWord.blur", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "backgroundColor", canonicalTarget: "canonicalWord.backgroundColor/canonicalTypography.backgroundColor", type: "string|null", source: "typography-eval", status: "mapped" },
  { editorKey: "background", canonicalTarget: "canonicalWord.backgroundColor", type: "string|null", source: "typography-eval", status: "mapped" },
  { editorKey: "backgroundOpacity", canonicalTarget: "canonicalWord.backgroundOpacity/canonicalTypography.backgroundOpacity", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "borderWidth", canonicalTarget: "canonicalWord.stroke.width", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "borderColor", canonicalTarget: "canonicalWord.stroke.color", type: "string", source: "typography-eval", status: "mapped" },
  { editorKey: "borderRadius", canonicalTarget: "canonicalWord.borderRadius/canonicalTypography.borderRadius", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "padding", canonicalTarget: "canonicalWord.padding/canonicalTypography.padding", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "containerPaddingX", canonicalTarget: "canonicalWord.padding", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "containerPaddingY", canonicalTarget: "canonicalWord.padding", type: "number", source: "typography-eval", status: "mapped" },
  { editorKey: "boxBackgroundEnabled", canonicalTarget: "canonicalWord.backgroundColor", type: "boolean", source: "word-resolve", status: "mapped" },
  { editorKey: "boxColor", canonicalTarget: "canonicalWord.backgroundColor", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "boxOpacity", canonicalTarget: "canonicalWord.backgroundOpacity", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxPaddingX", canonicalTarget: "canonicalWord.padding", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxPaddingY", canonicalTarget: "canonicalWord.padding", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxRadius", canonicalTarget: "canonicalWord.borderRadius", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxRadiusTL", canonicalTarget: "canonicalWord.borderRadius", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxRadiusTR", canonicalTarget: "canonicalWord.borderRadius", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxRadiusBL", canonicalTarget: "canonicalWord.borderRadius", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxRadiusBR", canonicalTarget: "canonicalWord.borderRadius", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxRadiusLinked", canonicalTarget: "canonicalWord.borderRadius", type: "boolean", source: "word-resolve", status: "mapped" },
  { editorKey: "boxBorderWidth", canonicalTarget: "canonicalWord.border.width", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxBorderColor", canonicalTarget: "canonicalWord.border.color", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "boxShadow2", canonicalTarget: "canonicalWord.shadow", type: "object<{enabled,color,x,y,blur,opacity}>", source: "word-resolve", status: "mapped" },
  { editorKey: "boxStyle", canonicalTarget: "canonicalWord.backgroundColor", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "boxBlur", canonicalTarget: "canonicalWord.blur", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxGradientType", canonicalTarget: "canonicalWord.backgroundGradient", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "boxGradientColorA", canonicalTarget: "canonicalWord.backgroundGradient", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "boxGradientColorB", canonicalTarget: "canonicalWord.backgroundGradient", type: "string", source: "word-resolve", status: "mapped" },
  { editorKey: "boxGradientAngle", canonicalTarget: "canonicalWord.backgroundGradient", type: "number", source: "word-resolve", status: "mapped" },
  { editorKey: "boxShadow", canonicalTarget: "canonicalTypography.boxShadow/canonicalWord.shadow", type: "object<{x,y,blur,color}>", source: "typography-eval", status: "mapped" },
  { editorKey: "glow", canonicalTarget: "canonicalTypography.glow/canonicalWord.glow", type: "object", source: "typography-eval", status: "mapped" },
  { editorKey: "textGradient", canonicalTarget: "canonicalTypography.textGradient/canonicalWord.fillGradient", type: "object", source: "typography-eval", status: "mapped" },
  { editorKey: "effects", canonicalTarget: "canonicalTypography.stroke/glow", type: "object<{stroke,glow}>", source: "typography-eval", status: "mapped" },
  { editorKey: "animation", canonicalTarget: "canonicalWord.animation.kind", type: "string", source: "word-animation", status: "mapped" },
  { editorKey: "animationDuration", canonicalTarget: "canonicalWord.animation.durationMs", type: "number", source: "word-animation", status: "mapped" },
  { editorKey: "perWordStaggerMs", canonicalTarget: "canonicalWord.animation.delayMs", type: "number", source: "word-animation", status: "mapped" },
  { editorKey: "animations", canonicalTarget: "canonicalWord.animation (gallery)", type: "object", source: "word-animation", status: "mapped" },
];

const keySet = new Set(CAPTION_FEATURE_ENTRIES.map((e) => e.editorKey));

/** Fast O(1) membership check for the validator. */
export function isRegisteredCaptionFeature(key: string): boolean {
  return keySet.has(key);
}
