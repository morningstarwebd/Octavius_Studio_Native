import { ITinyColor } from "../utils/color";

export type TPropsChange = {
  alpha: number;
  hex: string;
};

export type TPropsComp = {
  rootPrefixCls?: string;
  color: ITinyColor;
  alpha?: number;
  colorBoardHeight?: number;
  onChange: (color: ITinyColor) => void;
  /** Children only ever signal a plain flag (setChange(false)); no updater form. */
  setChange: (value: boolean) => void;
};

export type TPropsCompAlpha = {
  color: ITinyColor;
  alpha?: number;
  onChange: (alpha: number) => void;
  setChange: (value: boolean) => void;
};

export type TPropsMain = {
  alpha: number;
  className?: string;
  hex: string;
  colorBoardHeight?: number;
  onChange: ({ alpha, hex }: TPropsChange) => void;
};

export type TCoords = {
  x: number;
  y: number;
};
