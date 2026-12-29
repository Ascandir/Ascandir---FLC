<script lang="ts">
	import {
		AlertDialog,
		AlertDialogBackdrop,
		AlertDialogClose,
		AlertDialogContent,
		AlertDialogDescription,
		AlertDialogTitle,
		type createConfirm
	} from "@ui-sdk/svelte/alert-dialog";
	import type { DialogContentState } from "@ui-sdk/svelte/dialog";

	interface Props {
		confirm: ReturnType<typeof createConfirm<{ label: string }>>;
		description?: string;
	}

	let {
		confirm,
		description = "Der Server verschwindet aus deiner Liste. Das lässt sich nicht rückgängig machen."
	}: Props = $props();
</script>

<AlertDialog controller={confirm.controller}>
	<AlertDialogBackdrop />
	<AlertDialogContent>
		{#snippet children(state: DialogContentState<{ label: string }>)}
			<div class="stack">
				<AlertDialogTitle>{state.payload?.label} löschen?</AlertDialogTitle>
				<AlertDialogDescription>{description}</AlertDialogDescription>
			</div>
			<div class="dialog-actions">
				<AlertDialogClose>Abbrechen</AlertDialogClose>
				<AlertDialogClose
					data-variant="destructive"
					value="confirm">
					Löschen
				</AlertDialogClose>
			</div>
		{/snippet}
	</AlertDialogContent>
</AlertDialog>

<style>
	.stack {
		display: grid;
		gap: 0.375rem;
	}
</style>
