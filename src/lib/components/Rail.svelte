<script lang="ts">
	import { PlusIcon, SettingsIcon, UsersIcon } from "@lucide/svelte";
	import { DialogTrigger, type DialogController } from "@ui-sdk/svelte/dialog";

	import RailItem from "#lib/components/RailItem.svelte";
	import Rune from "#lib/components/Rune.svelte";
	import {
		Sortable,
		SortableInstructions,
		SortableItem,
		SortableList
	} from "#lib/components/ui/sortable-list.js";
	import Tip from "#lib/components/ui/Tip.svelte";
	import { moveWindow } from "#lib/scripts/frame.js";
	import { nodeLauncher, nodeStatus } from "#lib/scripts/nodelauncher.svelte.js";
	import * as local from "#lib/scripts/nodeservers.svelte.js";
	import * as remote from "#lib/scripts/servers.svelte.js";
	import { selection } from "#lib/scripts/selection.svelte.js";
	import { statuses } from "#lib/scripts/status.svelte.js";
	import { update } from "#lib/scripts/update.svelte.js";
	import { openServer } from "#lib/scripts/webview.svelte.js";

	interface Props {
		serverEditor: DialogController<remote.Server | undefined>;
		localEditor: DialogController<local.Nodeserver | undefined>;
	}

	let { serverEditor, localEditor }: Props = $props();

	const servers = $derived(new Map(remote.servers.current.map((server) => [server.id, server])));
	const locals = $derived(new Map(local.nodeservers.current.map((server) => [server.id, server])));
</script>

<nav
	class="rail"
	aria-label="Server">
	<div
		class="brand"
		role="presentation"
		onpointerdown={moveWindow}>
		<Rune />
		Foundry Browser
	</div>

	<div class="lists">
		<section aria-labelledby="servers-heading">
			<div class="group">
				<h2 id="servers-heading">Server</h2>
				<Tip label="Server hinzufügen">
					{#snippet children(props)}
						<DialogTrigger
							{...props}
							controller={serverEditor}
							data-variant="ghost"
							data-size="icon-sm">
							<PlusIcon aria-hidden="true" />
						</DialogTrigger>
					{/snippet}
				</Tip>
			</div>
			<Sortable
				value={[...servers.keys()]}
				onValueChange={(ids) => remote.reorderServers(ids)}
				label={(id) => servers.get(id)?.label}>
				<SortableList aria-label="Server">
					{#snippet children(state)}
						{#each state.order as id (id)}
							{const server = $derived(servers.get(id))}
							{#if server}
								{const status = $derived(statuses.of(server.url))}
								<SortableItem value={id}>
									<RailItem
										{id}
										label={server.label}
										ondblclick={() => openServer(server)}>
										{#if status.reachability === "offline"}
											offline
										{:else if status.details?.users}
											<UsersIcon aria-hidden="true" />{status.details.users}
											<span class="sr-only">Spieler online</span>
										{/if}
									</RailItem>
								</SortableItem>
							{/if}
						{/each}
					{/snippet}
				</SortableList>
				<SortableInstructions>
					Leertaste auf dem Griff nimmt den Server auf, die Pfeiltasten verschieben ihn, nochmal
					Leertaste legt ihn ab. Escape bricht ab.
				</SortableInstructions>
			</Sortable>
		</section>

		<section aria-labelledby="local-heading">
			<div class="group">
				<h2 id="local-heading">Auf diesem PC</h2>
				<Tip label="Lokalen Server hinzufügen">
					{#snippet children(props)}
						<DialogTrigger
							{...props}
							controller={localEditor}
							data-variant="ghost"
							data-size="icon-sm">
							<PlusIcon aria-hidden="true" />
						</DialogTrigger>
					{/snippet}
				</Tip>
			</div>
			<Sortable
				value={[...locals.keys()]}
				onValueChange={(ids) => local.reorderServers(ids)}
				label={(id) => locals.get(id)?.label}>
				<SortableList aria-label="Server auf diesem PC">
					{#snippet children(state)}
						{#each state.order as id (id)}
							{const server = $derived(locals.get(id))}
							{#if server}
								<SortableItem value={id}>
									<RailItem
										{id}
										label={server.label}>
										{#if nodeStatus.value.launched && nodeLauncher.value.id === id}läuft{/if}
									</RailItem>
								</SortableItem>
							{/if}
						{/each}
					{/snippet}
				</SortableList>
			</Sortable>
		</section>
	</div>

	<button
		type="button"
		class="entry settings"
		aria-current={selection.settings ? "true" : undefined}
		onclick={() => selection.showSettings()}>
		<SettingsIcon aria-hidden="true" />
		<span class="label">Einstellungen</span>
		{#if update.latest}
			<span class="news">Update</span>
		{/if}
	</button>
</nav>

<style>
	.rail {
		position: fixed;
		z-index: 2;
		inset: 0.75rem auto 0.75rem 0.75rem;
		display: grid;
		grid-template: auto minmax(0, 1fr) auto / minmax(0, 1fr);
		width: 15rem;
		border: 1px solid var(--line);
		border-radius: var(--radius-panel);
		background: var(--glass);
		backdrop-filter: blur(36px) saturate(0.85);
	}

	.brand {
		display: flex;
		align-items: center;
		gap: 0.625rem;
		padding: 1.125rem 1.125rem 1rem;
		font-size: 1.0625rem;
		font-weight: 600;
		user-select: none;

		& :global(svg) {
			width: 1.375rem;
			height: 1.375rem;
			color: var(--accent);
		}
	}

	.lists {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		align-content: start;
		gap: 1.5rem;
		overflow-y: auto;
		padding: 0.5rem;
	}

	.group {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 0 0.125rem 0.25rem 0.75rem;

		& :global([data-slot="dialog-trigger"]) {
			color: var(--ink-2);
		}
	}

	h2 {
		color: var(--ink-2);
		font-size: 0.8125rem;
		font-weight: 500;
	}

	.rail :global(.entry) {
		display: flex;
		align-items: center;
		gap: 0.625rem;
		width: 100%;
		min-height: 2.5rem;
		padding: 0.25rem 0.75rem 0.25rem 1rem;
		border-radius: var(--radius);
		text-align: start;
	}

	.rail :global(.entry:hover) {
		background: rgb(255 255 255 / 0.06);
	}

	.rail :global(.entry[aria-current]) {
		background: rgb(255 255 255 / 0.13);
		font-weight: 600;
	}

	.rail :global(.label) {
		flex: 1;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.news {
		padding: 0.0625rem 0.5rem;
		border-radius: 999px;
		background: var(--accent);
		color: var(--on-accent);
		font-size: 0.8125rem;
		font-weight: 600;
	}

	.rail .settings {
		width: auto;
		margin: 0.5rem;

		& :global(svg) {
			width: 1.125rem;
			height: 1.125rem;
			color: var(--ink-2);
		}
	}

	.rail :global([data-slot="sortable-item"][data-moving]) {
		border-radius: var(--radius);
		outline: 2px solid var(--accent);
	}

	.rail :global([data-slot="sortable-item"][data-dragging]) {
		z-index: 1;
		transform: translate(var(--drag-x, 0), var(--drag-y, 0));
		background: var(--raised);
	}
</style>
