// The server bundled for the tests (as the deploy bundles it), plus the couch rules on their own.
import { execSync } from "node:child_process";
import { build } from "esbuild";
import { rmSync } from "node:fs";
rmSync(".test", { recursive: true, force: true });
execSync("npx wrangler deploy --dry-run --outdir .test", { stdio: ["ignore", "ignore", "inherit"] });
await build({ entryPoints: ["src/rooms.ts"], outfile: ".test/rooms.mjs", format: "esm", bundle: true });
