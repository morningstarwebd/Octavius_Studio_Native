"use client";

import React, { useState, useEffect } from "react";
import { Label } from "@/components/ui/label";
import { Slider } from "@/components/ui/slider";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { useEngineDispatch } from "../../engine/engine-provider";
import { updateDetails } from "../../engine/commands";
import { loadFonts } from "../../utils/fonts";
import { ICompactFont } from "../../interfaces/editor";
import type { FontData } from "../../engine/engine-core";
import useDataState from "../../store/use-data-state";
import {
  AlignLeft,
  AlignCenter,
  AlignRight,
  Bold,
  Italic,
  Underline,
  ChevronDown,
} from "lucide-react";

interface SubtitleTypographyProps {
  clipId: string;
  details: Record<string, any>;
  compactFonts: ICompactFont[];
  fonts: FontData[];
}

const getStyleName = (fontName: string): string => {
  const end = fontName.lastIndexOf("-");
  if (end === -1) return "Regular";
  return fontName.substring(end + 1).replace("Italic", " Italic");
};

export function SubtitleTypography({
  clipId,
  details,
  compactFonts,
  fonts,
}: SubtitleTypographyProps) {
  const dispatch = useEngineDispatch();

  // Selected font tracking
  const [selectedFont, setSelectedFont] = useState<ICompactFont | null>(null);

  useEffect(() => {
    const fontFamily = details.fontFamily || "Inter-Regular";
    const currentFont = fonts.find((f) => f.postScriptName === fontFamily || f.name === fontFamily);
    if (currentFont) {
      const compactFont = compactFonts.find((f) => f.family === currentFont.name);
      if (compactFont) {
        setSelectedFont({
          ...compactFont,
          name: getStyleName(currentFont.postScriptName),
        });
      }
    }
  }, [details.fontFamily, fonts, compactFonts]);

  const fontSize = details.fontSize || 32;
  const letterSpacing = parseFloat(String(details.letterSpacing || 0)) || 0;
  const lineHeight = parseFloat(String(details.lineHeight || 1.2)) || 1.2;
  const textAlign = details.textAlign || "center";
  const textDecoration = details.textDecoration || "none";
  const fontStyle = details.fontStyle || "normal";
  const textTransform = details.textTransform || "none";

  const handleFontFamilyChange = async (fontFamilyName: string) => {
    const compact = compactFonts.find((f) => f.family === fontFamilyName);
    if (!compact) return;
    
    const font = compact.default;
    await loadFonts([{ family: font.family, url: font.url }]);
    dispatch(
      updateDetails(clipId, {
        fontFamily: font.family,
        fontUrl: font.url,
      })
    );
  };

  const handleFontStyleChange = async (fontStyleName: string) => {
    if (!selectedFont) return;
    const font = selectedFont.styles.find(
      (s) => getStyleName(s.postScriptName) === fontStyleName
    );
    if (!font) return;

    await loadFonts([{ family: font.family, url: font.url }]);
    dispatch(
      updateDetails(clipId, {
        fontFamily: font.family,
        fontUrl: font.url,
      })
    );
  };

  const updateProp = (updates: Record<string, any>) => {
    dispatch(updateDetails(clipId, updates));
  };

  return (
    <div className="flex flex-col gap-4 py-2 text-zinc-100">
      {/* Target selector */}
      <div className="space-y-1">
        <Label className="text-[10px] text-zinc-500 font-semibold uppercase">Target Mode</Label>
        <Select defaultValue="normal">
          <SelectTrigger className="h-8 bg-zinc-900 border-zinc-800 text-xs">
            <SelectValue placeholder="Target" />
          </SelectTrigger>
          <SelectContent className="bg-zinc-900 border-zinc-800 text-zinc-100">
            <SelectItem value="normal">Normal Words</SelectItem>
            <SelectItem value="power">Power Words</SelectItem>
          </SelectContent>
        </Select>
      </div>

      {/* Font Family */}
      <div className="space-y-1">
        <Label className="text-[10px] text-zinc-500 font-semibold uppercase">Font Family</Label>
        <Select
          value={selectedFont?.family || "Inter"}
          onValueChange={handleFontFamilyChange}
        >
          <SelectTrigger className="h-9 bg-zinc-900 border-zinc-800 text-sm">
            <SelectValue placeholder="Font Family" />
          </SelectTrigger>
          <SelectContent className="bg-zinc-900 border-zinc-800 text-zinc-100 max-h-60">
            {compactFonts.map((f) => (
              <SelectItem key={f.family} value={f.family}>
                {f.family}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>

      {/* Font Style / Weight */}
      {selectedFont && selectedFont.styles.length > 0 && (
        <div className="space-y-1">
          <Label className="text-[10px] text-zinc-500 font-semibold uppercase">Weight / Style</Label>
          <Select
            value={selectedFont.name}
            onValueChange={handleFontStyleChange}
          >
            <SelectTrigger className="h-8 bg-zinc-900 border-zinc-800 text-xs">
              <SelectValue placeholder="Font Style" />
            </SelectTrigger>
            <SelectContent className="bg-zinc-900 border-zinc-800 text-zinc-100">
              {selectedFont.styles.map((s) => {
                const name = getStyleName(s.postScriptName);
                return (
                  <SelectItem key={s.postScriptName} value={name}>
                    {name}
                  </SelectItem>
                );
              })}
            </SelectContent>
          </Select>
        </div>
      )}

      {/* Font Size */}
      <div className="flex flex-col gap-2">
        <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
          <span>Font Size</span>
          <span className="text-emerald-400">{fontSize}px</span>
        </div>
        <Slider
          min={10}
          max={120}
          step={1}
          value={[fontSize]}
          onValueChange={(val) => updateProp({ fontSize: val[0] })}
        />
      </div>

      {/* Letter Spacing */}
      <div className="flex flex-col gap-2">
        <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
          <span>Letter Spacing</span>
          <span className="text-emerald-400">{letterSpacing}px</span>
        </div>
        <Slider
          min={-10}
          max={40}
          step={0.5}
          value={[letterSpacing]}
          onValueChange={(val) => updateProp({ letterSpacing: `${val[0]}px` })}
        />
      </div>

      {/* Line Height */}
      <div className="flex flex-col gap-2">
        <div className="flex justify-between items-center text-xs font-semibold text-zinc-400">
          <span>Line Height</span>
          <span className="text-emerald-400">{lineHeight}</span>
        </div>
        <Slider
          min={0.5}
          max={3}
          step={0.05}
          value={[lineHeight]}
          onValueChange={(val) => updateProp({ lineHeight: val[0] })}
        />
      </div>

      {/* Text Format & Alignment */}
      <div className="grid grid-cols-2 gap-4 pt-2 border-t border-zinc-900">
        {/* Style Options */}
        <div className="space-y-1.5">
          <Label className="text-[10px] text-zinc-500 font-semibold uppercase">Style</Label>
          <div className="flex gap-1">
            <Button
              size="icon"
              variant={textDecoration === "underline" ? "default" : "secondary"}
              className="h-8 w-8"
              onClick={() =>
                updateProp({
                  textDecoration: textDecoration === "underline" ? "none" : "underline",
                })
              }
            >
              <Underline size={14} />
            </Button>
            <Button
              size="icon"
              variant={fontStyle === "italic" ? "default" : "secondary"}
              className="h-8 w-8"
              onClick={() =>
                updateProp({
                  fontStyle: fontStyle === "italic" ? "normal" : "italic",
                })
              }
            >
              <Italic size={14} />
            </Button>
          </div>
        </div>

        {/* Alignment */}
        <div className="space-y-1.5">
          <Label className="text-[10px] text-zinc-500 font-semibold uppercase">Align</Label>
          <div className="flex gap-1">
            <Button
              size="icon"
              variant={textAlign === "left" ? "default" : "secondary"}
              className="h-8 w-8"
              onClick={() => updateProp({ textAlign: "left" })}
            >
              <AlignLeft size={14} />
            </Button>
            <Button
              size="icon"
              variant={textAlign === "center" ? "default" : "secondary"}
              className="h-8 w-8"
              onClick={() => updateProp({ textAlign: "center" })}
            >
              <AlignCenter size={14} />
            </Button>
            <Button
              size="icon"
              variant={textAlign === "right" ? "default" : "secondary"}
              className="h-8 w-8"
              onClick={() => updateProp({ textAlign: "right" })}
            >
              <AlignRight size={14} />
            </Button>
          </div>
        </div>
      </div>

      {/* Text Transform Case */}
      <div className="space-y-1.5">
        <Label className="text-[10px] text-zinc-500 font-semibold uppercase">Case</Label>
        <div className="grid grid-cols-4 gap-1">
          <Button
            variant={textTransform === "none" ? "default" : "secondary"}
            className="text-xs h-7 px-1"
            onClick={() => updateProp({ textTransform: "none" })}
          >
            None
          </Button>
          <Button
            variant={textTransform === "uppercase" ? "default" : "secondary"}
            className="text-xs h-7 px-1"
            onClick={() => updateProp({ textTransform: "uppercase" })}
          >
            AA
          </Button>
          <Button
            variant={textTransform === "lowercase" ? "default" : "secondary"}
            className="text-xs h-7 px-1"
            onClick={() => updateProp({ textTransform: "lowercase" })}
          >
            aa
          </Button>
          <Button
            variant={textTransform === "capitalize" ? "default" : "secondary"}
            className="text-xs h-7 px-1"
            onClick={() => updateProp({ textTransform: "capitalize" })}
          >
            Aa
          </Button>
        </div>
      </div>
    </div>
  );
}
