import type { McpServer } from "@modelcontextprotocol/server";
import { catalogStatus, updateCatalog } from "govee-toolkit";
import { z } from "zod";

import { reload } from "../catalog.ts";
import { fail, ok } from "../result.ts";

const held = z.object({ file: z.string(), requires: z.string(), kept_own: z.boolean() });

const status = z.object({
  version: z.string().nullable(),
  source: z.enum(["embedded", "bundle"]),
  embedded: z.string().nullable(),
  refused: z.string().nullable(),
  held: z.array(held),
});

export function registerUpdateTools(server: McpServer): void {
  server.registerTool(
    "catalog_status",
    {
      title: "Show the catalog version in use",
      description:
        "The version of the device catalog in use and where it comes from: `embedded` (the catalog of this build) " +
        "or `bundle` (a signed catalog that `update_catalog` installed). `refused` gives why a cached bundle was set aside. " +
        "`held` lists the files of the bundle that need a later build, and whether the catalog of this build applies in their place. " +
        "It sends nothing.",
      inputSchema: z.object({}),
      outputSchema: status,
      annotations: { readOnlyHint: true, openWorldHint: false },
    },
    () => {
      try {
        return ok(status.parse(catalogStatus()));
      } catch (error) {
        return fail(error);
      }
    },
  );
  server.registerTool(
    "update_catalog",
    {
      title: "Install the latest device catalog",
      description:
        "Download the latest signed device catalog, check its signature and install it when it is newer than the catalog in use. " +
        "Call it when `describe_model` does not know a recent model. `outcome` is `installed` or `current`. " +
        "The catalog tools read the new catalog at once. The control tools read it from the next start of the SDK, " +
        "after an idle period. Fails with `catalog_bundle` when the download, the signature or the files fail: " +
        "the catalog in use does not change.",
      inputSchema: z.object({}),
      outputSchema: z.object({ outcome: z.enum(["installed", "current"]), version: z.string() }),
      annotations: { readOnlyHint: false, destructiveHint: false, idempotentHint: true, openWorldHint: true },
    },
    async () => {
      try {
        const answer = await updateCatalog();
        if (answer.outcome === "installed") reload();
        return ok(answer);
      } catch (error) {
        return fail(error);
      }
    },
  );
}
