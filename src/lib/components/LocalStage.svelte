<script lang="ts">
	import { openUrl } from "@tauri-apps/plugin-opener";
	import { PencilIcon } from "@lucide/svelte";
	import { Button } from "@ui-sdk/svelte/button";
	import { DialogTrigger, type DialogController } from "@ui-sdk/svelte/dialog";
	import {
		ScrollArea,
		ScrollAreaContent,
		ScrollAreaScrollbar,
		ScrollAreaThumb,
		ScrollAreaViewport
	} from "@ui-sdk/svelte/scroll-area";

	import {
		launchNodeserver,
		nodeLauncher,
		nodeStatus,
		stopNodeserver
	} from "#lib/scripts/nodelauncher.svelte.js";
	import type { Nodeserver } from "#lib/scripts/nodeservers.svelte.js";
	import { openServer } from "#lib/scripts/webview.svelte.js";

	interface Props {
		server: Nodeserver;
		editor: DialogController<Nodeserver | undefined>;
	}

	let { server, editor }: Props = $props();

	const chosen = $derived(nodeLauncher.value.id === server.id);
	const running = $derived(chosen && nodeStatus.value.launched);
	const otherRuns = $derived(!chosen && nodeStatus.value.launched);

	async function launch() {
		nodeLauncher.value = server;
		await launchNodeserver();
	}

	function join() {
		return openServer({
			id: server.id,
			label: server.label,
			url: `http://localhost:${server.port}`
		});
	}
</script>

{#snippet log(label: string, text: string)}
	<div class="log">
		<h2>{label}</h2>
		<ScrollArea stickToEnd>
			<ScrollAreaViewport
				role="log"
				aria-label={label}>
				<ScrollAreaContent>
					<pre>{text}</pre>
				</ScrollAreaContent>
			</ScrollAreaViewport>
			<ScrollAreaScrollbar orientation="vertical">
				<ScrollAreaThumb />
			</ScrollAreaScrollbar>
		</ScrollArea>
	</div>
{/snippet}

<div class="edit">
	<DialogTrigger
		controller={editor}
		payload={server}
		class="glass">
		<PencilIcon aria-hidden="true" />
		Bearbeiten
	</DialogTrigger>
</div>

<div class="stage">
	<div class="heading">
		<h1>{server.label}</h1>
		<p role="status">
			{#if running}
				Läuft auf Port {server.port}
			{:else if chosen && nodeStatus.value.status}
				{nodeStatus.value.status}
			{:else if otherRuns}
				Gerade läuft {nodeLauncher.value.label}. Beim Starten wird der Server gewechselt.
			{:else}
				Läuft nicht
			{/if}
		</p>
	</div>

	<div class="actions">
		{#if running}
			<Button
				class="main"
				data-variant="solid"
				onclick={join}>
				Beitreten
			</Button>
			<Button
				class="glass"
				onclick={stopNodeserver}>
				Server beenden
			</Button>
		{:else}
			<Button
				class="main"
				data-variant="solid"
				onclick={launch}>
				Server starten
			</Button>
		{/if}
	</div>

	{#if chosen && nodeStatus.value.stderrData}
		{@render log("Fehler", nodeStatus.value.stderrData)}
	{/if}
	{#if running && nodeStatus.value.stdoutData}
		{@render log("Ausgabe", nodeStatus.value.stdoutData)}
	{/if}

	{#if server.notes}
		<p class="notes">{server.notes}</p>
	{/if}

	<p class="hint">
		Zum Starten muss Node.js 24 oder neuer installiert sein:
		<button
			type="button"
			class="link"
			onclick={() => openUrl("https://nodejs.org")}>
			nodejs.org
		</button>
	</p>
</div>

<style>
	.edit {
		position: absolute;
		top: 1.25rem;
		right: 1.5rem;
	}

	.stage {
		display: grid;
		align-content: end;
		gap: 1.5rem;
		min-height: 100svh;
		padding: 5rem 2.5rem 2.25rem;
	}

	.heading {
		display: grid;
		gap: 0.625rem;
	}

	h1 {
		max-width: 18ch;
		font-family: var(--font-title);
		font-size: clamp(2.5rem, 6vw, 4rem);
		font-weight: 500;
		line-height: 1.04;
		letter-spacing: -0.01em;
		overflow-wrap: anywhere;
		text-wrap: balance;
	}

	.actions {
		display: flex;
		gap: 0.625rem;

		& :global([data-slot="button"]) {
			height: 2.75rem;
			padding-inline: 1rem;
		}

		& :global(.main[data-slot="button"]) {
			min-width: 10rem;
			font-size: 1.0625rem;
			font-weight: 650;
		}
	}

	.log {
		display: grid;
		gap: 0.375rem;

		& h2 {
			font-size: 0.875rem;
			font-weight: 600;
		}

		& :global([data-slot="scroll-area"]) {
			height: 10rem;
			border: 1px solid var(--line);
			border-radius: var(--radius);
			background: var(--surface);
		}

		& :global([data-slot="scroll-area-content"]) {
			padding: 0.75rem;
		}
	}

	pre {
		font-family: var(--font-mono);
		font-size: 0.8125rem;
		white-space: pre-wrap;
		word-break: break-word;
	}

	.notes {
		max-width: 60ch;
		white-space: pre-wrap;
	}

	.hint {
		padding-top: 1.125rem;
		border-top: 1px solid var(--line);
		color: var(--ink-2);
		font-size: 0.875rem;
	}
</style>
