import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
	plugins: [tailwindcss()],
	publicDir: false,
	build: {
		outDir: "../dist",
		emptyOutDir: false,
		rolldownOptions: {
			onwarn(warning, warn) {
				// This is a client-only bundle. Base UI also ships React Server Component annotations.
				if (
					warning.code === "MODULE_LEVEL_DIRECTIVE" &&
					warning.message.includes("use client") &&
					warning.message.includes("@base-ui/")
				)
					return;
				warn(warning);
			},
			output: {
				entryFileNames: "workspace.js",
				assetFileNames: "workspace.[ext]",
			},
		},
	},
});
