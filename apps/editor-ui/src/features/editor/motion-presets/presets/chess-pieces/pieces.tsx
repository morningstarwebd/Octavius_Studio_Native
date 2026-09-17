import React from 'react';

const VB = 200;
const baseY = 175;
const cx = 100;

// Each piece is drawn inside a 200x200 viewBox, centered at x=100, with the
// base sitting at y=175. The fill takes a CSS color so it can be themed.

const Base: React.FC<{ children: React.ReactNode }> = ({ children }) => (
  <g>
    <ellipse
      cx={cx}
      cy={baseY + 8}
      rx="62"
      ry="9"
      fill="rgba(0,0,0,0.35)"
    />
    {children}
  </g>
);

export const Pawn: React.FC<{ color: string }> = ({ color }) => (
  <Base>
    <g fill={color}>
      <path d="M 60 175 L 140 175 L 132 162 L 68 162 Z" />
      <path d="M 64 162 Q 100 150 136 162 L 128 150 L 72 150 Z" />
      <rect x="70" y="142" width="60" height="10" rx="3" />
      <path d="M 78 142 Q 100 100 122 142 Q 110 134 100 134 Q 90 134 78 142 Z" />
      <circle cx={cx} cy="92" r="16" />
    </g>
  </Base>
);

export const Rook: React.FC<{ color: string }> = ({ color }) => (
  <Base>
    <g fill={color}>
      <path d="M 56 175 L 144 175 L 136 160 L 64 160 Z" />
      <path d="M 62 160 L 138 160 L 130 148 L 70 148 Z" />
      <rect x="68" y="92" width="64" height="56" rx="6" />
      <path d="M 60 92 L 140 92 L 140 78 L 130 78 L 130 64 L 118 64 L 118 78 L 102 78 L 102 64 L 98 64 L 98 78 L 82 78 L 82 64 L 70 64 L 70 78 L 60 78 Z" />
    </g>
  </Base>
);

export const Knight: React.FC<{ color: string }> = ({ color }) => (
  <Base>
    <g fill={color}>
      <path d="M 56 175 L 144 175 L 138 160 L 64 160 Z" />
      <path d="M 64 160 L 134 160 L 128 148 L 70 148 Z" />
      <path
        d="M 78 148
           L 78 110
           Q 60 102 64 78
           Q 68 56 92 50
           Q 116 46 130 60
           Q 144 76 138 96
           L 132 110
           L 130 134
           L 130 148
           Z"
      />
      <circle cx="86" cy="78" r="5" fill="rgba(0,0,0,0.55)" />
      <path
        d="M 70 96 Q 80 92 92 96 L 92 100 Q 80 96 70 100 Z"
        fill="rgba(0,0,0,0.55)"
      />
    </g>
  </Base>
);

export const Queen: React.FC<{ color: string }> = ({ color }) => (
  <Base>
    <g fill={color}>
      <path d="M 56 175 L 144 175 L 134 160 L 66 160 Z" />
      <path d="M 64 160 L 136 160 L 128 148 L 72 148 Z" />
      <path d="M 70 148 L 130 148 L 122 110 L 78 110 Z" />
      <path d="M 78 110 L 70 64 L 86 80 L 100 50 L 114 80 L 130 64 L 122 110 Z" />
      <circle cx="70" cy="58" r="7" />
      <circle cx="100" cy="44" r="7" />
      <circle cx="130" cy="58" r="7" />
    </g>
  </Base>
);

export const King: React.FC<{ color: string }> = ({ color }) => (
  <Base>
    <g fill={color}>
      <path d="M 56 175 L 144 175 L 134 160 L 66 160 Z" />
      <path d="M 64 160 L 136 160 L 128 148 L 72 148 Z" />
      <path d="M 70 148 L 130 148 L 124 120 L 76 120 Z" />
      <path d="M 80 120 L 120 120 L 120 90 L 110 90 L 110 70 L 90 70 L 90 90 L 80 90 Z" />
      <rect x="96" y="40" width="8" height="44" />
      <rect x="82" y="54" width="36" height="8" />
    </g>
  </Base>
);

export type PieceKey = 'king' | 'queen' | 'pawn' | 'knight' | 'rook';

export const PIECE_ORDER: PieceKey[] = ['king', 'queen', 'pawn', 'knight', 'rook'];

export const PIECE_LABELS: Record<PieceKey, string> = {
  king: 'KING',
  queen: 'QUEEN',
  pawn: 'PAWN',
  knight: 'KNIGHT',
  rook: 'ROOK',
};

const Pieces: Record<PieceKey, React.FC<{ color: string }>> = {
  king: King,
  queen: Queen,
  pawn: Pawn,
  knight: Knight,
  rook: Rook,
};

// Must be declared before `<Piece />` uses it. Defining it after as a `const`
// leaves the binding in the temporal dead zone when the module is first
// evaluated, which causes React to receive `undefined` as an element type
// ("Element type is invalid" inside PieceFill's render path).
const PieceFill: React.FC<{ kind: PieceKey }> = ({ kind }) => {
  const C = Pieces[kind];
  return <C color="currentColor" />;
};
export const Piece: React.FC<{ kind: PieceKey; color: string }> = ({
  kind,
  color,
}) => {
  const C = Pieces[kind];
  return (
    <svg
viewBox="0 0 200 200"
      width="100%"
      height="100%"
      style={{ display: 'block' }}
    >
      <defs>
        <linearGradient id="piece-grad" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity="1" />
          <stop offset="60%" stopColor={color} stopOpacity="0.92" />
          <stop offset="100%" stopColor={color} stopOpacity="0.7" />
        </linearGradient>
      </defs>
      <g>
        <PieceFill kind={kind} />
      </g>
    </svg>
  );
};


export { VB as PIECE_VIEWBOX };
