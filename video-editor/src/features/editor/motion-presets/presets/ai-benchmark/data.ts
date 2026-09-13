/**
 * AI model benchmark data used by the AIBenchmark composition.
 * Numbers are illustrative \"rounded\" snapshot values (not pulled live),
 * so the animation remains deterministic and self-contained.
 */

export type BenchmarkKey = 'mmlu' | 'humaneval' | 'gsm8k' | 'arc' | 'hellaswag';

export type ModelRow = {
  id: string;
  name: string;
  vendor: string;
  color: string;        // primary brand color used for the bar fill
  accent: string;       // secondary color for glow / chip
  scores: Record<BenchmarkKey, number>; // 0-100
};

export const BENCHMARKS: { key: BenchmarkKey; label: string; description: string }[] = [
  { key: 'mmlu',       label: 'MMLU',         description: 'Multitask Language Understanding' },
  { key: 'humaneval',  label: 'HumanEval',    description: 'Python code generation' },
  { key: 'gsm8k',      label: 'GSM8K',        description: 'Grade-school math reasoning' },
  { key: 'arc',        label: 'ARC-AGI',      description: 'Abstraction & reasoning' },
  { key: 'hellaswag',  label: 'HellaSwag',    description: 'Commonsense completion' },
];

/** Visual ordering: top performer first. */
export const MODELS: ModelRow[] = [
  {
    id: 'gpt-4o',
    name: 'GPT-4o',
    vendor: 'OpenAI',
    color: '#10a37f',
    accent: '#74e2c0',
    scores: { mmlu: 88.7, humaneval: 90.2, gsm8k: 92.0, arc: 71.0, hellaswag: 95.3 },
  },
  {
    id: 'claude-3.5-sonnet',
    name: 'Claude 3.5 Sonnet',
    vendor: 'Anthropic',
    color: '#d97757',
    accent: '#f6b18a',
    scores: { mmlu: 89.0, humaneval: 93.7, gsm8k: 91.7, arc: 67.5, hellaswag: 94.5 },
  },
  {
    id: 'gemini-1.5-pro',
    name: 'Gemini 1.5 Pro',
    vendor: 'Google',
    color: '#4c8bf5',
    accent: '#a6c0ff',
    scores: { mmlu: 86.0, humaneval: 84.5, gsm8k: 88.0, arc: 63.2, hellaswag: 92.4 },
  },
  {
    id: 'llama-3.1-405b',
    name: 'Llama 3.1 405B',
    vendor: 'Meta',
    color: '#7a5cff',
    accent: '#b9a8ff',
    scores: { mmlu: 88.6, humaneval: 89.0, gsm8k: 89.5, arc: 60.4, hellaswag: 93.1 },
  },
  {
    id: 'mistral-large-2',
    name: 'Mistral Large 2',
    vendor: 'Mistral',
    color: '#ffb020',
    accent: '#ffd87a',
    scores: { mmlu: 84.3, humaneval: 87.2, gsm8k: 86.4, arc: 55.8, hellaswag: 90.6 },
  },
  {
    id: 'qwen-2.5-72b',
    name: 'Qwen 2.5 72B',
    vendor: 'Alibaba',
    color: '#ff4d6d',
    accent: '#ffa8b3',
    scores: { mmlu: 86.1, humaneval: 86.9, gsm8k: 89.0, arc: 58.7, hellaswag: 91.8 },
  },
];

/** Aggregated overall score = simple mean of all 5 benchmarks. */
export const OVERALL_SCORES = MODELS.map((m) => ({
  id: m.id,
  name: m.name,
  vendor: m.vendor,
  color: m.color,
  accent: m.accent,
  overall:
    (m.scores.mmlu + m.scores.humaneval + m.scores.gsm8k + m.scores.arc + m.scores.hellaswag) / 5,
})).sort((a, b) => b.overall - a.overall);
