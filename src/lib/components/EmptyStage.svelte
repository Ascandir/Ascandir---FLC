<script lang="ts">
	import { DialogTrigger, type DialogController } from "@ui-sdk/svelte/dialog";

	import type { Server } from "#lib/scripts/servers.svelte.js";

	interface Props {
		editor: DialogController<Server | undefined>;
	}

	let { editor }: Props = $props();
</script>

<div class="stage">
	<h1>Wo wird gespielt?</h1>
	<p>
		Füge die Adresse deines Foundry-Servers hinzu. Nach dem ersten Beitreten erscheint hier das Bild
		eurer Welt, und sie lädt ab dann von deiner Festplatte.
	</p>
	<DialogTrigger
		controller={editor}
		data-variant="solid">
		Server hinzufügen
	</DialogTrigger>
</div>

<style>
	.stage {
		display: grid;
		align-content: end;
		justify-items: start;
		gap: 1.25rem;
		min-height: 100svh;
		padding: 2.5rem 2.5rem 3rem;

		& :global([data-slot="dialog-trigger"]) {
			height: 2.75rem;
			margin-top: 0.5rem;
			padding-inline: 1.25rem;
			font-size: 1.0625rem;
			font-weight: 650;
		}
	}

	h1 {
		font-family: var(--font-title);
		font-size: clamp(2.5rem, 6vw, 4rem);
		font-weight: 500;
		line-height: 1.04;
		letter-spacing: -0.01em;
	}

	p {
		max-width: 52ch;
		color: var(--ink-2);
	}
</style>
