//! One-way RuForma file connection. No Roblox credentials leave the editor.
use crate::app::Editor;
use egui::{ColorImage, TextureHandle};
use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rustudio_core::asset_import::{import_local_bytes, TargetKind};
use std::{io::Read, path::PathBuf, sync::mpsc::{channel,Receiver}, time::{Duration,Instant}};
#[cfg(any(target_os="android",target_os="ios"))]
use rustudio_core::ios_dialog as rfd;
const API:&str="https://imo-ruforma-link.imo-ruforma.workers.dev";
const PRICE:u64=10_000;
fn owner(username:&str)->bool {username.eq_ignore_ascii_case("imnotnathan99")}

enum Response {
    Locked,
    Pending(u64, Option<ColorImage>),
    Ready,
    Imported(u64, WeakDom, String),
}
#[derive(Default)]
pub(super) struct Bridge {
    account:Option<u64>,
    unlocked:bool,
    requested:bool,
    task:Option<Receiver<Result<Response,String>>>,
    qr:Option<TextureHandle>,
    total:u64,
    next:Option<Instant>,
    message:String,
}

fn check(uid:u64, create:bool, have_image:bool)->Result<Response,String>{
    let endpoint=if create {"donate"} else {"status"};
    let body=serde_json::json!({"account":uid}).to_string();
    let mut r=ureq::post(format!("{API}/api/{endpoint}"))
        .config().timeout_global(Some(Duration::from_secs(18))).build()
        .header("Content-Type","application/json").send(body.as_bytes())
        .map_err(|_|"Connection check failed. Retry before paying.")?;
    let mut s=String::new();
    r.body_mut().with_config().limit(8192).reader().read_to_string(&mut s).map_err(|_|"Incomplete response")?;
    let v:serde_json::Value=serde_json::from_str(&s).map_err(|_|"Unexpected response")?;
    if v["account"].as_u64()!=Some(uid) || v["price"].as_u64()!=Some(PRICE) {return Err("Account or price mismatch".into());}
    match v["status"].as_str(){
        Some("paid")=>Ok(Response::Ready),
        Some("locked"|"expired"|"cancelled")=>Ok(Response::Locked),
        Some("pending")=>{
            let total=v["amount"].as_u64().filter(|n| (PRICE..=PRICE+999).contains(n)).ok_or("Check the QR total")?;
            if have_image {return Ok(Response::Pending(total,None));}
            let id=v["trx_id"].as_str().filter(|s|s.starts_with("QRIS")&&s.len()<97&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')).ok_or("Invalid payment ID")?;
            let mut res=ureq::get(format!("{API}/api/qr?id={id}")).config().timeout_global(Some(Duration::from_secs(15))).build()
                .call().map_err(|_|"QR unavailable. Retry to resume.")?;
            let mut bytes=Vec::new();
            res.body_mut().with_config().limit(1<<20).reader().read_to_end(&mut bytes).map_err(|_|"Incomplete QR")?;
            if bytes.len()<24 || bytes[16..20]!=bytes[20..24] || !(80..=2048).contains(&u32::from_be_bytes(bytes[16..20].try_into().unwrap())) {return Err("Invalid QR size".into());}
            let im=image::load_from_memory_with_format(&bytes,image::ImageFormat::Png).map_err(|_|"Unreadable QR")?.to_rgba8();
            Ok(Response::Pending(total,Some(ColorImage::from_rgba_unmultiplied([im.width() as usize,im.height() as usize],&im))))
        }
        _=>Err("Payment could not be verified. Check your wallet before retrying.".into())
    }
}

fn prepare(mut dom:WeakDom, title:&str)->Result<(WeakDom,String),String>{
    let root=dom.root_ref();
    let roots=dom.root().children().to_vec();
    if roots.is_empty(){return Err("No objects to import".into());}
    let (mut parts,mut clips,mut textures)=(0,0,0);
    for o in dom.descendants(){
        match o.class.as_str(){
            "Script"|"LocalScript"|"ModuleScript"=>return Err("Remove scripts from this model first.".into()),
            "Part"|"MeshPart"|"WedgePart"|"CornerWedgePart"|"UnionOperation"=>{
                parts+=1;
                if o.properties.iter().any(|(k,_)|matches!(k.as_str(),"TextureID"|"TextureId"|"TextureContent")){textures+=1;}
            }
            "KeyframeSequence"|"Animation"|"CurveAnimation"=>clips+=1,
            "SurfaceAppearance"|"Texture"|"Decal"=>textures+=1,
            _=>{}
        }
    }
    let name=title.trim().chars().take(80).collect::<String>();
    let name=if name.is_empty() {"RuForma Model"} else {&name};
    let model=if roots.len()==1 && dom.get_by_ref(roots[0]).unwrap().class=="Model" {
        let m=dom.get_by_ref_mut(roots[0]).unwrap();
        if m.name=="RuForma Studio Model" || m.name.is_empty(){m.name=name.to_owned();}
        roots[0]
    }else{
        let m=dom.insert(root,InstanceBuilder::new("Model").with_name(name));
        for r in roots {dom.transfer_within(r,m);}
        m
    };
    // Only regroup direct children. Leave rigs, attachments, surfaces, existing models
    // and AnimSaves intact, with original referents and world-space CFrames.
    let children=dom.get_by_ref(model).unwrap().children().to_vec();
    let mut groups=std::collections::HashMap::new();
    for r in children {
        let o=dom.get_by_ref(r).unwrap();
        let bucket=match o.class.as_str(){
            "KeyframeSequence"|"CurveAnimation"=>"AnimSaves",
            "Animation"=>"Animations",
            "MeshPart"|"Part"|"WedgePart"|"CornerWedgePart" if clips==0 && children_are_static(&dom,r)=>"Geometry",
            _=>continue,
        };
        let parent=*groups.entry(bucket).or_insert_with(||{
            let existing=dom.get_by_ref(model).unwrap().children().iter().copied().find(|x|{
                dom.get_by_ref(*x).is_some_and(|v|v.name==bucket && matches!(v.class.as_str(),"Folder"|"Model"))
            });
            existing.unwrap_or_else(||dom.insert(model,InstanceBuilder::new(if bucket=="AnimSaves" {"Model"} else {"Folder"}).with_name(bucket)))
        });
        dom.transfer_within(r,parent);
    }
    Ok((dom,format!("{parts} parts · {clips} clips · {textures} texture bindings")))
}
fn children_are_static(dom:&WeakDom,r:rbx_dom_weak::types::Ref)->bool{
    !dom.get_by_ref(r).unwrap().children().iter().any(|id|dom.get_by_ref(*id).is_some_and(|i|matches!(i.class.as_str(),"Motor6D"|"Bone"|"Weld")))
}

fn read_model(path:PathBuf,document:u64)->Result<Response,String>{
    let mut bytes=Vec::new();
    std::fs::File::open(&path).map_err(|_|"Cannot open model")?.take((40<<20)+1).read_to_end(&mut bytes).map_err(|_|"Cannot read model")?;
    if bytes.len()>40<<20 {return Err("Choose a file under 40 MiB".into());}
    let name=path.file_stem().and_then(|n|n.to_str()).unwrap_or("RuForma");
    let dom=if bytes.starts_with(b"glTF"){
        import_local_bytes(&format!("{name}.glb"),&bytes,None,TargetKind::Workspace)?
    }else if bytes.starts_with(b"<roblox") || path.extension().is_some_and(|e|e=="rbxmx"){
        rustudio_core::doc::Document::decode(&bytes)?
    }else{return Err("Choose a RuForma GLB, RBXM or RBXMX export".into())};
    let (dom,report)=prepare(dom,name)?;
    Ok(Response::Imported(document,dom,report))
}

impl Bridge{
    fn run(&mut self,work:impl FnOnce()->Result<Response,String>+Send+'static){
        if self.task.is_some(){return;}
        let (tx,rx)=channel();
        self.task=Some(rx);
        self.next=None;
        std::thread::spawn(move||{let _=tx.send(work());});
    }
    fn request(&mut self,uid:u64,create:bool){
        let have=self.qr.is_some();
        self.requested=true;
        self.run(move||check(uid,create,have));
    }
}
impl Editor {
    pub(crate) fn ruforma_file(&mut self,path:PathBuf,account:u64,document:u64){
        if self.game.account.user_id()!=Some(account) || self.game.doc.id!=document || self.game.is_playing() {return;}
        let b=&mut self.mcp.ruforma;
        if b.account==Some(account) && b.unlocked {
            b.message="Reading RuForma export…".into();
            b.run(move||read_model(path,document));
        }
    }
    pub(super) fn ruforma_poll(&mut self,ctx:&egui::Context){
        let id=self.game.account.user_id();
        let b=&mut self.mcp.ruforma;
        if b.account!=id {*b=Bridge{account:id,..Default::default()};}
        let Some(rx)=&b.task else{return};
        let reply=match rx.try_recv(){
            Ok(r)=>r,
            Err(std::sync::mpsc::TryRecvError::Empty)=>{ctx.request_repaint_after(Duration::from_millis(120));return;}
            Err(_)=>Err("Operation interrupted. Retry.".into())
        };
        b.task=None;
        match reply {
            Ok(Response::Ready)=>{b.unlocked=true;b.qr=None;b.message="Connected to RuForma".into();}
            Ok(Response::Locked)=>{
                b.message=if b.total>0 {"QR closed. Check your wallet before creating another."}else{""}.into();
                b.total=0;b.qr=None;b.next=None;
            }
            Ok(Response::Pending(total,img))=>{
                if let Some(image)=img {b.qr=Some(ctx.load_texture("IMO QRIS",image,egui::TextureOptions::NEAREST));}
                b.total=total;b.message="Waiting for payment…".into();b.next=Some(Instant::now()+Duration::from_secs(4));
            }
            Ok(Response::Imported(doc,dom,report))=>{
                if !b.unlocked || self.game.doc.id!=doc || self.game.is_playing() || self.place_loading(){
                    self.mcp.ruforma.message="Project changed. Import cancelled.".into();return;
                }
                let Some(parent)=self.game.doc.workspace() else{self.mcp.ruforma.message="Open a place with a Workspace.".into();return};
                let roots=self.game.doc.try_paste_dom(dom,parent,"Import from RuForma");
                if roots.is_empty(){self.mcp.ruforma.message="Could not insert this model.".into();return;}
                self.select(roots);
                self.mcp.ruforma.message=report.clone();
                self.info(format!("Imported from RuForma · {report}"));
            }
            Err(msg)=>{b.message=msg;b.next=None;if !b.unlocked{b.qr=None;b.total=0;}}
        }
    }
    pub(super) fn ruforma_ui(&mut self,ui:&mut egui::Ui){
        let (Some(uid),Some((username,_)))=(self.game.account.user_id(),self.game.account.names()) else{
            ui.label("Sign in to Roblox in IMO Studio to connect your account.");
            if ui.button("Open account").clicked(){self.game.account.open=true;self.mcp.panel_open=false;}
            return;
        };
        let b=&mut self.mcp.ruforma;
        if b.account!=Some(uid){return;}
        ui.strong(format!("@{username}  /  RuForma Studio"));
        if owner(&username){b.unlocked=true;}
        if b.unlocked{
            ui.colored_label(egui::Color32::from_rgb(94,221,155),"Connected · Local import");
            ui.label("In RuForma, choose Download → GLB for animation clips and embedded textures. Use RBXM for Roblox parts and groups.");
            ui.label("Choose the export below. IMO will insert one selected model into Workspace. You can undo the import.");
            let ready=b.task.is_none() && !self.game.is_playing();
            if ui.add_enabled(ready,egui::Button::new("Import from RuForma")).clicked(){
                let picker=rfd::AsyncFileDialog::new().set_title("RuForma export").add_filter("RuForma", &["glb","rbxm","rbxmx"]);
                if !self.dialogs.start(crate::file_dialog::Purpose::RuForma{account:uid,document:self.game.doc.id},picker,crate::file_dialog::Kind::PickFile){
                    b.message="Close the other file picker first.".into();
                }
            }
            ui.small("MCP • Ask your AI to use upload_selection for a Roblox-ready model. Assets stored only on this device need Roblox IDs before publishing.");
        }else{
            ui.label("One-time access · Rp10.000 for this Roblox account");
            ui.label("Import and organize local RuForma exports. No subscription. The exact QRIS total includes a unique payment code.");
            if !b.requested {b.request(uid,false);}
            if let Some(q)=&b.qr{
                ui.strong(format!("Pay exactly Rp{}.{:03}",b.total/1000,b.total%1000));
                let side=ui.available_width().min(232.);
                ui.image((q.id(),egui::Vec2::splat(side)));
                ui.small("Confirm the recipient and total in your wallet. Scan only once.");
                if let Some(next)=b.next{
                    if Instant::now()>=next {b.request(uid,false);}else{ui.ctx().request_repaint_after(next.saturating_duration_since(Instant::now()));}
                }
            }else if b.task.is_none() && (b.message.is_empty() || b.message.starts_with("QR closed")) && ui.button("Create QRIS for Rp10.000").clicked(){
                b.request(uid,true);
            }
            if b.task.is_none() && ui.button("Check payment / Restore access").clicked(){b.request(uid,false);}
        }
        if b.task.is_some(){ui.spinner();}
        if !b.message.is_empty(){ui.label(&b.message);}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn ruforma_identity(){
        assert!(owner("imnotnathan99"));
        assert!(!owner("imnotnathan99_"));
        assert!(!owner("imnotnathan99 "));
    }
    #[test]
    fn ruforma_hierarchy(){
        let mut dom=WeakDom::new(InstanceBuilder::new("DataModel"));
        let r=dom.root_ref();
        let part=dom.insert(r,InstanceBuilder::new("MeshPart").with_name("Body"));
        let tex=dom.insert(part,InstanceBuilder::new("SurfaceAppearance"));
        let clip=dom.insert(r,InstanceBuilder::new("KeyframeSequence"));
        let (dom,_)=prepare(dom,"Rex").unwrap();
        assert_eq!(dom.root().children().len(),1);
        assert_eq!(dom.get_by_ref(tex).unwrap().parent(),part);
        assert_eq!(dom.get_by_ref(dom.get_by_ref(clip).unwrap().parent()).unwrap().name,"AnimSaves");
        assert_eq!(dom.get_by_ref(part).unwrap().parent(),dom.root().children()[0]);
    }
    #[test]
    fn ruforma_no_scripts(){
        let mut dom=WeakDom::new(InstanceBuilder::new("DataModel"));
        dom.insert(dom.root_ref(),InstanceBuilder::new("Script"));
        assert!(prepare(dom,"Bad").is_err());
    }
}
