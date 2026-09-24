import { browserService } from "@/features/browser-agent";

export async function buildBrowserContext(): Promise<string> {
	try {
		const status = await browserService.status();
		const observation = status.observation;
		if (!status.running || !observation) return "";
		return [
			"BROWSER SESSION:",
			`Current page: ${observation.url}`,
			`Title: ${observation.title}`,
			`Controller: ${observation.owner}`,
			`Authentication: ${observation.authState}`,
			`Page state: ${observation.pageStateId}`,
		].join("\n");
	} catch {
		return "";
	}
}
