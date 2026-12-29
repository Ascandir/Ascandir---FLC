import { invoke } from "@tauri-apps/api/core";

import { cacheSettings, incognito } from "#lib/scripts/settings.svelte.js";
import { servers } from "#lib/scripts/servers.svelte.js";

export async function openWebview(url: string, id: string, title: string) {
	try {
		await Promise.all([cacheSettings.ready, incognito.ready]);
		await invoke("open_webview", {
			url,
			id,
			title,
			incognito: incognito.current,
			devicePixelRatio: window.devicePixelRatio,
			cacheOptions: $state.snapshot(cacheSettings.current)
		});
	} catch (error) {
		console.error("Failed to open webview:", error);
		throw error;
	}
}

/** Opens the server given with `--join <name or URL>` when the app was started. */
export async function joinStartupServer() {
	const wanted = await invoke<string | null>("startup_server");
	if (!wanted) return;

	await servers.ready;
	const server = servers.current.find(
		({ label, url }) => label.toLowerCase() === wanted.toLowerCase() || url === wanted
	);
	if (server) await openWebview(server.url, server.id, server.label);
	else if (URL.canParse(wanted)) await openWebview(wanted, "start", new URL(wanted).host);
}
