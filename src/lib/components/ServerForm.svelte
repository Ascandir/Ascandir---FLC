<script lang="ts">
	import { untrack } from "svelte";
	import { TriangleAlertIcon } from "@lucide/svelte";
	import { Button } from "@ui-sdk/svelte/button";
	import { DialogClose, DialogDescription, DialogTitle } from "@ui-sdk/svelte/dialog";
	import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/svelte/field";
	import { Input } from "@ui-sdk/svelte/input";
	import {
		PasswordInput,
		PasswordInputControl,
		PasswordInputToggle
	} from "@ui-sdk/svelte/password-input";
	import { Textarea } from "@ui-sdk/svelte/textarea";

	import Alert from "#lib/components/ui/Alert.svelte";
	import { addServer, updateServer, type Server } from "#lib/scripts/servers.svelte.js";

	interface Props {
		server?: Server;
		onSaved: (server: Server) => void;
		onDelete: (server: Server) => void;
	}

	let { server, onSaved, onDelete }: Props = $props();

	const initial = untrack(() => server);
	let label = $state(initial?.label ?? "");
	let url = $state(initial?.url ?? "");
	let password = $state(initial?.password ?? "");
	let notes = $state(initial?.notes ?? "");
	let error = $state("");

	function handleSubmit(event: SubmitEvent) {
		event.preventDefault();

		const data = { label, url, password, notes, order: initial?.order ?? 0 };
		const result = initial ? updateServer({ ...data, id: initial.id }) : addServer(data);

		if ("error" in result) {
			error = result.error ?? "";
			return;
		}

		onSaved(result.data);
	}
</script>

<div class="heading">
	<DialogTitle>{initial ? "Server bearbeiten" : "Server hinzufügen"}</DialogTitle>
	<DialogDescription>
		{initial
			? "Name, Adresse und Notizen ändern."
			: "Trage die Adresse ein, unter der du Foundry im Browser öffnest."}
	</DialogDescription>
</div>

<form
	class="form"
	onsubmit={handleSubmit}>
	<Field>
		<FieldLabel>Name</FieldLabel>
		<Input
			bind:value={label}
			required
			autocomplete="off"
			placeholder="Meine Kampagne" />
		<FieldError match="valueMissing">Gib dem Server einen Namen.</FieldError>
	</Field>

	<Field>
		<FieldLabel>Adresse</FieldLabel>
		<Input
			bind:value={url}
			required
			autocomplete="off"
			spellcheck="false"
			placeholder="https://foundry.beispiel.de" />
		<FieldError match="valueMissing">Gib die Adresse des Servers ein.</FieldError>
	</Field>

	<Field>
		<FieldLabel>Passwort</FieldLabel>
		<PasswordInput
			bind:value={password}
			autoComplete="off">
			<PasswordInputControl spellcheck="false" />
			<PasswordInputToggle aria-label="Passwort anzeigen" />
		</PasswordInput>
		<FieldDescription>Kann leer bleiben. Liegt unverschlüsselt auf diesem PC.</FieldDescription>
	</Field>

	<Field>
		<FieldLabel>Notizen</FieldLabel>
		<Textarea
			bind:value={notes}
			autoResize
			rows={2} />
		<FieldDescription>Kann leer bleiben.</FieldDescription>
	</Field>

	{#if error}
		<Alert
			variant="destructive"
			icon={TriangleAlertIcon}>
			{error}
		</Alert>
	{/if}

	<div class="dialog-actions">
		{#if initial}
			<Button
				class="delete"
				data-variant="destructive"
				onclick={() => onDelete(initial)}>
				Löschen
			</Button>
		{/if}
		<DialogClose>Abbrechen</DialogClose>
		<Button
			type="submit"
			data-variant="solid">
			{initial ? "Änderungen speichern" : "Server hinzufügen"}
		</Button>
	</div>
</form>

<style>
	.heading {
		display: grid;
		gap: 0.375rem;
	}

	.form :global(.delete[data-slot="button"]) {
		margin-inline-end: auto;
	}

	.form {
		display: grid;
		gap: 1rem;
	}

	.form :global([data-slot="textarea"]) {
		min-height: 4rem;
		max-height: 12rem;
	}
</style>
