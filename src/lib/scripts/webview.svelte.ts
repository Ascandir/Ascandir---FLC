import { invoke } from "@tauri-apps/api/core";

import { cacheSettings } from "#lib/scripts/settings.svelte.js";
import { servers } from "#lib/scripts/servers.svelte.js";

interface Target {
	id: string;
	label: string;
	url: string;
}

/** Opens a server in its own window. Incognito windows share neither the login nor the cache. */
export async function openServer({ id, label, url }: Target, incognito = false) {
	await cacheSettings.ready;
	await invoke("open_webview", {
		url,
		id,
		title: label,
		incognito,
		devicePixelRatio: window.devicePixelRatio,
		cacheOptions: $state.snapshot(cacheSettings.current)
	});
}

/** Opens the server given with `--join <name or URL>` when the app was started. */
export async function joinStartupServer() {
	const wanted = await invoke<string | null>("startup_server");
	if (!wanted) return;

	await servers.ready;
	const server = servers.current.find(
		({ label, url }) => label.toLowerCase() === wanted.toLowerCase() || url === wanted
	);
	if (server) await openServer(server);
	else if (URL.canParse(wanted)) {
		await openServer({ id: "start", label: new URL(wanted).host, url: wanted });
	}
}
