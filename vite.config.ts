import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vitest/config';

// Avoids pulling in @types/node for a single environment variable.
declare const process: { env: Record<string, string | undefined> };
const host = process.env.TAURI_DEV_HOST;

// SvelteKit 3 reads its configuration from the plugin options (there is no
// svelte.config.js). Vestige is a client-rendered SPA: Tauri serves the static
// build, so there is no server runtime. See src/routes/+layout.ts.
export default defineConfig({
	plugins: [
		sveltekit({
			compilerOptions: {
				// Runes everywhere in our code; libraries decide for themselves.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			adapter: adapter({ pages: 'build', fallback: 'index.html' })
		})
	],
	// Tauri expects a fixed port and prints its own output.
	clearScreen: false,
	server: {
		port: 1420,
		strictPort: true,
		host: host || false,
		hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
		watch: { ignored: ['**/src-tauri/**'] }
	},
	envPrefix: ['VITE_', 'TAURI_ENV_'],
	build: {
		target: ['es2022', 'chrome111', 'safari16']
	},
	test: {
		include: ['src/**/*.test.ts'],
		environment: 'node',
		expect: { requireAssertions: true }
	}
});
