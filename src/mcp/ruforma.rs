//! One-way RuForma file connection. No Roblox credentials leave the editor.
use crate::app::Editor;

use rbx_dom_weak::{InstanceBuilder, WeakDom};
use rustudio_core::asset_import::{import_local_bytes, TargetKind};
use std::{io::Read, path::PathBuf, sync::mpsc::{channel,Receiver}, time::{Duration,Instant}};
#[cfg(any(target_os="android",target_os="ios"))]
use rustudio_core::ios_dialog as rfd;
const API:&str="https://imo-ruforma-link.imo-ruforma.workers.dev";

fn request_body(uid:u64,endpoint:&str,secret:&str)->String {
    if endpoint=="pair" {serde_json::json!({"account":uid}).to_string()}
    else {serde_json::json!({"account":uid,"secret":secret}).to_string()}
}

// A random, process-local heartbeat. Never send the account or document.
fn online(ctx:&egui::Context) {
    use std::sync::{Mutex,OnceLock};
    static STATE:Mutex<(Option<Instant>,Option<u64>)>=Mutex::new((None,None));
    static SESSION:OnceLock<String>=OnceLock::new();
    if !ctx.input(|i|i.focused){return;}
    let mut status=STATE.lock().unwrap();
    if status.0.is_none_or(|t|t.elapsed()>=Duration::from_secs(45)){
        status.0=Some(Instant::now());
        let wake=ctx.clone();
        std::thread::spawn(move||{
            let id=SESSION.get_or_init(||{
                use std::hash::BuildHasher;
                let h=std::collections::hash_map::RandomState::new();
                format!("{:016x}{:016x}",h.hash_one(1u8),h.hash_one(2u8))
            });
            let n=ureq::post("https://ruforma-mcp.imo-ruforma.workers.dev/presence")
                .config().timeout_global(Some(Duration::from_secs(10))).build()
                .header("X-Session",id.as_str()).send(&[] as &[u8]).ok()
                .and_then(|mut r|r.body_mut().read_to_string().ok())
                .and_then(|s|serde_json::from_str::<serde_json::Value>(&s).ok())
                .and_then(|v|v["active"].as_u64());
            STATE.lock().unwrap().1=n;
            wake.request_repaint();
        });
    }
    let count=status.1;
    let delay=Duration::from_secs(45).saturating_sub(status.0.unwrap().elapsed());
    drop(status);
    ctx.request_repaint_after(delay);
    let [_,_,r,b]=crate::android_bridge::safe_insets_for(ctx);
    let corner=ctx.content_rect().right_bottom()-egui::vec2(r+10.,b+30.);
    let rect=egui::Rect::from_min_size(corner-egui::vec2(115.,22.),egui::vec2(115.,22.));
    let p=ctx.layer_painter(egui::LayerId::new(egui::Order::Middle,egui::Id::new("studio-online")));
    p.rect_filled(rect,5.,egui::Color32::from_black_alpha(205));
    p.text(rect.center(),egui::Align2::CENTER_CENTER,count.map_or_else(||"— online".into(),|n|format!("{n} online")),egui::FontId::proportional(12.),egui::Color32::WHITE);
}

enum Response {
    Paired(String,String),
    Preview(u64,WeakDom,String),
    Imported(u64, WeakDom, String),
}
#[derive(Default)]
pub(super) struct Bridge {
    account:Option<u64>,
    task:Option<Receiver<Result<Response,String>>>,
    sender:String,
    inbox:String,
    expires:Option<Instant>,
    preview:Option<(u64,WeakDom,String)>,
    message:String,
}

fn exchange(endpoint:&str,uid:u64,secret:String,doc:u64)->Result<Response,String>{
    let body=request_body(uid,endpoint,&secret);
    let mut r=ureq::post(format!("{API}/v2/{endpoint}"))
        .config().timeout_global(Some(Duration::from_secs(60))).build()
        .header("Content-Type","application/json").send(body.as_bytes())
        .map_err(|_|"Could not connect. Check the network or create a new pair.")?;
    if r.status().as_u16()==204 {return Err("Nothing sent yet. Send from RuForma and try again.".into());}
    let mut bytes=Vec::new();
    let max=if endpoint=="pair"{2048}else{16<<20};
    r.body_mut().with_config().limit(max).reader().read_to_end(&mut bytes).map_err(|_|"Incomplete response")?;
    if endpoint=="pair" {
        let v:serde_json::Value=serde_json::from_slice(&bytes).map_err(|_|"Invalid response")?;
        let key=|k:&str|v[k].as_str().filter(|s|s.len()==32&&s.bytes().all(|b|b.is_ascii_hexdigit())).map(str::to_owned).ok_or("Invalid pairing response. Try again.");
        return Ok(Response::Paired(key("send")?,key("read")?));
    }
    if !bytes.starts_with(b"glTF"){return Err("Missing or expired transfer".into());}
    let dom=import_local_bytes("RuForma.glb",&bytes,None,TargetKind::Workspace)?;
    let (dom,report)=prepare(dom,"RuForma")?;
    Ok(Response::Preview(doc,dom,report))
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
        std::thread::spawn(move||{let _=tx.send(work());});
    }
}
impl Editor {
    pub(crate) fn ruforma_file(&mut self,path:PathBuf,account:u64,document:u64){
        if self.game.account.user_id()!=Some(account) || self.game.doc.id!=document || self.game.is_playing() {return;}
        let b=&mut self.mcp.ruforma;
        if b.account==Some(account) {
            b.message="Reading RuForma export…".into();
            b.run(move||read_model(path,document));
        }
    }
    pub(super) fn ruforma_poll(&mut self,ctx:&egui::Context){
        online(ctx);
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
            Ok(Response::Paired(sender,inbox))=>{
                b.sender=sender;b.inbox=inbox;
                b.expires=Some(Instant::now()+Duration::from_secs(900));
                b.message="Pair code ready. Paste it in RuForma → IMO.".into();
            }
            Ok(Response::Preview(doc,dom,report))=>{
                if self.game.doc.id==doc && !self.game.is_playing(){
                    b.preview=Some((doc,dom,report));b.message.clear();
                }else{b.message="Place changed. Receive again in Edit mode.".into();}
            }
            Ok(Response::Imported(doc,dom,report))=>{
                if self.game.doc.id!=doc || self.game.is_playing() || self.place_loading(){
                    self.mcp.ruforma.message="Project changed. Import cancelled.".into();return;
                }
                let Some(parent)=self.game.doc.workspace() else{self.mcp.ruforma.message="Open a place with a Workspace.".into();return};
                let roots=self.game.doc.try_paste_dom(dom,parent,"Import from RuForma");
                if roots.is_empty(){self.mcp.ruforma.message="Could not insert this model.".into();return;}
                self.select(roots);
                self.mcp.ruforma.message=report.clone();
                self.info(format!("Imported from RuForma · {report}"));
            }
            Err(msg)=>{b.message=msg;}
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

        let ready=b.task.is_none() && !self.game.is_playing();
        let doc=self.game.doc.id;
        if b.expires.is_some_and(|e|Instant::now()>=e){b.sender.clear();b.inbox.clear();}
        if b.sender.is_empty(){
            ui.label("Free transfers · One private code per model.");
            if ui.add_enabled(ready,egui::Button::new("Connect RuForma")).clicked(){
                b.run(move||exchange("pair",uid,String::new(),doc));
            }
        }else{
            ui.label("Private send code · one model · 15 minutes");
            ui.monospace(&b.sender);
            if ui.button("Copy pair code").clicked(){ui.ctx().copy_text(b.sender.clone());}
            ui.small("RuForma → IMO → paste code → Connect → Send. The relay holds a temporary copy.");
            if ui.add_enabled(ready&&b.preview.is_none(),egui::Button::new("Receive model")).clicked(){
                let k=b.inbox.clone();b.run(move||exchange("receive",uid,k,doc));
            }
            if ready && ui.button("Forget pair code").clicked(){b.sender.clear();b.inbox.clear();b.preview=None;b.message.clear();}
        }
        if let Some((_,_,ref report))=b.preview{
            ui.strong(format!("Incoming model · {report}"));
            if ui.add_enabled(ready,egui::Button::new("Insert into Workspace")).clicked(){
                if let Some((d,m,r))=b.preview.take(){
                    b.sender.clear();b.inbox.clear();
                    b.run(move||Ok(Response::Imported(d,m,r)));
                }
            }else if ui.button("Discard").clicked(){b.preview=None;b.sender.clear();b.inbox.clear();}
        }
        {
            ui.separator();
            if ui.add_enabled(ready,egui::Button::new("Import from RuForma")).clicked(){
                let picker=rfd::AsyncFileDialog::new().set_title("RuForma export").add_filter("RuForma", &["glb","rbxm","rbxmx"]);
                if !self.dialogs.start(crate::file_dialog::Purpose::RuForma{account:uid,document:self.game.doc.id},picker,crate::file_dialog::Kind::PickFile){
                    b.message="Close the other file picker first.".into();
                }
            }
            ui.small("MCP • Ask your AI to use upload_selection for a Roblox-ready model. Assets stored only on this device need Roblox IDs before publishing.");
        }
        if b.task.is_some(){ui.spinner();}
        if !b.message.is_empty(){ui.label(&b.message);}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn ruforma_free_pair(){
        assert_eq!(request_body(2,"pair","unused"),r#"{"account":2}"#);
        assert!(request_body(2,"receive","private").contains("private"));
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
