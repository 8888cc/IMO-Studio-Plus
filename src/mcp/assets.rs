//! Remote bytes never become a host file path. The only publication path
//! here is reached after reviewing one request in the editor.
use super::*;
use crate::toolbox::model::{Asset, Price};
use ::base64::Engine;

fn eligible(a: &Asset) -> bool {
    a.detailed
        && matches!(a.type_id, 3 | 10 | 13 | 40)
        && matches!(a.price, Price::Free)
        && !a.has_scripts
        && a.script_count == 0
        && a.count("script").unwrap_or_default() == 0
}
fn decode_asset(a: &J) -> R<(String, Vec<u8>)> {
    let filename = req(a, "filename")?;
    if filename.len() > 96
        || filename.starts_with('.')
        || filename
            .chars()
            .any(|c| !c.is_ascii_alphanumeric() && !" -_.".contains(c))
    {
        return Err("Use a simple filename without folders.".into());
    }
    let data = req(a, "data_base64")?;
    if data.len() > 16 * 1024 * 1024 {
        return Err("Asset exceeds 12 MiB".into());
    }
    let b = ::base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| "Invalid base64")?;
    let valid = match filename
        .rsplit_once('.')
        .ok_or("Missing extension")?
        .1
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16) == Some(b"IHDR"),
        "jpg" | "jpeg" => b.starts_with(&[255, 216, 255]),
        "ogg" => b.starts_with(b"OggS"),
        "flac" => b.starts_with(b"fLaC"),
        "wav" => b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WAVE"),
        "mp3" => {
            b.starts_with(b"ID3")
                || (b.first() == Some(&255) && b.get(1).is_some_and(|x| *x & 224 == 224))
        }
        "glb"
            if b.len() > 20
                && b.starts_with(b"glTF\x02\0\0\0")
                && b.get(16..20) == Some(b"JSON") =>
        {
            let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
            if n > b.len() - 20 {return Err("Invalid GLB JSON size".into())}
            let doc: J = serde_json::from_slice(b.get(20..20 + n).ok_or("Broken GLB header")?)
                .map_err(|_| "Invalid GLB JSON")?;
            u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize == b.len()
                && doc["meshes"].as_array().is_some_and(|v| !v.is_empty())
                && ["images", "buffers"].iter().all(|k| {
                    doc[*k]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .all(|x| x.get("uri").is_none())
                })
        }
        _ => false,
    };
    if !valid || b.len() < 16 {
        return Err("Unsupported file or mismatched header. Use a self-contained GLB, PNG, JPEG, WAV, OGG, FLAC or MP3.".into());
    }
    Ok((filename.into(), b))
}

impl Editor {
    pub(super) fn mcp_search_assets(&mut self, a: &J) -> R<Step> {
        let cat = s(a, "category").unwrap_or("models");
        let q = req(a, "query")?.trim();
        if !self.toolbox.signed_in {
            return Err("Sign in to Roblox for Toolbox search".into());
        }
        if q.is_empty()
            || q.chars().count() > 120
            || !matches!(cat, "models" | "meshes" | "images" | "audio")
        {
            return Err("Invalid search category or query".into());
        }
        let r = self.toolbox.store_req(cat, q, None);
        self.toolbox.ensure(&r);
        Ok(Step::Wait(
            Op::ToolboxSearch(r, false),
            Duration::from_secs(30),
        ))
    }
    pub(super) fn mcp_asset_results(
        &mut self,
        r: &crate::toolbox::api::ListReq,
        asked: &mut bool,
    ) -> Option<ToolResult> {
        let list = self.toolbox.list(r)?;
        if list.loading {
            return None;
        }
        if list.error.is_some() {
            return Some(ToolResult::error(
                "Toolbox search failed. Check your connection and sign-in.",
            ));
        }
        let ids = list.ids.iter().copied().take(12).collect::<Vec<_>>();
        if ids
            .iter()
            .any(|id| !self.toolbox.asset(*id).is_some_and(|a| a.detailed))
        {
            if !*asked {
                *asked = true;
                self.toolbox.want_details(ids);
            }
            return None;
        }
        let results=ids.iter().filter_map(|id|self.toolbox.asset(*id)).map(|a|json!({"asset_id":a.id,"name":a.name,"type_id":a.type_id,"can_request_insert":eligible(a)})).collect::<Vec<_>>();
        Some(ToolResult::json(&json!({"results":results})))
    }
    pub(in crate::mcp) fn mcp_insert_asset(&mut self, a: &J) -> R<Step> {
        self.mcp_writable()?;
        let id = a
            .get("asset_id")
            .and_then(J::as_u64)
            .filter(|id| *id != 0)
            .ok_or("Invalid asset ID")?;
        if !self.toolbox.asset(id).is_some_and(eligible) {
            return Err(
                "Search first and choose a free, supported item with no scripts reported.".into(),
            );
        }
        let job = self
            .toolbox_insert(id, crate::toolbox::insert::Target::Click)
            .ok_or("Toolbox declined this asset")?;
        Ok(ToolResult::json(&json!({"queued":job,"asset_id":id})).into())
    }
    pub(in crate::mcp) fn mcp_send_vfx(&mut self, a: &J) -> R<Step> {
        self.mcp_writable()?;
        let name = req(a, "display_name")?.trim();
        if name.is_empty() || name.chars().count() > 50 || name.chars().any(char::is_control) {
            return Err("Choose a name of 1 to 50 characters".into());
        }
        let (file, data) = decode_asset(a)?;
        let mut item = crate::asset_manager::api::classify_import_bytes(&file, data)
            .ok_or("Unknown file type")?;
        item.display_name = name.into();
        let (session, user_id) = self
            .game
            .account
            .shared_client()
            .and_then(|c| {
                c.lock()
                    .ok()
                    .and_then(|g| g.as_ref().map(|c| (c.session.downloader(), c.user_id())))
            })
            .ok_or("Sign in to Roblox in Imno Studio first")?;
        if self.game.account.user_id() != Some(user_id)
            || std::env::var_os("RUSTUDIO_NO_SESSION").is_some()
        {
            return Err("Check the signed-in account first.".into());
        }
        let meta = UploadMeta {
            display_name: name.into(),
            description: String::new(),
            asset_type: item.asset_type,
            kind: item.kind,
            group_id: None,
            user_id,
            updated: false,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("imno-vfx".into())
            .spawn(move || {
                let _ = tx.send(crate::asset_manager::api::upload_import_item_ex(
                    &session,
                    &item,
                    None,
                    None,
                    Some(0),
                    true,
                ));
            })
            .map_err(|e| e.to_string())?;
        Ok(Step::Wait(
            Op::Upload { rx, meta },
            Duration::from_secs(180),
        ))
    }
}
#[test]
fn imno_asset_checks() {
    let bytes = include_bytes!("../../assets/icons/rustudio-16.png");
    let payload = super::base64(bytes);
    for (filename, ok) in [
        ("spark.png", true),
        ("../spark.png", false),
        ("spark.wav", false),
        ("lua.rbxm", false),
    ] {
        assert_eq!(
            decode_asset(&json!({"filename":filename,"data_base64":payload})).is_ok(),
            ok
        );
    }
    let mut item = Asset {
        type_id: 10,
        price: Price::Free,
        detailed: true,
        ..Default::default()
    };
    assert!(eligible(&item));
    item.has_scripts = true;
    assert!(!eligible(&item));
    assert!(crate::mcp::review("upload_vfx_asset") && crate::mcp::review("toolbox_insert"));
}
