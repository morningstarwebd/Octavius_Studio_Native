"use client";

import { useEffect, useMemo, useState } from "react";
import { Film, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  selectCanvasSize,
  selectPixelAspect,
  selectTimebase,
} from "../engine/selectors";
import { useEngineDispatch, useEngineSelector } from "../engine/engine-provider";
import { setSequenceSettings } from "../engine/commands";
import {
  ASPECT_PRESETS,
  FRAME_RATE_PRESETS,
  RESOLUTION_PRESETS,
  aspectLabel,
  canonicalRational,
  dimensionsForAspect,
  formatFrameRate,
  formatPixelAspect,
  orientationLabel,
  rationalFromFpsInput,
  validateSequenceSettings,
  type SequenceSettingsValues,
} from "./sequence-settings-model";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

const CUSTOM = "custom";

const labelCls = "text-[12px] font-medium text-[#A1A6B0]";
const inputCls =
  "h-[28px] rounded-[5px] border-[#272B31] bg-[#202329] px-2.5 text-[12px] text-[#E6E8ED] shadow-[inset_0_1px_3px_rgba(0,0,0,0.45)] focus-visible:border-[#7771A8] focus-visible:ring-[#7771A8]/35 dark:bg-[#202329]";
const triggerCls =
  "w-full rounded-[5px] border-[#272B31] bg-[#202329] px-2.5 text-[12px] text-[#E6E8ED] shadow-[inset_0_1px_3px_rgba(0,0,0,0.45)] focus-visible:border-[#7771A8] focus-visible:ring-[#7771A8]/35 data-[size=default]:h-[28px] dark:bg-[#202329] dark:hover:bg-[#252930]";

function presetKey(width: number, height: number): string {
  return RESOLUTION_PRESETS.find((p) => p.width === width && p.height === height)?.label ?? CUSTOM;
}

function fpsKey(num: number, den: number): string {
  return FRAME_RATE_PRESETS.find((p) => p.fps.num === num && p.fps.den === den)?.label ?? CUSTOM;
}

/**
 * Ephemeral dialog draft only. The root sequence is mutated exclusively by the
 * canonical SET_SEQUENCE_SETTINGS command on Apply; Cancel dispatches nothing.
 */
export function SequenceSettingsDialog({ open, onOpenChange }: Props) {
  const dispatch = useEngineDispatch();
  const canvas = useEngineSelector(selectCanvasSize);
  const timebase = useEngineSelector(selectTimebase);
  const pixelAspect = useEngineSelector(selectPixelAspect);

  const [width, setWidth] = useState(String(canvas.width));
  const [height, setHeight] = useState(String(canvas.height));
  const [fps, setFps] = useState(formatFrameRate(timebase));
  const [parNum, setParNum] = useState(String(pixelAspect.num));
  const [parDen, setParDen] = useState(String(pixelAspect.den));

  useEffect(() => {
    if (!open) return;
    setWidth(String(canvas.width));
    setHeight(String(canvas.height));
    setFps(formatFrameRate(timebase));
    setParNum(String(pixelAspect.num));
    setParDen(String(pixelAspect.den));
  }, [open, canvas.width, canvas.height, timebase.num, timebase.den, pixelAspect.num, pixelAspect.den]);

  const widthNumber = Number(width);
  const heightNumber = Number(height);
  const parsedFps = rationalFromFpsInput(fps);
  const values: SequenceSettingsValues = {
    width: widthNumber,
    height: heightNumber,
    fps: parsedFps ?? { num: 0, den: 0 },
    pixelAspect: { num: Number(parNum), den: Number(parDen) },
  };
  const errors = useMemo(() => {
    const found = validateSequenceSettings(values);
    if (!parsedFps) found.unshift("Enter a frame rate such as 23.976, 29.97 or 24000/1001.");
    return found;
  }, [width, height, fps, parNum, parDen]);

  const resolution = presetKey(widthNumber, heightNumber);
  const aspect = aspectLabel(widthNumber, heightNumber);
  const orientation = orientationLabel(widthNumber, heightNumber);
  const validDimensions =
    Number.isFinite(widthNumber) && Number.isFinite(heightNumber) && widthNumber > 0 && heightNumber > 0;
  const previewScale = validDimensions
    ? Math.min(116 / widthNumber, 164 / heightNumber)
    : 0;
  const previewWidth = previewScale ? widthNumber * previewScale : 116;
  const previewHeight = previewScale ? heightNumber * previewScale : 164;

  function apply() {
    if (errors.length > 0 || !parsedFps) return;
    dispatch(
      setSequenceSettings({
        width: widthNumber,
        height: heightNumber,
        fpsNum: parsedFps.num,
        fpsDen: parsedFps.den,
        parNum: values.pixelAspect.num,
        parDen: values.pixelAspect.den,
      }),
    );
    onOpenChange(false);
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        showCloseButton={false}
        className="flex max-h-[92vh] w-full max-w-[min(790px,calc(100%-2rem))] flex-col gap-0 overflow-hidden rounded-[7px] border-[#272B31] bg-[#17191E] p-0 shadow-2xl sm:max-w-[min(790px,calc(100%-2rem))]"
      >
        {/* Header */}
        <div className="flex shrink-0 items-start gap-3 border-b border-[#272B31] px-5 py-4">
          <div className="flex size-8 shrink-0 items-center justify-center rounded-[6px] border border-[#272B31] bg-[#1C1F24] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]">
            <Film className="size-4 text-[#A1A6B0]" />
          </div>
          <div className="min-w-0 flex-1">
            <DialogTitle className="text-[15px] leading-tight font-semibold text-[#E6E8ED]">
              Sequence Settings
            </DialogTitle>
            <DialogDescription className="mt-0.5 text-[12px] text-[#A1A6B0]">
              Canvas, frame rate and pixel aspect for the root sequence. Clip positions and durations are preserved.
            </DialogDescription>
          </div>
          <DialogClose asChild>
            <button
              type="button"
              aria-label="Close"
              className="flex size-7 shrink-0 items-center justify-center rounded-[5px] border border-[#272B31] bg-[#1C1F24] text-[#A1A6B0] shadow-[inset_0_1px_0_rgba(255,255,255,0.05)] transition-colors hover:text-white focus-visible:ring-1 focus-visible:ring-[#7771A8] focus-visible:outline-none"
            >
              <X className="size-5" />
            </button>
          </DialogClose>
        </div>

        {/* Settings form + preview */}
        <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-5 py-4">
          <div className="grid grid-cols-1 gap-x-5 gap-y-3 sm:grid-cols-2">
            <div className="flex h-full flex-col justify-end gap-2">
              <Label className={labelCls}>Resolution preset</Label>
              <Select
                value={resolution}
                onValueChange={(key) => {
                  if (key === CUSTOM) return;
                  const preset = RESOLUTION_PRESETS.find((p) => p.label === key);
                  if (preset) {
                    setWidth(String(preset.width));
                    setHeight(String(preset.height));
                  }
                }}
              >
                <SelectTrigger className={triggerCls}><SelectValue /></SelectTrigger>
                <SelectContent>
                  {RESOLUTION_PRESETS.map((p) => (
                    <SelectItem key={p.label} value={p.label}>{p.label}</SelectItem>
                  ))}
                  <SelectItem value={CUSTOM}>Custom</SelectItem>
                </SelectContent>
              </Select>
            </div>

            <div className="flex h-full flex-col justify-end gap-2">
              <Label className={labelCls}>Aspect ratio</Label>
              <Select
                value={aspect}
                onValueChange={(key) => {
                  if (key === CUSTOM) return;
                  const preset = ASPECT_PRESETS.find((a) => a.label === key);
                  if (!preset) return;
                  const next = dimensionsForAspect(widthNumber, preset);
                  setWidth(String(next.width));
                  setHeight(String(next.height));
                }}
              >
                <SelectTrigger className={triggerCls}><SelectValue /></SelectTrigger>
                <SelectContent>
                  {ASPECT_PRESETS.map((a) => (
                    <SelectItem key={a.label} value={a.label}>{a.label}</SelectItem>
                  ))}
                  <SelectItem value={CUSTOM}>Custom</SelectItem>
                </SelectContent>
              </Select>
            </div>

            <div className="flex h-full flex-col justify-end gap-2">
              <Label htmlFor="seq-width" className={labelCls}>Width (px)</Label>
              <Input id="seq-width" inputMode="numeric" value={width} onChange={(e) => setWidth(e.target.value)} className={inputCls} />
            </div>

            <div className="flex h-full flex-col justify-end gap-2">
              <Label htmlFor="seq-height" className={labelCls}>Height (px)</Label>
              <Input id="seq-height" inputMode="numeric" value={height} onChange={(e) => setHeight(e.target.value)} className={inputCls} />
            </div>

            <div className="flex h-full flex-col justify-end gap-2">
              <Label className={labelCls}>Orientation</Label>
              <Select
                value={orientation}
                onValueChange={(value) => {
                  if (value === orientation) return;
                  setWidth(String(heightNumber));
                  setHeight(String(widthNumber));
                }}
              >
                <SelectTrigger className={triggerCls}><SelectValue /></SelectTrigger>
                <SelectContent>
                  <SelectItem value="Landscape">Landscape</SelectItem>
                  <SelectItem value="Portrait">Portrait</SelectItem>
                  <SelectItem value="Square">Square</SelectItem>
                </SelectContent>
              </Select>
            </div>

            <div className="flex h-full flex-col justify-end gap-2">
              <Label className={labelCls}>Frame rate</Label>
              <Select
                value={fpsKey(parsedFps?.num ?? -1, parsedFps?.den ?? -1)}
                onValueChange={(key) => {
                  const preset = FRAME_RATE_PRESETS.find((p) => p.label === key);
                  if (preset) setFps(formatFrameRate(preset.fps));
                }}
              >
                <SelectTrigger className={triggerCls}><SelectValue /></SelectTrigger>
                <SelectContent>
                  {FRAME_RATE_PRESETS.map((p) => (
                    <SelectItem key={p.label} value={p.label}>{p.label}</SelectItem>
                  ))}
                  <SelectItem value={CUSTOM}>Custom</SelectItem>
                </SelectContent>
              </Select>
            </div>

            <div className="flex h-full flex-col justify-end gap-2">
              <Label htmlFor="seq-fps" className={labelCls}>Custom frame rate (fps or num/den)</Label>
              <Input id="seq-fps" value={fps} onChange={(e) => setFps(e.target.value)} className={inputCls} />
            </div>

            <div className="flex h-full flex-col justify-end gap-2">
              <Label className={labelCls}>Pixel aspect ratio</Label>
              <div className="flex items-center gap-2">
                <Input aria-label="Pixel aspect numerator" inputMode="numeric" value={parNum} onChange={(e) => setParNum(e.target.value)} className={`${inputCls} flex-1`} />
                <span className="text-[#777E89]">:</span>
                <Input aria-label="Pixel aspect denominator" inputMode="numeric" value={parDen} onChange={(e) => setParDen(e.target.value)} className={`${inputCls} flex-1`} />
              </div>
            </div>
          </div>

          <div className="flex min-h-[160px] items-center gap-6 rounded-[6px] border border-[#272B31] bg-[#131519] px-5 py-4">
            <div className="flex w-[116px] shrink-0 items-center justify-center">
              <div
                className="rounded-[4px] border border-[#51466F] bg-[#0C0D0F] shadow-[inset_0_1px_0_rgba(255,255,255,0.03)]"
                style={{ width: previewWidth, height: previewHeight }}
              />
            </div>
            <div className="space-y-1.5">
              <div className="text-[13px] font-semibold text-[#E6E8ED]">Resulting canvas</div>
              <div className="text-[12px] text-[#A1A6B0]">
                {validDimensions
                  ? `${widthNumber} × ${heightNumber} · ${aspect} · ${orientation}`
                  : "Enter valid dimensions"}
              </div>
              <div className="text-[12px] text-[#A1A6B0]">
                {parsedFps ? `${formatFrameRate(parsedFps)} fps` : "Invalid frame rate"} · PAR {formatPixelAspect(values.pixelAspect)}
                {parsedFps ? ` · ${canonicalRational(parsedFps.num, parsedFps.den).num}/${canonicalRational(parsedFps.num, parsedFps.den).den}` : ""}
              </div>
            </div>
          </div>

          {errors.length > 0 && (
            <ul className="list-disc space-y-0.5 pl-5 text-[13px] text-destructive">
              {errors.map((error) => <li key={error}>{error}</li>)}
            </ul>
          )}
        </div>

        {/* Footer */}
        <div className="flex shrink-0 items-center justify-end gap-2 border-t border-[#272B31] bg-[#131519] px-5 py-3">
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            className="h-[32px] w-[110px] rounded-[5px] border-[#272B31] bg-[#1C1F24] text-[12px] text-[#E6E8ED] hover:bg-[#252930] hover:text-white max-sm:w-auto max-sm:flex-1"
          >
            Cancel
          </Button>
          <Button
            onClick={apply}
            disabled={errors.length > 0}
            className="h-[32px] w-[104px] rounded-[5px] border-0 bg-[#8B78D6] text-[12px] font-semibold text-[#171321] hover:bg-[#9B89E5] max-sm:w-auto max-sm:flex-1"
          >
            Apply
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
