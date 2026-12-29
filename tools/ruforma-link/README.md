# RuForma in IMO Studio • Build 25

Open a place in Edit mode, sign in to Roblox in IMO and choose MCP → RuForma. This is a local file transfer. The two apps can be closed between export and import.

1. In RuForma choose Download → GLB for animation tracks and embedded textures, or RBXM for Roblox parts and models.
2. The RuForma tab in IMO uses the signed-in account. When checkout is enabled, access costs Rp10.000 once per Roblox ID. Confirm the recipient and exact total including the unique code in your wallet. Check an existing payment before trying again. The owner exemption matches the Roblox username imnotnathan99, ignoring case, and never the display name.
3. Choose Import from RuForma and select a GLB, RBXM or RBXMX file up to 40 MiB. Check the selected model in Workspace and clips under AnimSaves. Undo removes the import. Missing animation tracks, rigs and hosted mesh IDs cannot be restored from an export that lacks them.
4. To publish a Roblox-ready selection, enable Places in MCP and ask the assistant to use upload_selection. Review the account and selected roots before approving. The tool submits a new model with zero expected price. Scripts and temporary local asset references are rejected. Publish local assets and replace the references with their Roblox IDs first.

## Service

Run node test.mjs with Node 24. Apply schema.sql to a Cloudflare D1 binding named DB. The Worker also uses two rate limits, LIMIT for API traffic and CREATE_LIMIT for new orders. Keep CHECKOUT unset to disable live payments. When approved, use the intended KiPay project transaction endpoint ending in /transactions. No Roblox credentials should be sent to this service.

The Worker stores a hash of the numeric Roblox ID, a random order reference, the payment ID, amount, timestamp and state. The payment provider must confirm a matching production order. The server checks payment, not Roblox login. Anyone with an ID can check that ID’s status or request a payment for it. Access to the import UI is enforced in the official client. This is unsuitable for protecting private cloud data. General file imports remain available.
