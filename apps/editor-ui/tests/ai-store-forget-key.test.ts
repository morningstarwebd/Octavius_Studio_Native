import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * P2-13: "Clear provider" must drop the connection descriptor, not just
 * the vault credential. Keeping `connection` left the panel showing
 * Connected (hasConnection = Boolean(connection)) with no credential, so
 * sending failed downstream as AI_NOT_CONFIGURED instead of prompting
 * the user to configure a provider.
 */
import { useAIStore } from "../src/features/editor/ai/store/ai-store";

test("P2-13: forgetKey clears the connection descriptor as well as the vault", async () => {
	useAIStore.getState().setConnection({
		id: "openai",
		label: "OpenAI",
		baseUrl: "https://api.openai.com/v1",
		model: "gpt-x",
		// biome-ignore lint/suspicious/noExplicitAny: minimal connection double
	} as any);
	assert.ok(useAIStore.getState().connection, "setup: connected");

	const transport = {
		invoke: async () => true,
		registerChannel: () => null,
		// biome-ignore lint/suspicious/noExplicitAny: minimal transport double
	} as any;
	await useAIStore.getState().forgetKey(true, transport);

	assert.equal(
		useAIStore.getState().connection,
		null,
		"connection descriptor dropped — panel must not show Connected",
	);
	assert.equal(useAIStore.getState().gateway?.connected, false);
});
