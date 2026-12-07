/**
 * Whether the capture dialog is open. Several places open it (the top bar,
 * the empty map), the shell renders it once. UI state only: no data.
 */
export const capture = $state({ open: false });

export function openCapture(): void {
	capture.open = true;
}

export function closeCapture(): void {
	capture.open = false;
}
