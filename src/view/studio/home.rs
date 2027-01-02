use super::*;
use chrono::Datelike;

fn asset(ctx:&Context,label:&str,bytes:&[u8])->Option<TextureHandle>{
    let img=image::load_from_memory(bytes).ok()?.into_rgb8();
    let rgb=ColorImage::from_rgb([img.width() as usize,img.height() as usize],img.as_raw());
    Some(ctx.load_texture(label,rgb,TextureOptions::LINEAR))
}

fn banner(app:&mut App,ui:&Ui,r:Rect){
    let state=&mut app.desk.studio_ui;
    if state.banner.is_none(){
        state.banner=asset(ui.ctx(),"Studio · Horizonte",include_bytes!("../../../assets/studio.jpg"));
    }
    if let Some(img)=&state.banner{
        let a=r.aspect_ratio()/img.aspect_ratio();
        let size=vec2(a.min(1.),a.recip().min(1.));
        let uv=Rect::from_center_size(pos2(0.5,0.49_f32.max(size.y*0.5)),size);
        Image::new(img).uv(uv).corner_radius(19).paint_at(ui,r);
    }else{block(ui,r,19,Color32::from_rgb(99,43,37));}
    prefs::rim(ui,r,19,glass::white(21));
}

pub(super) fn atlas(app:&mut App,ui:&Ui,r:Rect,i:usize){
    let state=&mut app.desk.studio_ui;
    if state.sleeves.is_none(){
        state.sleeves=asset(ui.ctx(),"Studio · Radio",include_bytes!("../../../assets/collections.jpg"));
    }
    if let Some(img)=&state.sleeves{
        let t=vec2(0.25,1./3.);
        let origin=pos2((i%4) as f32*0.25,((i/4)%3) as f32/3.);
        let uv=Rect::from_min_size(origin,t).shrink(0.003);
        Image::new(img).uv(uv).corner_radius(11).paint_at(ui,r);
    }
}

// Interleave familiar tracks and discoveries. No library writes until Play.
pub(super) fn daily(app:&App,day:usize)->Vec<Id>{
    let mut ids=Vec::with_capacity(24);
    let mut recent=app.db.history.iter().chain(&app.db.liked_at).copied().take(60)
        .filter(|id|*id<app.db.tracks.len() && (!app.online.failed ||
            app.db.offline.contains(id)|| !app.db.remote.contains_key(id)));
    let mut unique=std::collections::HashSet::new();
    for id in recent.by_ref(){
        if unique.insert(id){ids.push(id)}
    }
    if !ids.is_empty(){
        let len=ids.len();
        ids.rotate_left(day%len);
    }
    ids.truncate(12);
    ids
}

fn play_mix(app:&mut App,shuffle:bool){
    let day=chrono::Local::now().ordinal() as usize;
    let mut old=daily(app,day).into_iter();
    let songs=&app.online.songs;
    let n=songs.len();
    let mut queue=Vec::with_capacity(36);
    for i in 0..24{
        if i%2==0 || n==0{
            if let Some(id)=old.next(){if !queue.contains(&id){queue.push(id);}}
        }
        if i<n{
            let song=&songs[(i+day)%n];
            let id=app.db.register_in_feed(song,&app.online.feed);
            if !queue.contains(&id){queue.push(id);}
        }
    }
    if queue.is_empty(){app.online.request(Feed::Home);return}
    if shuffle{fastrand::shuffle(&mut queue);}
    app.queue=queue;
    app.changed();
    app.start_queue(0);
}

fn hero(app:&mut App,ui:&mut Ui,r:Rect){
    banner(app,ui,r);
    let x=r.left()+(r.width()*0.043).clamp(22.,56.);
    let y=r.center().y;
    let compact=r.width()<700.;
    let width=r.width()*0.54;
    let k=(r.height()/262.).clamp(0.78,1.14);
    let top=y-78.*k;
    for (i,h) in [7.,14.,9.,17.,8.].into_iter().enumerate(){
        ui.painter().rect_filled(rect(x+i as f32*4.,top-h/2.,2.4,h),1,PAPER);
    }
    title(ui,x+29.,top,"HECHO PARA TI",12.,PAPER,width-32.);
    let size=(r.width()*0.066).clamp(31.,64.).min(k*59.);
    title(ui,x,y-29.*k,"Tu mix diario",size,PAPER,width);
    let ready=!app.online.songs.is_empty() || !daily(app,0).is_empty();
    let label=if ready{
        if compact{"Favoritos y nuevos sonidos"}else{"Tus favoritos y nuevos sonidos, cada día."}
    }else if app.online.loading{"Preparando tu selección…"}else{"Sin conexión al catálogo"};
    text(ui,x,y+17.*k,label,if compact{13.}else{16.},Color32::from_gray(228));
    let cy=y+69.*k;
    let d=(43.*k).max(36.);
    let play=rect(x,cy-d/2.,if compact{143.}else{151.},d);
    let res=hit(ui,play,Sense::click());
    ui.painter().rect_filled(play,26,if res.hovered(){Color32::WHITE}else{PAPER});
    glyph(ui,pos2(x+if compact{21.}else{25.},cy),if ready{ic::PLAY}else{ic::ARROW_CLOCKWISE},17.,BLACK);
    title_center(ui,play.center()+vec2(10.,0.),
        if ready{"Reproducir"}else if app.online.loading{"Cargando"}else{"Reintentar"},15.,BLACK);
    if res.clicked() && (ready||!app.online.loading){play_mix(app,false);}
    if ready{
        let b=Rect::from_center_size(pos2(play.right()+13.+d/2.,cy),Vec2::splat(d));
        let res=hit(ui,b,Sense::click()).on_hover_text("Reproducir en orden aleatorio");
        ui.painter().circle_filled(b.center(),d/2.,glass::white(if res.hovered(){52}else{23}));
        ui.painter().circle_stroke(b.center(),d/2.,Stroke::new(1_f32,glass::white(89)));
        center(ui,b.center(),ic::SHUFFLE,21.,PAPER);
        if res.clicked(){play_mix(app,true);}
    }
}

fn pager(ui:&mut Ui,end:f32,y:f32,first:&mut usize,count:usize,n:usize){
    let last=count.saturating_sub(n);
    *first=(*first).min(last);
    if last==0{return}
    for (right,icon) in [(false,ic::CARET_LEFT),(true,ic::CARET_RIGHT)]{
        let p=pos2(end-if right{16.}else{56.},y);
        let enabled=if right{*first<last}else{*first>0};
        let r=Rect::from_center_size(p,Vec2::splat(32.));
        let res=hit(ui,r,Sense::click());
        ui.painter().circle_filled(p,15.,glass::white(if enabled && res.hovered(){40}else{15}));
        center(ui,p,icon,16.,if enabled{PAPER}else{Color32::from_gray(108)});
        if enabled&&res.clicked(){*first=if right{(*first+n).min(last)}else{first.saturating_sub(n)};}
    }
}

pub(super) fn show(app:&mut App,ui:&mut Ui,r:Rect){
    if !app.online.started{app.feed(Feed::Home);}
    let gap=app.db.look.gap();
    let margin=(r.width()*0.028).clamp(18.,44.);
    let w=r.width()-margin*2.;
    let x=r.left()+margin;
    let end=x+w;
    let count=app.online.songs.len();
    let spacing=10.+gap*0.8;
    let cols=((w+spacing)/(155.+gap*2.)).round().clamp(3.,9.) as usize;
    let pitch=(w+spacing)/cols as f32;
    let d=pitch-spacing;
    let mut action=None;
    let mut feed=None;
    let mut all=false;
    let mut history=false;
    let mut pane=panel(ui,r);
    ScrollArea::vertical().id_salt("studio-home").auto_shrink([false,false])
        .drag_to_scroll(false).show(&mut pane,|ui|{
        let start=ui.cursor().top();
        let mut y=start+13.;
        let h=(w*0.285).min(r.height()*0.424).clamp(201.,368.);
        let area=rect(x,y,w,h);
        if ui.is_rect_visible(area){hero(app,ui,area);}
        y+=h+33.+gap;
        if count>0{
            title(ui,x,y,"Para escuchar ahora",23.,PAPER,w-195.);
            let more=rect(end-if count>cols{162.}else{77.},y-15.,76.,30.);
            let res=hit(ui,more,Sense::click());
            center(ui,more.center(),"Ver todo",14.,if res.hovered(){PAPER}else{MUTED});
            if res.clicked(){all=true;}
            pager(ui,end,y,&mut app.desk.studio_ui.start,count,cols);
            y+=31.;
            for i in 0..cols.min(count){
                let index=app.desk.studio_ui.start+i;
                let b=rect(x+pitch*i as f32,y,d,d+52.);
                if ui.is_rect_visible(b){
                    if let Some(a)=app.tile(ui,b,index){action=Some(a);}
                }
            }
            y+=d+79.+gap;
        }else if app.online.loading{
            for i in 0..cols{
                let b=rect(x+pitch*i as f32,y-12.,d,d);
                motion::skeleton(ui,b,11);
                motion::skeleton(ui,rect(b.left(),b.bottom()+12.,d*0.68,12.),6);
            }
            y+=d+47.;
        }else{
            title(ui,x,y,"Tu música sin conexión",22.,PAPER,w-190.);
            if button(ui,rect(end-164.,y-17.,164.,34.),ic::DOWNLOAD,"Ver descargas",false){app.go(Page::Downloads);}
            y+=42.;
        }
        let seeds:Vec<_>=orbita::seeds(app).iter().map(|s|(s.id.clone(),s.artist.clone())).collect();
        if !seeds.is_empty() && !app.online.failed {
            title(ui,x,y,"Radios por artista",23.,PAPER,w-100.);
            pager(ui,end,y,&mut app.desk.studio_ui.mixes,seeds.len(),cols);
            y+=32.;
            for i in 0..cols.min(seeds.len()){
                let j=i+app.desk.studio_ui.mixes;
                let b=rect(x+pitch*i as f32,y,d,d);
                if !ui.is_rect_visible(b.expand(20.)){continue}
                let (id,artist)=&seeds[j];
                let res=hit(ui,b,Sense::click()).on_hover_text(format!("Abrir radio de {artist}"));
                atlas(app,ui,b,(j+7)%12);
                let badge=rect(b.left()+10.,b.top()+10.,30.,30.);
                ui.painter().rect_filled(badge,15,Color32::from_black_alpha(154));
                center(ui,badge.center(),ic::BROADCAST,17.,PAPER);
                title(ui,b.left(),b.bottom()+21.,artist,15.,PAPER,d);
                if res.hovered(){prefs::rim(ui,b,11,glass::white(130));}
                if res.clicked(){feed=Some(Feed::Radio(id.clone(),artist.clone()));}
            }
            y+=d+65.+gap;
        }
        if !app.db.history.is_empty(){
            title(ui,x,y,"Últimas escuchas",23.,PAPER,w-120.);
            if chip(ui,rect(end-100.,y-15.,100.,30.),"Historial",false){history=true;}
            y+=28.;
            let ids:Vec<_>=app.db.history.iter().take(6).copied().collect();
            let n=if w<620.{1}else{2};
            for (i,&id) in ids.iter().enumerate(){
                let b=rect(x+(i%n) as f32*(w+20.)/n as f32,y+(i/n) as f32*61.,(w+20.)/n as f32-20.,56.);
                if !ui.is_rect_visible(b){continue}
                let res=hit(ui,b,Sense::click());
                if res.hovered(){block(ui,b,8,glass::white(14));}
                app.cover(ui,rect(b.left()+6.,b.top()+6.,44.,44.),id);
                let track=&app.db.tracks[id];
                title(ui,b.left()+64.,b.top()+17.,&track.title,15.,PAPER,b.width()-76.);
                title(ui,b.left()+64.,b.top()+38.,&track.artist,13.,MUTED,b.width()-76.);
                if res.clicked(){app.queue=ids.clone();app.start_queue(i);}
            }
            y+=ids.len().div_ceil(n) as f32*61.+28.;
        }
        if count>cols{
            title(ui,x,y,"Más para descubrir",23.,PAPER,w);
            y+=32.;
            for i in cols..count{
                let j=i-cols;
                let b=rect(x+pitch*(j%cols) as f32,y+(j/cols) as f32*(d+70.),d,d+52.);
                if ui.is_rect_visible(b){
                    if let Some(a)=app.tile(ui,b,i){action=Some(a);}
                }
            }
            y+=(count-cols).div_ceil(cols) as f32*(d+70.);
        }
        ui.allocate_space(vec2(w,y-start+15.));
    });
    if let Some((i,a))=action{app.song_action(i,a);}
    if let Some(f)=feed{app.feed(f);}
    if history{app.go(Page::History);}
    if all{
        if app.desk.back.len()>=64{app.desk.back.remove(0);}
        let prev=app.location();
        app.desk.back.push(prev);
        app.desk.forward.clear();
        app.desk.all=true;
    }
}
