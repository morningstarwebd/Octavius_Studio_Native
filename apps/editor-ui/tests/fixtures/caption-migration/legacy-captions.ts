/**
 * Synthetic legacy caption fixtures.
 *
 * Every key below was observed in the current Octavius source (caption panels,
 * per-word routing, caption templates, preview resolvers and the export
 * typography contract). Nothing here invents a schema the code does not read.
 * They exist because authorized real project fixtures are unavailable.
 */

export interface LegacyCaptionFixture {
  name: string;
  trackType: "caption";
  display: { from: number; to: number };
  words: Array<{
    word: string;
    start: number;
    end: number;
    is_keyword?: boolean;
    is_power?: boolean;
  }>;
  details: Record<string, unknown>;
}

const words = (...entries: Array<[string, number, number, boolean?]>): LegacyCaptionFixture["words"] =>
  entries.map(([word, start, end, power]) => ({
    word, start, end, ...(power ? { is_keyword: true, is_power: true } : {}),
  }));

export const LEGACY_CAPTION_FIXTURES: LegacyCaptionFixture[] = [
  {
    name: "basic-caption",
    trackType: "caption",
    display: { from: 0, to: 2000 },
    words: words(["Hello", 0, 400], ["world", 400, 900]),
    details: {
      text: "Hello world",
      lineBreaks: [],
      fontSize: 64,
      fontFamily: "Inter-Bold",
      fontUrl: "https://fonts.gstatic.com/s/inter/v13/example.woff2",
      fontWeight: "bold",
      textAlign: "center",
      color: "#FFFFFF",
      appearedColor: "#FFFFFF",
      activeColor: "#50FF12",
      activeFillColor: "#7E12FF",
      isKeywordColor: "transparent",
      preservedColorKeyWord: false,
      backgroundColor: "transparent",
      borderColor: "#000000",
      borderWidth: 5,
      width: 800,
      linesPerCaption: 1,
    },
  },
  {
    name: "complex-typography",
    trackType: "caption",
    display: { from: 2000, to: 5000 },
    words: words(["DESIGN", 2000, 2500, true], ["is", 2500, 2700], ["details", 2700, 3400]),
    details: {
      text: "DESIGN is details",
      fontSize: 104,
      fontFamily: "Bebas Neue",
      fontWeight: 400,
      fontStyle: "italic",
      textDecoration: "underline",
      textTransform: "uppercase",
      textAlign: "left",
      letterSpacing: "2px",
      wordSpacing: "1px",
      lineHeight: "1.1",
      color: "#FFFFFF",
      textGradient: { enabled: true, type: "linear", colorA: "#ffffff", colorB: "#c4b5fd", angle: 45 },
    },
  },
  {
    name: "multi-word-overrides",
    trackType: "caption",
    display: { from: 5000, to: 9000 },
    words: words(["one", 5000, 5400], ["two", 5400, 5900, true], ["three", 5900, 6500]),
    details: {
      text: "one two three",
      words: undefined, // filled by the clip's words field in real data
      wordColors: { 0: "#ff0000", 2: "#00ff00" },
      wordWeights: { 1: "900" },
      wordFontStyles: { 1: "italic" },
      wordFontFamilies: { 1: "Bangers-Regular" },
      wordDecorations: { 2: "underline" },
      wordSizes: { 1: 120 },
      wordLetterSpacings: { 1: "3px" },
      wordWordSpacings: { 0: 2 },
      wordOpacities: { 2: 0.5 },
      wordTextTransforms: { 1: "uppercase" },
      wordTextAligns: { 1: "center" },
      wordGradients: { 1: { enabled: true, colorA: "#fff", colorB: "#000" } },
      wordXs: { 1: 10 },
      wordYs: { 1: -5 },
      wordRotations: { 1: 12 },
      wordScales: { 1: 1.2 },
      wordBackgrounds: { 1: { boxBackgroundEnabled: true, boxColor: "#000000", boxOpacity: 0.6, boxRadius: 8 } },
      wordShadows: { 1: { enabled: true, layers: [{ x: 2, y: 2, blur: 6, color: "#000", opacity: 1 }] } },
      wordGlows: { 1: { enabled: true, layers: [{ color: "#c8ff00", blur: 22, intensity: 1.2 }] } },
      wordStrokes: { 1: { enabled: true, layers: [{ color: "#000", width: 3, opacity: 1 }] } },
      wordOutlines: { 1: { enabled: true, layers: [{ color: "#fff", width: 2, opacity: 1 }] } },
    },
  },
  {
    name: "repeated-words-ambiguous",
    trackType: "caption",
    display: { from: 9000, to: 12000 },
    words: words(["really", 9000, 9300], ["really", 9000, 9300], ["like", 9300, 9700]),
    details: {
      text: "really really like",
      wordColors: { 0: "#111111", 1: "#222222" },
      wordSizes: { 0: 60, 1: 80 },
    },
  },
  {
    name: "mixed-animations-karaoke",
    trackType: "caption",
    display: { from: 12000, to: 15000 },
    words: words(["kara", 12000, 12200, true], ["oke", 12200, 12600]),
    details: {
      text: "kara oke",
      animation: "karaoke",
      animationDuration: 250,
      perWordStaggerMs: 60,
      animations: {
        in: { name: "fadeIn", composition: [{ property: "opacity", from: 0, to: 1 }] },
        out: { name: "scaleOut", composition: [{ property: "scale", from: 1, to: 0 }] },
      },
      appearedColor: "#FFFFFF",
      activeColor: "#A0D83E",
      activeFillColor: "transparent",
      isKeywordColor: "#FFD700",
      preservedColorKeyWord: true,
    },
  },
  {
    name: "gradient-background-transform-aliases",
    trackType: "caption",
    display: { from: 15000, to: 18000 },
    words: words(["boxed", 15000, 15600]),
    details: {
      text: "boxed",
      gradientEnabled: true,
      gradientType: "radial",
      gradientAngle: 120,
      gradientStops: [{ color: "#ffffff", position: 0 }, { color: "#c4b5fd", position: 100 }],
      boxBackgroundEnabled: true,
      boxColor: "#101014",
      boxOpacity: 0.8,
      boxStyle: "gradient",
      boxPaddingX: 24,
      boxPaddingY: 10,
      boxRadius: 12,
      boxRadiusTL: 4,
      boxRadiusTR: 8,
      boxRadiusBL: 6,
      boxRadiusBR: 10,
      boxBorderWidth: 2,
      boxBorderColor: "#ffffff",
      boxBlur: 8,
      boxGradientColorA: "#ffffff",
      boxGradientColorB: "#000000",
      boxGradientAngle: 90,
      boxGradientType: "linear",
      boxShadow2: { enabled: true, color: "#000000", x: 0, y: 4, blur: 12, opacity: 0.5 },
      glow: { enabled: true, color: "#c4b5fd", blur: 18, opacity: 0.9 },
      boxShadow: { x: 2, y: 2, blur: 4, color: "#000000" },
      xPos: 50,
      yPos: 70,
      scaleX: 1.1,
      scaleY: 1.1,
      rotation: 3,
      anchor: "bottom-center",
      effects: {
        shadow: { enabled: true, layers: [{ x: 1, y: 1, blur: 2, color: "#000", opacity: 1 }] },
        glow: { enabled: false, layers: [] },
        stroke: { enabled: true, layers: [{ color: "#fff", width: 2, opacity: 1 }] },
        outline: { enabled: false, layers: [] },
      },
      appliedTemplateId: "ocx-cap-imperial-lime",
    },
  },
  {
    name: "missing-and-unknown-fields",
    trackType: "caption",
    display: { from: 18000, to: 20000 },
    words: words(["future", 18000, 18400]),
    details: {
      text: "future",
      unknownFutureKey: { nested: [1, 2, { deep: true }] },
      anotherUnknown: "keep-me",
      wordColors: {},
    },
  },
  {
    name: "malformed-legacy-data",
    trackType: "caption",
    display: { from: 20000, to: 22000 },
    words: words(["bad", 20000, 20400]),
    details: {
      text: "bad",
      fontSize: "not-a-number",
      wordColors: { abc: "#ffffff", "-1": "#000000", "99": "#123456" },
      wordSizes: { 0: "NaN" },
      lineBreaks: [0, 99],
    },
  },
];

/** A legacy project shape with several caption clips on two caption tracks. */
export const LEGACY_CAPTION_PROJECT = {
  tracks: [
    { id: "track-c1", type: "caption", group: "subtitle", clipIds: ["cap-1", "cap-2"] },
    { id: "track-c2", type: "caption", group: "subtitle", clipIds: ["cap-3"] },
  ],
  clips: Object.fromEntries(
    LEGACY_CAPTION_FIXTURES.slice(0, 3).map((f, i) => [
      `cap-${i + 1}`,
      {
        id: `cap-${i + 1}`,
        type: "caption",
        trackId: i < 2 ? "track-c1" : "track-c2",
        display: f.display,
        trim: { from: 0, to: f.display.to - f.display.from },
        details: { ...f.details, words: f.words },
      },
    ]),
  ),
};
