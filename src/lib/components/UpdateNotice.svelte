<script lang="ts">
	import { onMount } from "svelte";
	import { getVersion } from "@tauri-apps/api/app";
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { Button } from "@ui-sdk/svelte/button";

	const LATEST = "https://api.github.com/repos/Ascandir/Ascandir---FLC/releases/latest";

	let update = $state<{ version: string; url: string }>();

	const newer = (a: string, b: string) => a.localeCompare(b, "en", { numeric: true }) > 0;

	onMount(async () => {
		try {
			const response = await fetch(LATEST);
			if (!response.ok) return;
			const release: { tag_name: string; html_url: string } = await response.json();
			const version = release.tag_name.replace(/^v/, "");
			if (newer(version, await getVersion())) update = { version, url: release.html_url };
		} catch {
			// Offline: there is simply nothing to announce.
		}
	});
</script>

{#if update}
	<footer class="notice">
		<p>Version {update.version} ist da.</p>
		<Button
			data-variant="solid"
			data-size="sm"
			onclick={() => update && openUrl(update.url)}>
			Herunterladen
		</Button>
		<Button
			data-variant="ghost"
			data-size="sm"
			onclick={() => (update = undefined)}>
			Später
		</Button>
	</footer>
{/if}

<style>
	.notice {
		position: fixed;
		inset-inline: 0;
		bottom: 0;
		z-index: 10;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0.75rem;
		height: 3rem;
		border-top: 1px solid var(--bronze);
		background: var(--rail);
	}
</style>
