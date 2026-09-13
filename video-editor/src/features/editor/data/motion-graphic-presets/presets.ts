import type { ComponentType } from "react";
import type { ZodTypeAny } from "zod";
import type { PresetMeta, PresetEntry } from "./registry";

import { HelloWorld } from "../../motion-presets/presets/hello-world/Composition";
import { helloWorldMeta } from "../../motion-presets/presets/hello-world/meta";
import { defaultHelloWorldProps } from "../../motion-presets/presets/hello-world/props";
import { helloWorldSchema } from "../../motion-presets/presets/hello-world/schema";

import { AIBenchmark } from "../../motion-presets/presets/ai-benchmark/Composition";
import { aiBenchmarkMeta } from "../../motion-presets/presets/ai-benchmark/meta";
import { defaultAIBenchmarkProps } from "../../motion-presets/presets/ai-benchmark/props";
import { aiBenchmarkSchema } from "../../motion-presets/presets/ai-benchmark/schema";

import { BarChartSquare, BarChartVertical, BarChartLandscape } from "../../motion-presets/presets/bar-chart/Composition";
import { barChartMeta } from "../../motion-presets/presets/bar-chart/meta";
import { defaultBarChartProps } from "../../motion-presets/presets/bar-chart/props";
import { barChartSchema } from "../../motion-presets/presets/bar-chart/schema";

import { BenchmarkBarsSquare, BenchmarkBarsVertical, BenchmarkBarsLandscape } from "../../motion-presets/presets/benchmark-bars/Composition";
import { benchmarkBarsMeta } from "../../motion-presets/presets/benchmark-bars/meta";
import { defaultBenchmarkBarsProps } from "../../motion-presets/presets/benchmark-bars/props";
import { benchmarkBarsSchema } from "../../motion-presets/presets/benchmark-bars/schema";

import { ChessPiecesSquare, ChessPiecesVertical, ChessPiecesLandscape } from "../../motion-presets/presets/chess-pieces/Composition";
import { chessPiecesMeta } from "../../motion-presets/presets/chess-pieces/meta";
import { defaultChessPiecesProps } from "../../motion-presets/presets/chess-pieces/props";
import { chessPiecesSchema } from "../../motion-presets/presets/chess-pieces/schema";

import { ColoredBarChartSquare, ColoredBarChartVertical, ColoredBarChartLandscape } from "../../motion-presets/presets/colored-bar-chart/Composition";
import { coloredBarChartMeta } from "../../motion-presets/presets/colored-bar-chart/meta";
import { defaultColoredBarChartProps } from "../../motion-presets/presets/colored-bar-chart/props";
import { coloredBarChartSchema } from "../../motion-presets/presets/colored-bar-chart/schema";

import { ConnectedNodesSquare, ConnectedNodesVertical, ConnectedNodesLandscape } from "../../motion-presets/presets/connected-nodes/Composition";
import { connectedNodesMeta } from "../../motion-presets/presets/connected-nodes/meta";
import { defaultConnectedNodesProps } from "../../motion-presets/presets/connected-nodes/props";
import { connectedNodesSchema } from "../../motion-presets/presets/connected-nodes/schema";

import { CounterStatsSquare, CounterStatsVertical, CounterStatsLandscape } from "../../motion-presets/presets/counter-stats/Composition";
import { counterStatsMeta } from "../../motion-presets/presets/counter-stats/meta";
import { defaultCounterStatsProps } from "../../motion-presets/presets/counter-stats/props";
import { counterStatsSchema } from "../../motion-presets/presets/counter-stats/schema";

import { CreatedForSquare, CreatedForVertical, CreatedForLandscape } from "../../motion-presets/presets/created-for/Composition";
import { createdForMeta } from "../../motion-presets/presets/created-for/meta";
import { defaultCreatedForProps } from "../../motion-presets/presets/created-for/props";
import { createdForSchema } from "../../motion-presets/presets/created-for/schema";

import { DiamondCounterSquare, DiamondCounterVertical, DiamondCounterLandscape } from "../../motion-presets/presets/diamond-counter/Composition";
import { diamondCounterMeta } from "../../motion-presets/presets/diamond-counter/meta";
import { defaultDiamondCounterProps } from "../../motion-presets/presets/diamond-counter/props";
import { diamondCounterSchema } from "../../motion-presets/presets/diamond-counter/schema";

import { DvdBounceSquare, DvdBounceVertical, DvdBounceLandscape } from "../../motion-presets/presets/dvd-bounce/Composition";
import { dvdBounceMeta } from "../../motion-presets/presets/dvd-bounce/meta";
import { defaultDvdBounceProps } from "../../motion-presets/presets/dvd-bounce/props";
import { dvdBounceSchema } from "../../motion-presets/presets/dvd-bounce/schema";

import { GlowingFishLoaderSquare, GlowingFishLoaderVertical, GlowingFishLoaderLandscape } from "../../motion-presets/presets/glowing-fish-loader/Composition";
import { glowingFishLoaderMeta } from "../../motion-presets/presets/glowing-fish-loader/meta";
import { defaultGlowingFishLoaderProps } from "../../motion-presets/presets/glowing-fish-loader/props";
import { glowingFishLoaderSchema } from "../../motion-presets/presets/glowing-fish-loader/schema";

import { GoldPriceHistogramSquare, GoldPriceHistogramVertical, GoldPriceHistogramLandscape } from "../../motion-presets/presets/gold-price-histogram/Composition";
import { goldPriceHistogramMeta } from "../../motion-presets/presets/gold-price-histogram/meta";
import { defaultGoldPriceHistogramProps } from "../../motion-presets/presets/gold-price-histogram/props";
import { goldPriceHistogramSchema } from "../../motion-presets/presets/gold-price-histogram/schema";

import { LivingSilhouetteSquare, LivingSilhouetteVertical, LivingSilhouetteLandscape } from "../../motion-presets/presets/living-silhouette/Composition";
import { livingSilhouetteMeta } from "../../motion-presets/presets/living-silhouette/meta";
import { defaultLivingSilhouetteProps } from "../../motion-presets/presets/living-silhouette/props";
import { livingSilhouetteSchema } from "../../motion-presets/presets/living-silhouette/schema";

import { ProgressBarSquare, ProgressBarVertical, ProgressBarLandscape } from "../../motion-presets/presets/progress-bar/Composition";
import { progressBarMeta } from "../../motion-presets/presets/progress-bar/meta";
import { defaultProgressBarProps } from "../../motion-presets/presets/progress-bar/props";
import { progressBarSchema } from "../../motion-presets/presets/progress-bar/schema";

import { TextVanishingWallSquare, TextVanishingWallVertical, TextVanishingWallLandscape } from "../../motion-presets/presets/text-vanishing-wall/Composition";
import { textVanishingWallMeta } from "../../motion-presets/presets/text-vanishing-wall/meta";
import { defaultTextVanishingWallProps } from "../../motion-presets/presets/text-vanishing-wall/props";
import { textVanishingWallSchema } from "../../motion-presets/presets/text-vanishing-wall/schema";

import { TypewriterHighlightSquare, TypewriterHighlightVertical, TypewriterHighlightLandscape } from "../../motion-presets/presets/typewriter-highlight/Composition";
import { typewriterHighlightMeta } from "../../motion-presets/presets/typewriter-highlight/meta";
import { defaultTypewriterHighlightProps } from "../../motion-presets/presets/typewriter-highlight/props";
import { typewriterHighlightSchema } from "../../motion-presets/presets/typewriter-highlight/schema";

import { WordRotationSquare, WordRotationVertical, WordRotationLandscape } from "../../motion-presets/presets/word-rotation/Composition";
import { wordRotationMeta } from "../../motion-presets/presets/word-rotation/meta";
import { defaultWordRotationProps } from "../../motion-presets/presets/word-rotation/props";
import { wordRotationSchema } from "../../motion-presets/presets/word-rotation/schema";

type ComponentMap = Record<string, ComponentType<any>>;

function makeEntry(
  meta: Record<string, unknown>,
  components: { square?: ComponentType<any>; vertical?: ComponentType<any>; landscape?: ComponentType<any>; default?: ComponentType<any> },
  defaultProps: Record<string, unknown>,
  schema: ZodTypeAny,
): PresetEntry {
  return {
    meta: meta as unknown as PresetMeta,
    defaultProps,
    schema,
    getComponent: (variant?: string) => {
      if (components.default) return components.default;
      if (variant === "square" && components.square) return components.square;
      if (variant === "vertical" && components.vertical) return components.vertical;
      if (variant === "landscape" && components.landscape) return components.landscape;
      return (components.square || components.landscape || components.default)!;
    },
  };
}

const _presets: Record<string, PresetEntry> = {
  "hello-world": makeEntry(helloWorldMeta as unknown as Record<string, unknown>, { default: HelloWorld }, defaultHelloWorldProps as unknown as Record<string, unknown>, helloWorldSchema),
  "ai-benchmark": makeEntry(aiBenchmarkMeta as unknown as Record<string, unknown>, { default: AIBenchmark }, defaultAIBenchmarkProps as unknown as Record<string, unknown>, aiBenchmarkSchema),
  "bar-chart": makeEntry(barChartMeta as unknown as Record<string, unknown>, { square: BarChartSquare, vertical: BarChartVertical, landscape: BarChartLandscape }, defaultBarChartProps as unknown as Record<string, unknown>, barChartSchema),
  "benchmark-bars": makeEntry(benchmarkBarsMeta as unknown as Record<string, unknown>, { square: BenchmarkBarsSquare, vertical: BenchmarkBarsVertical, landscape: BenchmarkBarsLandscape }, defaultBenchmarkBarsProps as unknown as Record<string, unknown>, benchmarkBarsSchema),
  "chess-pieces": makeEntry(chessPiecesMeta as unknown as Record<string, unknown>, { square: ChessPiecesSquare, vertical: ChessPiecesVertical, landscape: ChessPiecesLandscape }, defaultChessPiecesProps as unknown as Record<string, unknown>, chessPiecesSchema),
  "colored-bar-chart": makeEntry(coloredBarChartMeta as unknown as Record<string, unknown>, { square: ColoredBarChartSquare, vertical: ColoredBarChartVertical, landscape: ColoredBarChartLandscape }, defaultColoredBarChartProps as unknown as Record<string, unknown>, coloredBarChartSchema),
  "connected-nodes": makeEntry(connectedNodesMeta as unknown as Record<string, unknown>, { square: ConnectedNodesSquare, vertical: ConnectedNodesVertical, landscape: ConnectedNodesLandscape }, defaultConnectedNodesProps as unknown as Record<string, unknown>, connectedNodesSchema),
  "counter-stats": makeEntry(counterStatsMeta as unknown as Record<string, unknown>, { square: CounterStatsSquare, vertical: CounterStatsVertical, landscape: CounterStatsLandscape }, defaultCounterStatsProps as unknown as Record<string, unknown>, counterStatsSchema),
  "created-for": makeEntry(createdForMeta as unknown as Record<string, unknown>, { square: CreatedForSquare, vertical: CreatedForVertical, landscape: CreatedForLandscape }, defaultCreatedForProps as unknown as Record<string, unknown>, createdForSchema),
  "diamond-counter": makeEntry(diamondCounterMeta as unknown as Record<string, unknown>, { square: DiamondCounterSquare, vertical: DiamondCounterVertical, landscape: DiamondCounterLandscape }, defaultDiamondCounterProps as unknown as Record<string, unknown>, diamondCounterSchema),
  "dvd-bounce": makeEntry(dvdBounceMeta as unknown as Record<string, unknown>, { square: DvdBounceSquare, vertical: DvdBounceVertical, landscape: DvdBounceLandscape }, defaultDvdBounceProps as unknown as Record<string, unknown>, dvdBounceSchema),
  "glowing-fish-loader": makeEntry(glowingFishLoaderMeta as unknown as Record<string, unknown>, { square: GlowingFishLoaderSquare, vertical: GlowingFishLoaderVertical, landscape: GlowingFishLoaderLandscape }, defaultGlowingFishLoaderProps as unknown as Record<string, unknown>, glowingFishLoaderSchema),
  "gold-price-histogram": makeEntry(goldPriceHistogramMeta as unknown as Record<string, unknown>, { square: GoldPriceHistogramSquare, vertical: GoldPriceHistogramVertical, landscape: GoldPriceHistogramLandscape }, defaultGoldPriceHistogramProps as unknown as Record<string, unknown>, goldPriceHistogramSchema),
  "living-silhouette": makeEntry(livingSilhouetteMeta as unknown as Record<string, unknown>, { square: LivingSilhouetteSquare, vertical: LivingSilhouetteVertical, landscape: LivingSilhouetteLandscape }, defaultLivingSilhouetteProps as unknown as Record<string, unknown>, livingSilhouetteSchema),
  "progress-bar": makeEntry(progressBarMeta as unknown as Record<string, unknown>, { square: ProgressBarSquare, vertical: ProgressBarVertical, landscape: ProgressBarLandscape }, defaultProgressBarProps as unknown as Record<string, unknown>, progressBarSchema),
  "text-vanishing-wall": makeEntry(textVanishingWallMeta as unknown as Record<string, unknown>, { square: TextVanishingWallSquare, vertical: TextVanishingWallVertical, landscape: TextVanishingWallLandscape }, defaultTextVanishingWallProps as unknown as Record<string, unknown>, textVanishingWallSchema),
  "typewriter-highlight": makeEntry(typewriterHighlightMeta as unknown as Record<string, unknown>, { square: TypewriterHighlightSquare, vertical: TypewriterHighlightVertical, landscape: TypewriterHighlightLandscape }, defaultTypewriterHighlightProps as unknown as Record<string, unknown>, typewriterHighlightSchema),
  "word-rotation": makeEntry(wordRotationMeta as unknown as Record<string, unknown>, { square: WordRotationSquare, vertical: WordRotationVertical, landscape: WordRotationLandscape }, defaultWordRotationProps as unknown as Record<string, unknown>, wordRotationSchema),
};

export const motionGraphicPresets = Object.freeze(_presets);

export function getPreset(slug: string): PresetEntry | undefined {
  return _presets[slug];
}

export function getPresetComponent(slug: string, variant?: string): ComponentType<any> | undefined {
  const entry = _presets[slug];
  if (!entry) return undefined;
  return entry.getComponent(variant);
}
