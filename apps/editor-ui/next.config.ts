import type { NextConfig } from "next";

const nextConfig: NextConfig = {
	reactStrictMode: false,
	typescript: {
		ignoreBuildErrors: false,
	},
	compiler: {
		removeConsole:
			process.env.NODE_ENV === "production"
				? { exclude: ["error", "warn"] }
				: false,
	},
	transpilePackages: ["@octavius/connector"],
	// Note: Cross-origin isolation headers removed — single-threaded FFmpeg.wasm
	// doesn't require SharedArrayBuffer, and COEP:require-corp blocks external
	// resources (Pexels CDN, etc.).
	//
	// Stability knobs that help prevent the dev server from auto-closing:
	//   - We default to webpack in dev (see `npm run dev`) because Turbopack
	//     can call process.exit(1) on unhandled HMR errors in 16.2.x.
	//   - We pin experimental.turbo to a small set of safe options.
	turbopack: {
		// The connector package is linked from the repo root, one level above this
		// app's lockfile. Without an explicit root Turbopack treats the app dir as
		// the workspace and refuses to resolve outside it.
		root: require("path").resolve(__dirname, "../.."),
		resolveAlias: {
			"mediainfo.js": "./src/features/editor/media/mediainfo-runtime.ts",
		},
	},
	experimental: {
		// Avoid stack-overflow in dev HMR with large client trees.
		serverActions: { bodySizeLimit: "2mb" },
		// Tree-shake large icon/component libraries at build time.
		// NOTE: Remotion packages must NOT be listed here — their internal
		// module re-exports confuse webpack's aggressive tree-shaking and
		// cause the Editor dynamic import to hang at runtime.
		// lodash-es is also excluded because this project uses lodash (CJS).
		optimizePackageImports: [
			"lucide-react",
			"@radix-ui/react-icons",
			"date-fns",
		],
	},
	// Alias mediainfo.js to a local replacement that loads the WASM via fetch(),
	// avoiding the `import.meta.url` resolution that Turbopack/webpack cannot handle.
	webpack: (config, { dev }) => {
		config.resolve = config.resolve || {};
		config.resolve.alias = config.resolve.alias || {};
		config.resolve.alias["mediainfo.js"] = require("path").resolve(
			/* turbopackIgnore: true */ __dirname,
			"src/features/editor/media/mediainfo-runtime.ts",
		);
		if (dev) {
			// Suppress the "System info" stats table spam.
			config.stats = "errors-warnings";

			// Persistent filesystem cache — subsequent cold starts reuse the
			// previous compilation instead of recompiling everything from scratch.
			// First startup is still ~57 s; restarts drop to ~5-10 s.
			config.cache = {
				type: "filesystem",
			};
		}
		return config;
	},
};

export default nextConfig;
