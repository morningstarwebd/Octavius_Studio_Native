import { chessPiecesSchema, type ChessPiecesProps } from './schema';

export const defaultChessPiecesProps: ChessPiecesProps = chessPiecesSchema.parse({});

export const TOTAL_DURATION_SECONDS =
  defaultChessPiecesProps.entryDurationSeconds +
  defaultChessPiecesProps.holdDurationSeconds +
  defaultChessPiecesProps.exitDurationSeconds;
