<script lang="ts">
	import { PlusIcon } from "@lucide/svelte";
	import { createConfirm } from "@ui-sdk/svelte/alert-dialog";
	import {
		createDialogController,
		Dialog,
		DialogBackdrop,
		DialogContent,
		DialogTrigger,
		type DialogContentState
	} from "@ui-sdk/svelte/dialog";

	import ConfirmDelete from "#lib/components/ui/ConfirmDelete.svelte";
	import EmptyState from "#lib/components/ui/EmptyState.svelte";
	import {
		Sortable,
		SortableInstructions,
		SortableItem,
		SortableList
	} from "#lib/components/ui/sortable-list.js";
	import NodeserverForm from "#lib/components/NodeserverForm.svelte";
	import NodeserverRow from "#lib/components/NodeserverRow.svelte";
	import { nodeLauncher } from "#lib/scripts/nodelauncher.svelte.js";
	import {
		deleteServer,
		reorderServers,
		nodeservers,
		type Nodeserver
	} from "#lib/scripts/nodeservers.svelte.js";

	const byId = $derived(new Map(nodeservers.current.map((server) => [server.id, server])));

	const editor = createDialogController<Nodeserver | undefined>();
	const confirmDelete = createConfirm<{ label: string }>();

	async function handleDelete(server: Nodeserver) {
		if (!(await confirmDelete({ label: server.label }))) return;

		deleteServer(server.id);
		if (nodeLauncher.value.id === server.id) nodeLauncher.reset();
	}
</script>

<section
	class="section"
	aria-labelledby="nodeservers-heading">
	<div class="section-header">
		<h2 id="nodeservers-heading">Lokale Server</h2>
		<DialogTrigger controller={editor}>
			<PlusIcon aria-hidden="true" />
			Server hinzufügen
		</DialogTrigger>
	</div>

	{#if nodeservers.current.length}
		<Sortable
			value={nodeservers.current.map((server) => server.id)}
			onValueChange={(ids) => reorderServers(ids)}
			label={(id) => byId.get(id)?.label}>
			<SortableList
				class="list surface"
				aria-label="Lokale Server">
				{#snippet children(state)}
					{#each state.order as id (id)}
						{const server = $derived(byId.get(id))}
						{#if server}
							<SortableItem value={id}>
								<NodeserverRow
									{server}
									{editor}
									onDelete={handleDelete} />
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
	{:else}
		<EmptyState
			title="Noch keine lokalen Server"
			description="Füge eine Foundry-VTT-Installation hinzu, um sie von hier aus zu starten." />
	{/if}
</section>

<Dialog controller={editor}>
	<DialogBackdrop />
	<DialogContent>
		{#snippet children(state: DialogContentState<Nodeserver | undefined>)}
			<NodeserverForm
				server={state.payload}
				onSaved={() => editor.close()} />
		{/snippet}
	</DialogContent>
</Dialog>

<ConfirmDelete confirm={confirmDelete} />

<style>
	.section {
		display: grid;
		gap: 0.75rem;
	}

	.section-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 1rem;
	}

	.section :global(.list > li + li) {
		border-top: 1px solid var(--border);
	}

	.section :global([data-slot="sortable-item"]) {
		position: relative;
		background: var(--card);
		transition:
			box-shadow 180ms var(--ease-out),
			border-radius 180ms var(--ease-out);
	}

	.section :global([data-slot="sortable-item"][data-moving]) {
		z-index: 1;
		outline: 2px solid var(--primary);
		outline-offset: -2px;
	}

	.section :global([data-slot="sortable-item"][data-dragging]) {
		transform: translate(var(--drag-x, 0), var(--drag-y, 0));
		box-shadow: 0 8px 24px -8px rgb(0 0 0 / 0.4);
	}
</style>
