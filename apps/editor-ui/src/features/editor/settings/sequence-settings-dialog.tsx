"use client";

import { useEffect, useMemo, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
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
  const previewRatio = Math.max(1, widthNumber) / Math.max(1, heightNumber);
  const previewWidth = previewRatio >= 1 ? 200 : 200 * previewRatio;
  const previewHeight = previewRatio >= 1 ? 200 / previewRatio : 200;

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
      <DialogContent className="max-w-[640px]">
        <DialogHeader>
          <DialogTitle>Sequence Settings</DialogTitle>
          <DialogDescription>
            Canvas, frame rate and pixel aspect for the root sequence. Clip positions and durations are preserved.
          </DialogDescription>
        </DialogHeader>

        <div className="grid grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <Label>Resolution preset</Label>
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
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                {RESOLUTION_PRESETS.map((p) => (
                  <SelectItem key={p.label} value={p.label}>{p.label}</SelectItem>
                ))}
                <SelectItem value={CUSTOM}>Custom</SelectItem>
              </SelectContent>
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label>Aspect ratio</Label>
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
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                {ASPECT_PRESETS.map((a) => (
                  <SelectItem key={a.label} value={a.label}>{a.label}</SelectItem>
                ))}
                <SelectItem value={CUSTOM}>Custom</SelectItem>
              </SelectContent>
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="seq-width">Width (px)</Label>
            <Input id="seq-width" inputMode="numeric" value={width} onChange={(e) => setWidth(e.target.value)} />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="seq-height">Height (px)</Label>
            <Input id="seq-height" inputMode="numeric" value={height} onChange={(e) => setHeight(e.target.value)} />
          </div>

          <div className="space-y-1.5">
            <Label>Orientation</Label>
            <Select
              value={orientation}
              onValueChange={(value) => {
                if (value === orientation) return;
                setWidth(String(heightNumber));
                setHeight(String(widthNumber));
              }}
            >
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                <SelectItem value="Landscape">Landscape</SelectItem>
                <SelectItem value="Portrait">Portrait</SelectItem>
                <SelectItem value="Square">Square</SelectItem>
              </SelectContent>
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label>Frame rate</Label>
            <Select
              value={fpsKey(parsedFps?.num ?? -1, parsedFps?.den ?? -1)}
              onValueChange={(key) => {
                const preset = FRAME_RATE_PRESETS.find((p) => p.label === key);
                if (preset) setFps(formatFrameRate(preset.fps));
              }}
            >
              <SelectTrigger><SelectValue /></SelectTrigger>
              <SelectContent>
                {FRAME_RATE_PRESETS.map((p) => (
                  <SelectItem key={p.label} value={p.label}>{p.label}</SelectItem>
                ))}
                <SelectItem value={CUSTOM}>Custom</SelectItem>
              </SelectContent>
            </Select>
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="seq-fps">Custom frame rate (fps or num/den)</Label>
            <Input id="seq-fps" value={fps} onChange={(e) => setFps(e.target.value)} />
          </div>

          <div className="space-y-1.5">
            <Label>Pixel aspect ratio</Label>
            <div className="flex items-center gap-2">
              <Input aria-label="Pixel aspect numerator" inputMode="numeric" value={parNum} onChange={(e) => setParNum(e.target.value)} />
              <span className="text-muted-foreground">:</span>
              <Input aria-label="Pixel aspect denominator" inputMode="numeric" value={parDen} onChange={(e) => setParDen(e.target.value)} />
            </div>
          </div>
        </div>

        <div className="flex items-center gap-4 rounded-md border border-border bg-muted/30 p-3">
          <div className="flex h-[120px] w-[140px] shrink-0 items-center justify-center rounded bg-background/60">
            <div
              className="border border-primary/60 bg-primary/10"
              style={{ width: Math.min(previewWidth, 130), height: Math.min(previewHeight, 110) }}
            />
          </div>
          <div className="space-y-1 text-xs">
            <div className="font-medium">Resulting canvas</div>
            <div className="text-muted-foreground">
              {Number.isFinite(widthNumber) && Number.isFinite(heightNumber)
                ? `${widthNumber} × ${heightNumber} · ${aspect} · ${orientation}`
                : "Enter valid dimensions"}
            </div>
            <div className="text-muted-foreground">
              {parsedFps ? `${formatFrameRate(parsedFps)} fps` : "Invalid frame rate"} · PAR {formatPixelAspect(values.pixelAspect)}
              {parsedFps ? ` · ${canonicalRational(parsedFps.num, parsedFps.den).num}/${canonicalRational(parsedFps.num, parsedFps.den).den}` : ""}
            </div>
          </div>
        </div>

        {errors.length > 0 && (
          <ul className="list-disc space-y-0.5 pl-5 text-xs text-destructive">
            {errors.map((error) => <li key={error}>{error}</li>)}
          </ul>
        )}

        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>Cancel</Button>
          <Button onClick={apply} disabled={errors.length > 0}>Apply</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
