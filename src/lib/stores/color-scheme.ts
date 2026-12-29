import { createLocalStorage, createPreference } from "@ui-sdk/core";

export const THEMES = ["pergament", "nacht"] as const;

export const colorScheme = createPreference({
	values: THEMES,
	defaultValue: "pergament",
	attribute: "data-color-scheme",
	storage: createLocalStorage("color-scheme"),
	global: true
});
