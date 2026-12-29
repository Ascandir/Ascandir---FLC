<script lang="ts">
	import { onMount } from "svelte";
	import { createConfirm } from "@ui-sdk/svelte/alert-dialog";
	import {
		createDialogController,
		Dialog,
		DialogBackdrop,
		DialogContent,
		type DialogContentState
	} from "@ui-sdk/svelte/dialog";

	import Backdrop from "#lib/components/Backdrop.svelte";
	import EmptyStage from "#lib/components/EmptyStage.svelte";
	import LocalStage from "#lib/components/LocalStage.svelte";
	import NodeserverForm from "#lib/components/NodeserverForm.svelte";
	import Rail from "#lib/components/Rail.svelte";
	import ServerForm from "#lib/components/ServerForm.svelte";
	import ServerStage from "#lib/components/ServerStage.svelte";
	import SettingsView from "#lib/components/SettingsView.svelte";
	import WindowFrame from "#lib/components/WindowFrame.svelte";
	import ConfirmDelete from "#lib/components/ui/ConfirmDelete.svelte";
	import { cache } from "#lib/scripts/cache.svelte.js";
	import { nodeLauncher } from "#lib/scripts/nodelauncher.svelte.js";
	import * as local from "#lib/scripts/nodeservers.svelte.js";
	import { selection } from "#lib/scripts/selection.svelte.js";
	import * as remote from "#lib/scripts/servers.svelte.js";
	import { statuses } from "#lib/scripts/status.svelte.js";
	import { update } from "#lib/scripts/update.svelte.js";

	const serverEditor = createDialogController<remote.Server | undefined>();
	const localEditor = createDialogController<local.Nodeserver | undefined>();
	const confirmDelete = createConfirm<{ label: string }>();

	onMount(() => {
		void update.check();
		const stops = [cache.watch(), statuses.watch()];
		return () => stops.forEach((stop) => stop());
	});

	function saved(server: { id: string; url?: string }) {
		selection.show(server.id);
		if (server.url) void statuses.check(server.url);
		serverEditor.close();
		localEditor.close();
	}

	async function deleteServer(server: remote.Server) {
		serverEditor.close();
		if (await confirmDelete({ label: server.label })) remote.deleteServer(server.id);
	}

	async function deleteLocal(server: local.Nodeserver) {
		localEditor.close();
		if (!(await confirmDelete({ label: server.label }))) return;
		local.deleteServer(server.id);
		if (nodeLauncher.value.id === server.id) nodeLauncher.reset();
	}
</script>

<Backdrop
	url={selection.settings ? undefined : selection.server?.url}
	plain={selection.settings} />
<Rail
	{serverEditor}
	{localEditor} />

<WindowFrame />

<main>
	{#if selection.settings}
		<SettingsView />
	{:else if selection.server}
		{#key selection.server.id}
			<ServerStage
				server={selection.server}
				editor={serverEditor} />
		{/key}
	{:else if selection.local}
		<LocalStage
			server={selection.local}
			editor={localEditor} />
	{:else}
		<EmptyStage editor={serverEditor} />
	{/if}
</main>

<Dialog controller={serverEditor}>
	<DialogBackdrop />
	<DialogContent>
		{#snippet children(state: DialogContentState<remote.Server | undefined>)}
			<ServerForm
				server={state.payload}
				onSaved={saved}
				onDelete={deleteServer} />
		{/snippet}
	</DialogContent>
</Dialog>

<Dialog controller={localEditor}>
	<DialogBackdrop />
	<DialogContent>
		{#snippet children(state: DialogContentState<local.Nodeserver | undefined>)}
			<NodeserverForm
				server={state.payload}
				onSaved={saved}
				onDelete={deleteLocal} />
		{/snippet}
	</DialogContent>
</Dialog>

<ConfirmDelete confirm={confirmDelete} />

<style>
	main {
		position: relative;
		min-height: 100svh;
		margin-inline-start: 15.75rem;
	}
</style>
