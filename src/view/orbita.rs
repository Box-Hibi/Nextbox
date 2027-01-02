//! Órbita. Compiled desktop layout, sharing App's existing navigation and transport.
use super::*;
mod stage;
use glass::white;
use egui::epaint::{Mesh,Vertex};
use chrono::Timelike;

fn mix(a:Color32,b:Color32,t:f32)->Color32 {
    let v=|i:usize|(a[i] as f32+(b[i] as f32-a[i] as f32)*t.clamp(0.,1.)) as u8;
    Color32::from_rgb(v(0),v(1),v(2))
}

pub(super) fn backdrop(app:&App,ui:&Ui,r:Rect) {
    let active=app.now.id.and_then(|id|app.cache.items.get(&id).map(|a|a.palette)
        .or_else(||app.db.remote.get(&id).and_then(|s|app.online.colors.get(&s.id).copied())));
    let palette=active.unwrap_or([Color32::from_rgb(76,79,186),Color32::from_rgb(163,96,183)]);
    glass::field(ui,r,palette,2.7,false);
    if finish::liquid(){
        if let Some(grid)=app.now.id.and_then(|id|app.cache.haze.get(&id)){stage::haze(ui,grid,0.34);}
    }
    block(ui,r,0,Color32::from_rgba_unmultiplied(6,8,17,if finish::liquid(){113}else{176}));
}

fn centered(ui:&Ui,area:Rect,label:&str,size:f32,c:Color32) {
    let mut job=epaint::text::LayoutJob::simple_singleline(label.to_string(),FontId::new(size,FontFamily::Name("strong".into())),c);
    job.wrap.max_width=area.width().max(1.);
    job.wrap.max_rows=1;
    job.wrap.break_anywhere=true;
    let galley=ui.painter().layout_job(job);
    ui.painter().galley(area.center()-galley.size()*0.5,galley,c);
}

pub(super) fn artist(ui:&Ui,r:Rect,info:&catalog::Profile,pic:Option<&TextureHandle>)->f32 {
    if let Some(tex)=pic {
        let aspect=tex.size_vec2().x/tex.size_vec2().y;
        let frac=(r.height()/r.width()*aspect).min(1.);
        let mut mesh=Mesh::with_texture(tex.id());
        for (y,a) in [(0.,215),(0.34,205),(0.68,70),(1.,0)] {
            for x in [0.,1.] {
                let uv=pos2(x,0.36*(1.-frac)+y*frac);
                mesh.vertices.push(Vertex{pos:r.min+r.size()*vec2(x,y),uv,color:white(a)});
            }
        }
        for i in [0,2,4] {mesh.add_triangle(i,i+1,i+2);mesh.add_triangle(i+2,i+1,i+3);}
        ui.painter().add(mesh);
    }
    let by=r.center().y+0.16*r.height();
    let font=(r.width()/(info.name.chars().count().max(1) as f32*0.69)).clamp(26.,60.);
    let t=rect(r.left()+20.,by-34.,r.width()-40.,68.);
    centered(ui,t.translate(vec2(0.,2.)),&info.name,font,Color32::from_black_alpha(80));
    centered(ui,t,&info.name,font,WHITE);
    let stats=[(&info.monthly,"oyentes mensuales"),(&info.subs,"suscriptores")].into_iter()
        .filter(|(s,_)|!s.is_empty()).map(|(s,l)|format!("{} {}",explore::counter(s),l)).collect::<Vec<_>>().join("    ·    ");
    centered(ui,t.translate(vec2(0.,font/2.+19.)),if stats.is_empty(){"ARTISTA"}else{&stats},13.,white(200));
    r.bottom()+19.
}

// The seed order is stable while browsing. Each mix opens the actual related-song feed.
pub(super) fn seeds(app:&App)->Vec<&catalog::Song> {
    let mut out:Vec<&catalog::Song>=Vec::with_capacity(8);
    for song in app.db.history.iter().chain(&app.db.liked_at)
        .take(64).filter_map(|id|app.db.remote.get(id)).chain(app.online.songs.iter().take(64)) {
        if song.artist.trim().is_empty()||song.id.is_empty()||out.iter().any(|s|
            s.id==song.id || (!s.channel.is_empty()&&s.channel==song.channel) || s.artist.eq_ignore_ascii_case(&song.artist)) {continue}
        out.push(song);
        if out.len()==8{break}
    }
    out
}

const COLORS:[([u8;3],[u8;3]);6]=[
    ([54,229,209],[29,62,175]),([255,151,192],[193,23,77]),([255,196,57],[231,69,29]),
    ([171,136,253],[103,41,186]),([255,156,93],[207,58,125]),([154,218,110],[0,116,119])
];
fn poster(ui:&Ui,r:Rect,index:usize,artist:&str,lift:f32) {
    let (a,b)=COLORS[index%COLORS.len()];
    let a=Color32::from_rgb(a[0],a[1],a[2]);
    let b=Color32::from_rgb(b[0],b[1],b[2]);
    let mut m=Mesh::default();
    let n=14u32;
    for j in 0..=n {
        // Cluster the end rows around each corner to follow the rounded rim.
        let edge = j.min(n-j);
        let radius=10.;
        let v = if edge <= 3 {
            let distance = radius * (1. - (edge as f32 * std::f32::consts::FRAC_PI_6).cos()) / r.height();
            if j < n/2 {distance} else {1.-distance}
        } else { (j - 2) as f32 / (n - 4) as f32 };
        let dy=(radius-v.min(1.-v)*r.height()).max(0.);
        let cut=radius-(radius*radius-dy*dy).sqrt();
        for i in 0..=n{
            let u=i as f32/n as f32;
            let wave=(u*3.4+v*2.5+index as f32*1.8+lift*0.35).sin();
            let color=mix(mix(a,b,v+wave*0.24),Color32::BLACK,v.powi(3)*0.43+0.06);
            m.colored_vertex(pos2(r.left()+cut+(r.width()-2.*cut)*u,r.top()+r.height()*v),color);
            if j>0&&i>0{
                let k=j*(n+1)+i;
                m.add_triangle(k-n-2,k-n-1,k);m.add_triangle(k-n-2,k,k-1);
            }
        }
    }
    ui.painter().add(m);
    for line in 0..13 {
        let t = line as f32 / 12.;
        let points = (0..=32).map(|i| {
            let u = i as f32 / 32.;
            let phase = index as f32 * 1.7 + u * 5. + t * 1.35 + lift * 0.24;
            let v = 0.30 + (t - 0.5) * 0.17 + phase.sin() * (0.07 + 0.035 * t);
            r.min + r.size() * vec2(u, v)
        }).collect::<Vec<_>>();
        ui.painter().add(Shape::line(points, Stroke::new(0.85, white(30 + line * 2))));
    }
    prefs::rim(ui,r,10,white(38));
    let x=r.left()+13.;
    let w=r.width()-26.;
    for (i,h) in [3.,6.,4.,7.,2.].into_iter().enumerate(){
        let p=pos2(x+2.+3.*i as f32,r.top()+19.);
        ui.painter().line_segment([p-vec2(0.,h),p+vec2(0.,h)],Stroke::new(1.6,WHITE));
    }
    title(ui,x+22.,r.top()+19.,"Nextbox",11.,white(228),w-19.);
    let size=(w*0.26).clamp(21.,43.);
    title(ui,x,r.center().y-2.,&format!("Mix {:02}",index+1),size,WHITE,w);
    title(ui,x,r.bottom()-39.,"A partir de",11.,white(194),w);
    title(ui,x,r.bottom()-20.,artist,14.,WHITE,w);
    if lift>0.05 && w>110. {glyph(ui,r.right_top()+vec2(-20.,20.),ic::ARROW_UP_RIGHT,17.,white((lift*255.) as u8))}
}

pub(super) fn page(app:&mut App,ui:&mut Ui,r:Rect) {
    if app.page!=Page::Online || app.desk.all || app.online.feed!=Feed::Home {
        return interfaces::classic(app,ui,r)
    }
    if !app.online.started {app.feed(Feed::Home);}
    let count=app.online.songs.len();
    if count==0 && seeds(app).is_empty() {return app.explore(ui,r)}
    app.scene.focus=app.scene.focus.min(count.saturating_sub(1));
    let mut pane=panel(ui,r);
    let mut go=None;
    let mut action=None;
    let mut all=false;
    let gap=app.db.look.gap();
    let pad=if r.width()<650.{9.+gap}else{16.+gap};
    let x=r.left()+pad;
    let w=r.width()-2.*pad;
    let end=x+w;
    ScrollArea::vertical().id_salt("orbita-home").auto_shrink([false,true]).drag_to_scroll(false).show(&mut pane,|ui|{
        let start=ui.cursor().top();
        let mut y=start+32.;
        let greeting=match chrono::Local::now().hour(){6..=11=>"Buenos días",12..=18=>"Buenas tardes",_=>"Buenas noches"};
        let label=if app.db.nickname.trim().is_empty(){greeting.to_owned()}else{format!("{}, {}",greeting,app.db.nickname.trim())};
        title(ui,x,y,&label,if w>690.{30.}else{23.},WHITE,w-217.);
        if button(ui,rect(end-206.,y-16.,160.,32.),ic::CHART_LINE_UP,&format!("Top {}",if catalog::region_name(&app.db.region).chars().count()>11 {app.db.region.as_str()}else{catalog::region_name(&app.db.region)}),false) {
            go=Some(Feed::Charts(app.db.region.clone()))
        }
        if btn(ui,end-16.,y,ic::ARROW_CLOCKWISE,"Actualizar",DIM){app.online.request(Feed::Home)}
        y+=34.;
        if app.online.loading {motion::skeleton(ui,rect(x,y-7.,w,3.),2);}
        let cols=if w>800.{3}else{2};
        let quick=count.min(cols*2);
        let pitch=(w+10.)/cols as f32;
        for (i,s) in app.online.songs.iter().take(quick).enumerate(){
            let b=rect(x+pitch*(i%cols) as f32,y+(52.+gap)*(i/cols) as f32,pitch-10.,52.);
            if !ui.is_rect_visible(b){continue}
            let resp=hit(ui,b,Sense::click());
            app.prepare_player(&resp);
            block(ui,b,11,white(if resp.hovered(){36}else{16}));
            picture(ui,Rect::from_min_size(b.min,Vec2::splat(52.)),app.online.pics.get(&s.id),10);
            title(ui,b.left()+65.,b.center().y-9.,&s.name,15.,WHITE,b.width()-101.);
            title(ui,b.left()+65.,b.center().y+11.,&s.artist,12.,white(170),b.width()-80.);
            if resp.hovered(){glyph(ui,b.right_center()-vec2(20.,0.),ic::PLAY,17.,WHITE)}
            if let Some(a)=app.menu(&resp,i){action=Some(a)}
        }
        y+=quick.div_ceil(cols) as f32*(52.+gap)+15.+gap;
        let picks=seeds(app);
        let known:Vec<_>=picks.iter().map(|s|s.artist.clone()).collect();
        if !picks.is_empty(){
            title(ui,x,y,"Mezclas para ti",22.,WHITE,w-112.);
            let visible=(((w+14.)/165.).round() as usize).clamp(2,6).min(picks.len());
            let mut offset=app.desk.mix_offset.min(picks.len()-visible);
            if visible<picks.len(){
                if btn(ui,end-55.,y,ic::CARET_LEFT,"Anteriores",DIM){offset=offset.saturating_sub(1)}
                if btn(ui,end-16.,y,ic::CARET_RIGHT,"Más mezclas",DIM){offset=(offset+1).min(picks.len()-visible)}
            }
            let step=((w+14.)/visible as f32).min(254.);
            let h=((step-14.)*1.2).clamp(143.,240.);
            y+=29.;
            for (j,s) in picks.iter().enumerate().skip(offset).take(visible){
                let area=rect(x+step*(j-offset) as f32,y,step-14.,h);
                if !ui.is_rect_visible(area){continue}
                let resp=hit(ui,area,Sense::click()).on_hover_text(format!("Abrir mezcla de {}",s.artist));
                let k=glass::spring(ui.ctx(),resp.id.with("raise"),if resp.hovered(){1.}else{0.},app.db.reduce_motion);
                poster(ui,area.translate(vec2(0.,-4.*k)),j,&s.artist,k);
                if resp.clicked(){go=Some(Feed::Radio(s.id.clone(),s.artist.clone()))}
            }
            app.desk.mix_offset=offset;
            y+=h+37.;
        }
        if count>0 {
            title(ui,x,y,"Descubre más",22.,WHITE,w-115.);
            if chip(ui,rect(end-100.,y-15.,100.,30.),"Ver todo",false){all=true;}
            y+=28.;
            let cols=(((w+14.)/158.).round() as usize).clamp(2,9);
            let pitch=(w+14.)/cols as f32;
            let from=if quick<count {quick}else{0};
            let mut rows=[Vec::new(),Vec::new(),Vec::new()];
            let mut artists=std::collections::HashSet::new();
            for i in from..count {
                let s=&app.online.songs[i];
                let familiar=known.iter().any(|p|p.eq_ignore_ascii_case(&s.artist));
                let group=if familiar {1}else if artists.insert(s.artist.to_lowercase()){0}else{2};
                rows[group].push(i);
            }
            let mut first=true;
            for (k,items) in rows.iter().enumerate(){
                if items.is_empty(){continue}
                if !first{
                    y+=gap+9.;
                    title(ui,x,y,["Nuevos artistas","Más de tus artistas","Para seguir explorando"][k],21.,WHITE,w);
                    y+=26.;
                }
                first=false;
                let step=pitch+44.+gap;
                for (j,&i) in items.iter().take(cols*2).enumerate(){
                    let b=rect(x+(j%cols) as f32*pitch,y+(j/cols) as f32*step,pitch-14.,pitch+45.);
                    if ui.is_rect_visible(b){
                        if let Some(a)=app.tile(ui,b,i){action=Some(a)}
                    }
                }
                y+=items.len().min(cols*2).div_ceil(cols) as f32*step;
            }
        }
        ui.allocate_space(vec2(w,(y-start+16.).max(1.)));
    });
    if let Some((i,a))=action{app.song_action(i,a)}
    if let Some(f)=go{app.feed(f)}
    if all {
        let previous=app.location();
        if app.desk.back.len()>=64 { app.desk.back.remove(0); }
        app.desk.back.push(previous);
        app.desk.forward.clear();
        app.desk.all=true;
    }
}

#[cfg(test)]
mod checks;
