export interface FxState {
  master: boolean;
  nrOn: boolean;
  nrStrength: number; // 0..100 (maps to backend strength; not % noise removed)
  nrMode: "subtract" | "wiener" | "rnnoise";
  nrProfile: { start: number; end: number; sampleRate: number; channels: number } | null;
  audition: "cleaned" | "residual";
  gateOn: boolean; // pause expander/gate after NR (auto threshold)
  clickOn: boolean;
  clickSens: number; // 0..100
  clickLarge: boolean;
  humOn: boolean;
  humHz: number; // 50 | 60
  deessOn: boolean;
  levOn: boolean;
  eqOn: boolean;
  lowcut: boolean;
  preset: string; // value: flat|natural|...|custom|c:<name>
  gains: number[]; // 10 bands dB
  warmth: number; // -6..6
  clarity: number;
  air: number;
  satOn: boolean;
  satAmt: number; // 0..100
  loudOn: boolean;
  loudTarget: number; // -14 | -16
  match: boolean; // before level-match
  manualRegions: [number, number][]; // seconds to replace with room tone
  roomTone: [number, number] | null; // explicit user-selected noise-only range (seconds); null = manual fill disabled
}

export const BANDS = [31, 63, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

export interface PresetDef {
  value: string;
  name: string;
  gains: number[];
  lowcut: boolean;
}

export const FACTORY_PRESETS: PresetDef[] = [
  { value: "flat", name: "Flat", gains: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], lowcut: false },
  { value: "natural", name: "Natural", gains: [0, 0, 0, -1.5, -0.5, 0, 0, 0, 0, 0], lowcut: true },
  { value: "warm", name: "Warm", gains: [0, 2, 4, 1, -2, 0, 0, -1, -2, -3], lowcut: true },
  { value: "clear", name: "Clear", gains: [0, 0, -1, -3, -1.5, 0, 2, 4, 3, 3], lowcut: true },
  { value: "radio", name: "Radio", gains: [-6, -2, 3, 0, -3, 0, 4, 6, 2, 0], lowcut: true },
  { value: "podcast", name: "Podcast", gains: [0, 1, 3, 1, -3, -1, 1, 3, 2, 1], lowcut: true },
  { value: "deep", name: "Deep Voice", gains: [0, 3, 5, 2, -2, -1, 0, 0, 0, -1], lowcut: false },
  { value: "bright", name: "Bright/YouTube", gains: [0, 0, -1, -3, -1, 0, 0, 2, 4, 6], lowcut: true },
  { value: "phone", name: "Phone Call", gains: [-15, -15, -15, -9, 2, 8, 10, 4, -12, -15], lowcut: true },
  { value: "boom", name: "Remove Boom", gains: [0, -4, -6, -4, 0, 0, 0, 0, 0, 0], lowcut: true },
];

export const DEFAULT_STATE: FxState = {
  master: true,
  nrOn: true, nrStrength: 85, nrMode: "wiener", nrProfile: null, audition: "cleaned", gateOn: true,
  clickOn: true, clickSens: 50, clickLarge: true,
  humOn: true, humHz: 50,
  deessOn: true, levOn: true,
  eqOn: true, lowcut: true,
  preset: "natural",
  gains: [...FACTORY_PRESETS[1].gains],
  warmth: 0, clarity: 0, air: 0,
  satOn: false, satAmt: 35,
  loudOn: true, loudTarget: -14,
  match: true,
  manualRegions: [],
  roomTone: null,
};

export interface ProcessResult {
  ok: boolean;
  audioBase64: string;
  origAudioBase64: string;
  lufsBefore: number;
  lufsAfter: number;
  peakDbAfter: number;
  durationSec: number;
  sampleRate: number;
  channels: number;
  peaks: [number, number, number][]; // [min, max, rms] per column
  origPeaks: [number, number, number][];
  residualPeaks?: [number, number, number][] | null;
  spectrogram?: { cols: number; rows: number; data: number[] } | null;
  clicks?: number[];
  nrProfileSpectrumDb?: number[];
  speechLeakageDb?: number | null;
  spectrum: number[];
  clicksRemoved: number;
  truePeakDbAfter?: number;
  truePeakDbExported?: number;
  manualFilledRegions?: number;
  nrProfileSource?: string;
  nrProfileDurationSec?: number;
  nrReductionDb?: number | null;
  nrMode?: string;
  audition?: string;
}
