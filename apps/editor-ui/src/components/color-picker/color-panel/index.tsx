import { FC, useState, useRef, useEffect, useCallback, useMemo } from "react";
import Board from "./board";
import Ribbon from "./ribbon";
import Alpha from "./alpha";

import TinyColor, { ITinyColor } from "../utils/color";
import { TPropsMain } from "./types";

const Panel: FC<TPropsMain> = ({ alpha, hex, colorBoardHeight, onChange }) => {
  const node = useRef<HTMLDivElement>(null);
  const changeRef = useRef(false);

  const colorConvert = useMemo(() => {
    const color = new TinyColor(hex) as ITinyColor;
    color.alpha = alpha;
    return color;
  }, [hex, alpha]);

  const [state, setState] = useState({
    color: colorConvert,
    alpha
  });

  useEffect(() => {
    if (!changeRef.current) {
      setState({
        color: colorConvert,
        alpha
      });
    }
  }, [colorConvert, alpha]);

  const handleAlphaChange = useCallback((alpha: number) => {
    changeRef.current = true;
    const { color } = state;
    color.alpha = alpha;

    setState({
      color,
      alpha
    });
    onChange({
      hex: color.toHexString(),
      alpha
    });
  }, [state, onChange]);

  const handleChange = useCallback((color: ITinyColor) => {
    changeRef.current = true;
    const { alpha } = state;
    color.alpha = alpha;

    setState({ ...state, color, alpha: color.alpha });
    onChange({
      hex: color.toHexString(),
      alpha: color.alpha
    });
  }, [state, onChange]);

  const handleSetChange = useCallback((value: boolean) => {
    changeRef.current = value;
  }, []);

  return (
    <div ref={node}>
      <div className="relative">
        <Board
          rootPrefixCls="color-picker-panel"
          color={state.color}
          colorBoardHeight={colorBoardHeight}
          onChange={handleChange}
          setChange={handleSetChange}
        />
        <div className="flex flex-col gap-4">
          <div className="h-2.5">
            <Ribbon
              rootPrefixCls="color-picker-panel"
              color={state.color}
              onChange={handleChange}
              setChange={handleSetChange}
            />
          </div>
          <div className="h-2.5">
            <Alpha
              alpha={state.alpha}
              color={state.color}
              onChange={handleAlphaChange}
              setChange={handleSetChange}
            />
          </div>
        </div>
      </div>
    </div>
  );
};

export default Panel;
