<script lang="ts">
	import "../app.css";
	import "@ui-sdk/core/web.css";

	import { onMount } from "svelte";

	import { registerShortcuts } from "#lib/scripts/shortcuts.svelte.js";
	import { joinStartupServer } from "#lib/scripts/webview.svelte.js";

	let { children } = $props();

	onMount(async () => {
		await joinStartupServer();
		await registerShortcuts();
	});
</script>

{@render children?.()}
