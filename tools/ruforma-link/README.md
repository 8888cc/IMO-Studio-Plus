# IMO × RuForma

Pairing is free. In IMO Studio sign in, open MCP → RuForma and select Connect RuForma. The temporary read token stays in IMO. Keep the separate send code private. The relay uses tokens for authorization and does not independently verify Roblox identities.

1. Create a fresh pair for each model.
2. Copy the send code into RuForma → IMO → Connect. Choose Send to IMO or allow a connected AI to call send_to_imo once.
3. Within 15 minutes, select Receive model in IMO, review the counts and insert into Workspace. One sender can fill the inbox once. Only IMO has the separate read token. Transfers use HTTPS and temporary server storage. They are not end-to-end encrypted. Expired pairs are inaccessible and the scheduled job removes expired records every five minutes.

Only send trusted, visible GLB content up to 16 MiB. Local import is available for larger files, native RBXM parts or an offline workflow. A transferred rig is visual geometry and baked tracks, not a Roblox Humanoid. This does not publish to Roblox.

Run node --test tools/ruforma-link/test.mjs with Node 24. The Worker requires D1 DB with schema.sql, CREATE_LIMIT and LIMIT rate limit bindings, and a scheduled cleanup trigger.
