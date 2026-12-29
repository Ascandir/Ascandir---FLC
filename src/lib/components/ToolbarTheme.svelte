<script lang="ts">
	import { MoonIcon, ScrollIcon } from "@lucide/svelte";
	import { Button } from "@ui-sdk/svelte/button";
	import { usePreference } from "@ui-sdk/svelte/preferences";

	import Tip from "#lib/components/ui/Tip.svelte";
	import { colorScheme } from "#lib/stores/color-scheme.js";

	const scheme = usePreference(colorScheme);
	const night = $derived(scheme.current.value === "nacht");
</script>

<Tip
	label={night ? "Zu Pergament wechseln" : "Zu Nacht wechseln"}
	closeOnPress={false}>
	{#snippet children(props)}
		<Button
			{...props}
			data-variant="ghost"
			data-size="icon"
			onclick={(event: MouseEvent) =>
				colorScheme.set(night ? "pergament" : "nacht", { reason: "press", event })}>
			{#if night}
				<ScrollIcon aria-hidden="true" />
			{:else}
				<MoonIcon aria-hidden="true" />
			{/if}
		</Button>
	{/snippet}
</Tip>
