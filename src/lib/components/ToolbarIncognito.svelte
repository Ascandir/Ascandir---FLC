<script lang="ts">
	import { HatGlassesIcon } from "@lucide/svelte";
	import { Toggle } from "@ui-sdk/svelte/toggle";

	import Tip from "#lib/components/ui/Tip.svelte";
	import { incognito } from "#lib/scripts/settings.svelte.js";
</script>

<Tip
	label="Inkognito"
	description="Neue Foundry-Fenster starten ohne Anmeldung und ohne gespeicherte Dateien. So kannst du auf demselben Server zusätzlich als anderer Benutzer beitreten, zum Beispiel als SL und als Spieler.">
	{#snippet children(props)}
		<Toggle
			{...props}
			data-variant="ghost"
			data-size="icon"
			bind:pressed={incognito.current}>
			<HatGlassesIcon aria-hidden="true" />
		</Toggle>
	{/snippet}
</Tip>
