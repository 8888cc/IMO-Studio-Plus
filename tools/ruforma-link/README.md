# IMO × RuForma

The server handles password pairing and temporary GLB delivery. Checkout is retired. Only hashes of random passwords are stored. Keep the original codes private.

1. In IMO Edit mode sign in and open MCP → RuForma. Enter your password to issue a fresh pair. Use the same password on later visits. The first pairing claims the code for the numeric account ID provided by the app. This is a possession-based license. The relay does not independently verify Roblox identities. Do not use account numbers alone for authentication.
2. Copy the send code into RuForma → IMO → Connect. Never send your license to the AI. Choose Send to IMO or allow a connected AI to call send_to_imo once.
3. Within 15 minutes, select Receive model in IMO, review the counts and insert into Workspace. One sender can fill the inbox once. Only IMO has the separate read token. Transfers use HTTPS and temporary server storage. They are not end-to-end encrypted. Expired pairs are inaccessible and the scheduled job removes expired records every five minutes.

Only send trusted, visible GLB content up to 16 MiB. Local import is available for larger files, native RBXM parts or an offline workflow. A transferred rig is visual geometry and baked tracks, not a Roblox Humanoid. This does not publish to Roblox.

Run node --test tools/ruforma-link/test.mjs with Node 24. The Worker requires D1 DB with schema.sql, CREATE_LIMIT and LIMIT rate limit bindings, and a scheduled cleanup trigger. Issue high-entropy codes offline and insert SHA-256 hex digests with unique inventory labels. Do not commit the inventory.
