/**
 * Which shell dialog is open. Several places open them (the top bar, the
 * empty map, one dialog from another); the shell renders each once. UI state
 * only: no data.
 */

export type ShellDialog = 'capture' | 'settings';

export const dialogs = $state<{ open: ShellDialog | null; returnTo: ShellDialog | null }>({
	open: null,
	returnTo: null
});

/** Opening one dialog from another returns to the first when it closes. */
export function openDialog(name: ShellDialog): void {
	dialogs.returnTo = dialogs.open;
	dialogs.open = name;
}

export function closeDialog(): void {
	dialogs.open = dialogs.returnTo;
	dialogs.returnTo = null;
}
