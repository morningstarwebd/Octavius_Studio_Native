import { updateDetails } from "../engine";
import { dispatchEditorCommand, dispatchEditorCommands } from "../bridge/dispatch-facade";

type EventCallback = (data: any) => void;
const listeners: Map<string, EventCallback[]> = new Map();

export const dispatch = (event: string, data?: any) => {
  if (event === "ADD_ANIMATION") {
    const { id, animations } = data.payload;
    void dispatchEditorCommand(updateDetails(id, { animations }));
    return;
  }

  if (event === "EDIT_OBJECT") {
    const payload = data.payload;
    // Support both formats: { id: { details } } (crop-modal) and { id, details }
    if (payload.id && payload.details) {
      void dispatchEditorCommand(updateDetails(payload.id, payload.details));
    } else {
      // { [clipId]: { details: {...} } } format
      const commands = Object.entries(payload).flatMap(([clipId, update]) =>
        (update as any)?.details ? [updateDetails(clipId, (update as any).details)] : [],
      );
      if (commands.length > 1) void dispatchEditorCommands(commands);
      else if (commands.length === 1) void dispatchEditorCommand(commands[0]);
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
