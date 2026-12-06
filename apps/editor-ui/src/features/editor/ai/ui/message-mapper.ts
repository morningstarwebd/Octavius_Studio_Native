import type { UIMessage } from "ai";
import type { Message, ToolInvocation } from "@/components/ui/chat-message";

export interface ApprovalRequest {
  /** AI SDK approval id (from part.approval.id). Must be passed to addToolApprovalResponse. */
  approvalId: string;
  /** UI key + legacy fallback. */
  toolCallId: string;
  toolName: string;
  args: unknown;
}

/** Extract pending tool-approval requests from the current messages. */
export function extractApprovals(messages: UIMessage[]): ApprovalRequest[] {
  const out: ApprovalRequest[] = [];
  for (const m of messages) {
    for (const p of (m.parts as any[]) ?? []) {
      if (p.type?.startsWith("tool-") && p.state === "approval-requested") {
        out.push({
          approvalId: p.approval?.id ?? p.toolCallId,
          toolCallId: p.toolCallId,
          toolName:
            p.toolName ??
            (typeof p.type === "string" && p.type.startsWith("tool-")
              ? p.type.slice(5)
              : "unknown-tool"),
          args: p.input,
        });
      }
    }
  }
  return out;
}

/**
 * Convert v7 UIMessage parts into the legacy shape the existing ChatMessage
 * component expects (text / reasoning / tool-invocation). Keeps us reusing
 * ChatMessage without rewriting its rendering.
 */
export function toLegacyMessages(messages: UIMessage[]): Message[] {
  return messages.map((m) => {
    const parts: Message["parts"] = [];
    let content = "";
    // Reasoning models frequently answer inside their reasoning stream and emit
    // no separate text part. Keeping the text means the message is never
    // silently empty.
    let reasoningText = "";

    for (const p of (m.parts as any[]) ?? []) {
      const type: string = p.type ?? "";
      if (type === "text") {
        content += p.text ?? "";
        parts.push({ type: "text", text: p.text ?? "" });
      } else if (type === "reasoning") {
        // AI SDK v7 `ReasoningUIPart` carries the text in `text`. Reading
        // `p.reasoning` (the v5 shape) always yielded "", so every reasoning
        // event from a reasoning-first model rendered as an EMPTY block — the
        // model was answering, and the UI showed nothing at all.
        const reasoning: string = p.text ?? p.reasoning ?? "";
        if (reasoning) {
          parts.push({ type: "reasoning", reasoning });
          reasoningText += reasoning;
        }
      } else if (type.startsWith("tool-")) {
        const toolName: string = p.toolName ?? type.replace("tool-", "");
        const toolCallId: string = p.toolCallId;
        const args = p.input;
        if (p.state === "input-streaming" || p.state === "input-available") {
          parts.push({
            type: "tool-invocation",
            toolInvocation: {
              state: p.state === "input-streaming" ? "partial-call" : "call",
              toolName,
              toolCallId,
              args,
            } as ToolInvocation,
          });
        } else if (p.state === "output-available") {
          parts.push({
            type: "tool-invocation",
            toolInvocation: {
              state: "result",
              toolName,
              toolCallId,
              args,
              result: p.output,
            } as ToolInvocation,
          });
        } else if (p.state === "output-error") {
          parts.push({
            type: "tool-invocation",
            toolInvocation: {
              state: "result",
              toolName,
              toolCallId,
              args,
              result: { error: p.errorText ?? "Tool error" },
            } as ToolInvocation,
          });
        } else if (p.state === "approval-requested") {
          parts.push({
            type: "tool-invocation",
            toolInvocation: { state: "call", toolName, toolCallId, args } as ToolInvocation,
          });
        } else if (p.state === "approval-responded") {
          parts.push({
            type: "tool-invocation",
            toolInvocation: {
              state: "result",
              toolName,
              toolCallId,
              args,
              // P2-15: a DENIED approval must render as cancelled (red X),
              // not the green done check — ToolActivity keys off __cancelled.
              result: p.approval?.approved
                ? { approved: true }
                : { approved: false, __cancelled: true },
            } as ToolInvocation,
          });
        }
      }
    }

    return {
      id: m.id,
      role: m.role,
      content: content.trim() ? content : reasoningText,
      parts,
    } as Message;
  });
}
