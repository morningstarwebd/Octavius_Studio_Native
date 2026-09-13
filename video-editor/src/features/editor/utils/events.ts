import { engineStore, updateDetails } from "../engine";

type EventCallback = (data: any) => void;
const listeners: Map<string, EventCallback[]> = new Map();

export const dispatch = (event: string, data?: any) => {
  if (event === "ADD_ANIMATION") {
    const { id, animations } = data.payload;
    engineStore.dispatch(updateDetails(id, { animations }));
    return;
  }

  if (event === "EDIT_OBJECT") {
    const payload = data.payload;
    // Support both formats: { id: { details } } (crop-modal) and { id, details }
    if (payload.id && payload.details) {
      engineStore.dispatch(updateDetails(payload.id, payload.details));
    } else {
      // { [clipId]: { details: {...} } } format
      Object.entries(payload).forEach(([clipId, update]) => {
        if ((update as any)?.details) {
          engineStore.dispatch(updateDetails(clipId, (update as any).details));
        }
      });
    }
    return;
  }

  const cbs = listeners.get(event) || [];
  cbs.forEach(cb => cb(data));
};

export const subscribe = (event: string, callback: EventCallback) => {
  const cbs = listeners.get(event) || [];
  cbs.push(callback);
  listeners.set(event, cbs);
  return () => {
    const cbs = listeners.get(event) || [];
    listeners.set(event, cbs.filter(cb => cb !== callback));
  };
};
