use super::*;

fn open_tab(app:&mut App,w:f32,tab:usize){
    if app.now.id.is_none(){
        if tab==1{app.show_queue()}else{app.note("Elige una canción para abrir el reproductor.")}
    }else if w<1080. || app.gallery.open{
        if tab==1{app.show_queue()}else{
            app.db.orbit_stage=0;
            app.custom_mode(gallery::Mode::Lyrics);
            app.gallery.open=true;
        }
    }else{
        let current=&mut app.desk.studio_ui;
        current.side=!current.side || current.tab!=tab;
        current.tab=tab;
    }
}

pub(super) fn details(app:&mut App,ui:&mut Ui,r:Rect){
    let Some(id)=app.now.id else{return};
    block(ui,r,0,Color32::from_rgb(21,21,24));
    ui.painter().vline(r.left(),r.y_range(),Stroke::new(1_f32,LINE));
    let x=r.left()+17.;
    let end=r.right()-17.;
    let w=end-x;
    let chosen=app.desk.studio_ui.tab;
    let size=(w-26.)/3.;
    for (i,label) in ["Ahora","Cola","Letra"].iter().enumerate(){
        let b=rect(x+i as f32*size,11.,size,39.);
        let res=hit(ui,b,Sense::click());
        let on=i==chosen;
        title_center(ui,b.center(),label,14.,if on||res.hovered(){PAPER}else{MUTED});
        if on{block(ui,rect(b.center().x-13.,b.bottom(),26.,3.),2,accent());}
        if res.clicked(){app.desk.studio_ui.tab=i;}
    }
    if btn(ui,end-7.,30.,ic::X,"Cerrar",DIM){app.desk.studio_ui.side=false;}
    let body=rect(x,66.,w,r.height()-78.);
    match chosen{
        0=>app.now_panel(ui,body,id),
        1=>{
            title(ui,x,body.top()+15.,"Cola de reproducción",17.,PAPER,w-35.);
            if btn(ui,end-13.,body.top()+15.,ic::ARROWS_OUT_SIMPLE,"Editar cola",DIM){app.show_queue();}
            let mut pane=panel(ui,body.with_min_y(body.top()+45.));
            let first=app.now.index.min(app.queue.len());
            let n=app.queue.len()-first;
            if n==0{pane.weak("No hay más canciones en la cola.");}
            ScrollArea::vertical().id_salt(("studio-queue",id)).show_rows(&mut pane,60.,n,|ui,range|{
                for i in range {
                    let k=first+i;
                    let track=app.queue[k];
                    let b=band(ui,60.);
                    let res=hit(ui,b,Sense::click());
                    if res.hovered(){block(ui,b,10,glass::white(15));}
                    app.cover(ui,rect(x+2.,b.top()+7.,45.,45.),track);
                    let t=&app.db.tracks[track];
                    title(ui,x+58.,b.center().y-10.,&t.title,15.,if k==first{accent()}else{PAPER},w-69.);
                    title(ui,x+58.,b.center().y+11.,&t.artist,13.,MUTED,w-69.);
                    if res.clicked(){app.engine.send(Command::Jump(k));}
                }
            });
        }
        _=>{
            let row=body.with_max_y(123.);
            app.cover(ui,rect(x,row.top(),50.,50.),id);
            let t=&app.db.tracks[id];
            title(ui,x+63.,row.top()+14.,&t.title,15.,PAPER,w-70.);
            title(ui,x+63.,row.top()+36.,&t.artist,13.,MUTED,w-70.);
            let area=body.with_min_y(135.);
            if !cfg!(test){
                app.gallery.search.update(ui.ctx(),id,app.db.remote.get(&id),app.now.duration,app.cache.items.get_mut(&id));
            }
            app.orbit_lines(ui,id,area,accent(),None);
        }
    }
}

fn progress(ui:&mut Ui,r:Rect,f:f32,color:Color32)->Option<f32>{
    let res=hit(ui,r,Sense::click_and_drag());
    let pos=if res.clicked()||res.dragged()||res.drag_stopped(){
        res.interact_pointer_pos().map(|p|((p.x-r.left())/r.width()).clamp(0.,1.))
    }else{None};
    let t=pos.unwrap_or(f).clamp(0.,1.);
    let w=r.width()*t;
    let y=r.center().y;
    let h=if res.hovered()||res.dragged(){5.}else{3.5};
    block(ui,rect(r.left(),y-h/2.,r.width(),h),3,glass::white(51));
    if w>0.{block(ui,rect(r.left(),y-h/2.,w,h),3,color);}
    if res.hovered()||res.dragged(){ui.painter().circle_filled(pos2(r.left()+w,y),5.,PAPER);}
    if res.clicked()||res.drag_stopped(){pos}else{None}
}

pub(super) fn dock(app:&mut App,ui:&mut Ui,w:f32,y:f32){
    let full=app.gallery.open;
    let base=if full{Color32::from_black_alpha(60)}else{Color32::from_rgb(26,26,29)};
    block(ui,rect(0.,y,w,86.),0,base);
    ui.painter().hline(0.0..=w,y,Stroke::new(1_f32,glass::white(22)));
    let m=w/2.;
    let cy=y+43.;
    let width=(w*0.405).min(w-536.).clamp(280.,665.);
    let left=m-width/2.;
    let d=54.*app.db.look.art as f32/100.;
    let cover=Rect::from_center_size(pos2(48.,cy),Vec2::splat(d));
    let limit=(left-130.).max(95.);
    if let Some(id)=app.now.id{
        let tex=app.art.as_ref().or_else(||app.texture(id));
        picture(ui,cover,tex,8);
        if hit(ui,cover,Sense::click()).on_hover_text("Reproductor · F11").clicked(){app.gallery.open=!full;}
        let t=&app.db.tracks[id];
        title(ui,87.,cy-10.,&t.title,15.,PAPER,limit);
        let a=hit(ui,rect(86.,cy+2.,limit,23.),Sense::click());
        title(ui,87.,cy+12.,if app.now.loading{"Preparando audio…"}else{&t.artist},13.,if a.hovered(){accent()}else{MUTED},limit);
        if a.clicked(){app.gallery.open=false;app.open_artist(id);}
        let liked=app.db.likes.contains(&id);
        if btn(ui,left-19.,cy,ic::HEART,if liked{"Quitar de Favoritas"}else{"Guardar en Favoritas"},if liked{accent()}else{DIM}){
            app.like(id);
        }
    }else{
        let area=rect(21.,cy-26.,52.,52.);
        block(ui,area,9,glass::white(14));
        center(ui,area.center(),ic::MUSIC_NOTES,22.,MUTED);
        title(ui,86.,cy,"Elige una canción",14.,MUTED,left-94.);
    }
    let row=y+29.;
    if btn(ui,m-99.,row,ic::SHUFFLE,"Aleatorio",if app.connect.ordered.is_some(){accent()}else{DIM}){app.mix_queue();}
    if btn(ui,m-51.,row,ic::SKIP_BACK,"Anterior",PAPER){app.skip(-1);}
    if play_button(ui,pos2(m,row),39.,!app.now.playing,PAPER){app.toggle();}
    if btn(ui,m+51.,row,ic::SKIP_FORWARD,"Siguiente",PAPER){app.skip(1);}
    if btn(ui,m+99.,row,if app.repeat==Repeat::One{ic::REPEAT_ONCE}else{ic::REPEAT},"Repetir",if app.repeat==Repeat::Off{DIM}else{accent()}){
        app.repeat=app.repeat.next();
        app.engine.send(Command::Repeat(app.repeat));
    }
    let duration=if app.now.duration>0.{app.now.duration}else{app.now.id.map_or(0.,|i|app.db.tracks[i].seconds as f32)};
    let bar=app.db.look.rail(rect(left+43.,y+53.,width-86.,22.));
    if let Some(t)=progress(ui,bar,app.now.pos/duration.max(1.),accent()){
        if duration>0.{app.engine.send(Command::Seek(t*duration));}
    }
    center(ui,pos2(bar.left()-25.,bar.center().y),&clock(app.now.pos as u64),12.,MUTED);
    center(ui,pos2(bar.right()+25.,bar.center().y),&clock(duration as u64),12.,MUTED);
    let compact=w<1080.;
    let side=app.desk.studio_ui.side && !full && !compact;
    for (i,(icon,name)) in [(ic::PLAY_CIRCLE,"En reproducción"),(ic::QUEUE,"Cola"),(ic::MICROPHONE_STAGE,"Letra")].into_iter().enumerate(){
        if i==0 && (compact||full){continue}
        let x=w-[244.,207.,170.][i];
        if btn(ui,x,cy,icon,name,if side && app.desk.studio_ui.tab==i{accent()}else{DIM}){open_tab(app,w,i);}
    }
    let v=if app.muted{0.}else{app.db.volume()};
    if btn(ui,w-132.,cy,if v==0.{ic::SPEAKER_SLASH}else{ic::SPEAKER_HIGH},"Volumen",DIM){
        app.muted=!app.muted;app.adjust();
    }
    if let Some(t)=slider(ui,rect(w-112.,cy-10.,63.,20.),v){
        app.db.volumes[0]=t;app.muted=false;app.adjust();
    }
    if btn(ui,w-25.,cy,if full{ic::CARET_DOWN}else{ic::ARROWS_OUT_SIMPLE},"Reproductor · F11",DIM){
        if app.now.id.is_some(){app.gallery.open=!full;}else{app.note("Elige una canción para ampliar el reproductor.");}
    }
}

impl App{
    pub(crate) fn studio_stage(&mut self,ui:&mut Ui,id:Id,palette:[Color32;2]){
        let r=ui.max_rect();
        let w=r.width();
        let h=r.height();
        if !finish::oled(){
            glass::field(ui,r,palette,1.9,false);
            ui.painter().rect_filled(r,0,Color32::from_black_alpha(115));
        }
        if btn(ui,36.,34.,ic::CARET_DOWN,"Volver · Esc",PAPER){self.gallery.open=false;}
        if btn(ui,80.,34.,ic::PICTURE_IN_PICTURE,"Minirreproductor",DIM){self.desk.mini=true;}
        if btn(ui,w-79.,34.,ic::FADERS_HORIZONTAL,"Sonido",DIM){self.desk.section=3;self.scene.settings=true;}
        if btn(ui,w-36.,34.,ic::GEAR_SIX,"Apariencia",DIM){self.desk.section=1;self.scene.settings=true;}
        for (i,label) in ["Letra","Vinilo","Cine","Video"].iter().enumerate(){
            let b=rect(w/2.-163.+i as f32*82.,15.,78.,36.);
            let res=hit(ui,b,Sense::click());
            if i==0||res.hovered(){block(ui,b,18,glass::white(if i==0{34}else{16}));}
            title_center(ui,b.center(),label,14.,if i==0{PAPER}else{DIM});
            if res.clicked(){
                if i==3{self.custom_mode(gallery::Mode::Video);}
                else{self.db.orbit_stage=i as u8;self.custom_mode(gallery::Mode::Normal);}
            }
        }
        let cy=(h-33.)/2.;
        let d=(w*0.32).min(h-249.).clamp(202.,554.);
        let cx=w*0.257;
        let art=Rect::from_center_size(pos2(cx,cy-32.),Vec2::splat(d));
        for k in (1..6).rev(){block(ui,art.translate(vec2(0.,8.)).expand(k as f32*2.),20,Color32::from_black_alpha(12));}
        picture(ui,art,self.texture(id).or(self.art.as_ref()),15);
        if hit(ui,art,Sense::click()).on_hover_text("Ver vinilo").clicked(){self.db.orbit_stage=1;self.changed();}
        let track=&self.db.tracks[id];
        title(ui,art.left(),art.bottom()+33.,&track.title,25.,PAPER,d-38.);
        title(ui,art.left(),art.bottom()+62.,&track.artist,16.,DIM,d-18.);
        if btn(ui,art.right()-14.,art.bottom()+35.,ic::LIST_PLUS,"Añadir a playlist",DIM){self.adding=Some(id);}
        let lyrics=rect(w*0.496,86.,w*0.44,h-249.);
        self.orbit_lines(ui,id,lyrics,accent(),None);
        let y=h-123.;
        let x=lyrics.left()+15.;
        let offset=self.db.extras.get(&id).map_or(0,|s|s.sync_ms);
        if btn(ui,x,y,ic::MINUS,"Retrasar 0,1 s",DIM){
            self.db.extras.entry(id).or_default().sync_ms=offset.saturating_sub(100);self.changed();
        }
        let badge=rect(x+16.,y-16.,86.,32.);
        center(ui,badge.center(),&format!("{:+.1} s",offset as f32/1000.),14.,PAPER);
        if hit(ui,badge,Sense::click()).on_hover_text("Restablecer sincronización").clicked(){
            self.db.extras.entry(id).or_default().sync_ms=0;self.changed();
        }
        if btn(ui,x+119.,y,ic::PLUS,"Adelantar 0,1 s",DIM){
            self.db.extras.entry(id).or_default().sync_ms=offset.saturating_add(100);self.changed();
        }
        dock(self,ui,w,h-86.);
    }
}
