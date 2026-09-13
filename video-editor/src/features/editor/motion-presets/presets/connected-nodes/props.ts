import { connectedNodesSchema, type ConnectedNodesProps } from './schema';

export const defaultConnectedNodesProps: ConnectedNodesProps = connectedNodesSchema.parse({});
export const TOTAL_DURATION_SECONDS =
  defaultConnectedNodesProps.entryDurationSeconds +
  defaultConnectedNodesProps.holdDurationSeconds +
  defaultConnectedNodesProps.exitDurationSeconds;
