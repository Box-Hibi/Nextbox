use super::*;
use gallery::Mode;

const SCENES:[&str;14]=["Eclipse","Póster","Órbita","Editorial","Nocturno","Verso","Panorama","Retrato","Neón","Aire","Horizonte","Eco","Luna","Telón"];

pub(super) fn haze(ui:&Ui,grid:&media::Haze,opacity:f32) {
    let mut m=Mesh::default();
    let r=ui.max_rect();
    for (y,line) in grid.iter().enumerate(){
        for (x,&color) in line.iter().enumerate(){
            let k=(y*9+x) as u32;
            let p=r.min+r.size()*vec2(x as f32/8.,y as f32/6.);
            m.colored_vertex(p,color.gamma_multiply(opacity));
            if x>0&&y>0{m.add_triangle(k-10,k-9,k);m.add_triangle(k-10,k,k-1);}
        }
    }
    ui.painter().add(m);
}

// The grooves and tonearm stay in place. Only the label and the index mark rotate.
fn record(ui:&Ui,area:Rect,img:Option<&TextureHandle>,angle:f32,pos:f32,playing:bool){
    let p=ui.painter();
    let center=area.center()-vec2(area.width()*0.048,0.);
    let radius=area.width()*0.436;
    let dir=|a:f32|vec2(a.cos(),a.sin());
    p.circle_filled(center+vec2(0.,radius*0.063),radius*1.02,Color32::from_black_alpha(64));
    p.circle_filled(center,radius,Color32::from_rgb(10,9,16));
    let mut sheen=Mesh::default();
    sheen.colored_vertex(center,white(0));
    for i in 0..=96 {
        let t=std::f32::consts::TAU*i as f32/96.;
        sheen.colored_vertex(center+dir(t)*radius,white((51.*(t+0.9).cos().powi(14)+8.) as u8));
        if i>0{sheen.add_triangle(0,i,i+1);}
    }
    p.add(sheen);
    for i in 0..44 {
        p.circle_stroke(center,radius*(0.39+i as f32*0.0138),Stroke::new(if i%11==0{1.35}else{0.72},white(if i%11==0{44}else{16})));
    }
    p.circle_stroke(center,radius,Stroke::new(1.,white(59)));
    p.circle_filled(center+dir(angle)*radius*0.94,2.,white(180));
    let small=Rect::from_center_size(center,Vec2::splat(radius*0.75));
    if let Some(t)=img{
        let mut disc=Mesh::with_texture(t.id());
        disc.vertices.push(Vertex{pos:center,uv:pos2(0.5,0.5),color:WHITE});
        for i in 0..=64 {
            let t=i as f32*std::f32::consts::TAU/64.;
            disc.vertices.push(Vertex{pos:center+dir(t)*small.width()*0.5,uv:pos2(0.5,0.5)+dir(t-angle)*0.499,color:WHITE});
            if i>0{disc.add_triangle(0,i,i+1);}
        }
        p.add(disc);
    }else{p.circle_filled(center,small.width()*0.5,accent());}
    p.circle_filled(center,5.,BG);
    p.circle_filled(center,2.4,white(225));
    let joint=center+vec2(1.01,-0.88)*radius;
    let tip=center+vec2(if playing {0.90-0.4*pos}else{1.08},0.10)*radius;
    let knee=joint.lerp(tip,0.8)+vec2(0.04,0.)*radius;
    for (delta,c) in [(vec2(4.,5.),Color32::from_black_alpha(170)),(Vec2::ZERO,white(225))] {
        p.line_segment([joint+delta,knee+delta],Stroke::new(3.4,c));
        p.line_segment([knee+delta,tip+delta],Stroke::new(3.4,c));
    }
    p.line_segment([knee.lerp(tip,0.6),tip],Stroke::new(9.,accent()));
    for (rad,c) in [(0.081,BG),(0.067,white(180)),(0.054,Color32::from_gray(65)),(0.032,white(160))] {p.circle_filled(joint,rad*radius,c);}
}

fn line_layout(ui:&Ui,line:&media::Line,time:f32,size:f32,width:f32,on:bool,centered:bool,ink:Color32,color:Color32,italic:bool)->Arc<egui::Galley>{
    let font=if on{FontId::new(size,FontFamily::Name("strong".into()))}else{FontId::proportional(size)};
    let mut job=epaint::text::LayoutJob::default();
    job.wrap.max_width=width;
    job.wrap.max_rows=if centered{5}else{3};
    job.wrap.break_anywhere=false;
    job.halign=if centered{Align::Center}else{Align::LEFT};
    let mut section=|s:&str,c:Color32|{
        let mut format=epaint::text::TextFormat::simple(font.clone(),c);
        format.italics=italic;
        job.append(s,0.,format);
    };
    if on&&!line.beats.is_empty(){
        let passed=line.beats.partition_point(|(at,_)|*at<=time);
        for (i,&(_,from)) in line.beats.iter().enumerate(){
            let to=line.beats.get(i+1).map_or(line.words.len(),|b|b.1);
            let c=if i+1==passed{color}else if i<passed{ink}else{white(131)};
            if let Some(s)=line.words.get(from..to){section(s,c)}
        }
    }else{section(&line.words,ink);}
    ui.painter().layout_job(job)
}

impl App {
    pub(crate) fn orbit_player(&mut self,ui:&mut Ui,id:Id,palette:[Color32;2],age:f32) {
        let r=ui.max_rect();
        let w=r.width();
        let h=r.height();
        let mode=self.db.orbit_stage;
        let cinema=mode==2;
        let still=self.db.reduce_motion||self.db.player.still;
        if !finish::oled(){
        self.scene.paint(ui,palette,!still&&self.now.playing,still);
        if let Some(old)=self.gallery.past.and_then(|old|self.cache.haze.get(&old)).filter(|_|age<1.){haze(ui,old,0.52*(1.-age));}
        if let Some(grid)=self.cache.haze.get(&id){haze(ui,grid,0.52*age);}
        block(ui,r,0,Color32::from_rgba_unmultiplied(4,6,15,if cinema{114}else{103}));
        }
        let color=mix(palette[1],WHITE,0.67);
        let art=self.texture(id).or(self.art.as_ref()).cloned();
        let duration=if self.now.duration>0.{self.now.duration}else{self.db.tracks[id].seconds as f32};
        let pos=(self.now.pos/duration.max(1.)).clamp(0.,1.);
        let artist=self.db.tracks[id].artist.clone();
        let name=self.db.tracks[id].title.clone();
        let (now, input) = ui.input(|i| (i.time, !i.events.is_empty() || i.pointer.any_down()));
        let last = ui.ctx().data_mut(|data| {
            let last = data.get_temp_mut_or_insert_with("orbita-controls".into(), || now);
            if input || !cinema || !self.now.playing || self.scene.settings || self.desk.queue_open {
                *last = now;
            }
            *last
        });
        if cinema && now - last > 3. {
            self.orbit_cinema(ui,id,r,art.as_ref(),color,&name,&artist,true);
            return;
        }
        if btn(ui,36.,34.,ic::CARET_DOWN,"Volver · Esc",WHITE){self.gallery.open=false;}
        if btn(ui,79.,34.,ic::PICTURE_IN_PICTURE,"Minirreproductor",white(212)){self.desk.mini=true;}
        let x=w*0.5-163.;
        let bar=rect(x,14.,326.,40.);
        block(ui,bar,21,Color32::from_black_alpha(69));
        prefs::rim(ui,bar,21,white(26));
        for (i,label) in ["Portada","Vinilo","Cine","Video"].iter().enumerate(){
            let cell=rect(x+4.+80.*i as f32,18.,78.,32.);
            let resp=hit(ui,cell,Sense::click());
            let selected=i==mode as usize;
            if selected||resp.hovered(){block(ui,cell,17,white(if selected{234}else{28}));}
            center(ui,cell.center(),label,14.,if selected{BG}else{WHITE});
            if resp.clicked(){
                if i==3 {self.custom_mode(Mode::Video);}
                else {self.db.orbit_stage=i as u8;self.custom_mode(Mode::Normal);}
            }
        }
        if btn(ui,w-121.,34.,ic::FADERS_HORIZONTAL,"Ecualizador",WHITE){self.scene.settings=true;self.desk.section=3;}
        if btn(ui,w-79.,34.,ic::QUEUE,"Cola",WHITE){self.show_queue()}
        if btn(ui,w-36.,34.,ic::GEAR_SIX,"Apariencia",WHITE){self.scene.settings=true;self.desk.section=1;}
        if cinema {
            self.orbit_cinema(ui,id,r,art.as_ref(),color,&name,&artist,false);
            self.orbit_transport(ui,id,w*0.5,h-58.,(w*0.39).clamp(292.,510.),duration,pos,true,color);
            return;
        }
        let cx=w*0.267;
        let d=(w*0.329).min(h-283.).clamp(182.,570.);
        let top=64.+(h-273.-d)*0.48;
        let b=rect(cx-d/2.,top,d,d);
        let a=hit(ui,b,Sense::click()).on_hover_text(if mode==1{"Mostrar portada"}else{"Mostrar vinilo"});
        if a.clicked(){self.db.orbit_stage=1-mode;self.changed();}
        if mode==1 {
            let angle=if still{0.}else{self.now.pos*0.63};
            record(ui,b.expand(8.),art.as_ref(),angle,pos,self.now.playing);
        }else{
            for n in (1..=6).rev() {
                block(ui,b.translate(vec2(0.,8.)).expand(n as f32*2.),16,Color32::from_black_alpha(9));
            }
            let slide=if still{0.}else{1.-age};
            picture(ui,b.shrink(d*0.032*slide).translate(vec2(11.*slide,0.)),art.as_ref(),14);
        }
        let y=b.bottom()+31.;
        let span=d.max(256.);
        if btn(ui,cx-span*0.5+13.,y+8.,ic::LIST_PLUS,"Añadir a playlist",white(193)){self.adding=Some(id);}
        if btn(ui,cx+span*0.5-13.,y+8.,ic::HEART,"Favoritas",if self.db.likes.contains(&id){PINK}else{white(205)}){self.like(id);}
        centered(ui,rect(cx-span*0.5+33.,y-13.,span-66.,26.),&name,(d*0.055).clamp(17.,25.),WHITE);
        let ar=rect(cx-span*0.5+30.,y+15.,span-60.,23.);
        let link=hit(ui,ar,Sense::click());
        centered(ui,ar,&artist,14.,if link.hovered(){WHITE}else{white(174)});
        if link.clicked(){self.gallery.open=false;self.open_artist(id);}
        self.orbit_transport(ui,id,cx,y+72.,span,duration,pos,false,color);
        let lyrics=rect(w*0.503,83.,w*0.448,h-154.);
        self.orbit_lines(ui,id,lyrics,color,None);
        let sync=self.db.extras.get(&id).map_or(0,|e|e.sync_ms);
        let mid=lyrics.center().x;
        let y=h-37.;
        let pill=rect(mid-89.,y-17.,178.,34.);
        block(ui,pill,17,Color32::from_black_alpha(46));
        center(ui,pos2(mid,y),&format!("{:+.1} s",sync as f32/1000.),13.,WHITE);
        if hit(ui,rect(mid-39.,y-15.,78.,30.),Sense::click()).on_hover_text("Restablecer sincronización").clicked(){
            self.db.extras.entry(id).or_default().sync_ms=0;self.changed();
        }
        for (dir,icon,label) in [(-1,ic::MINUS,"Retrasar 0,1 s"),(1,ic::PLUS,"Adelantar 0,1 s")] {
            if btn(ui,mid+dir as f32*64.,y,icon,label,WHITE){
                self.db.extras.entry(id).or_default().sync_ms=sync.saturating_add(dir*100).clamp(-30000,30000);
                self.changed();
            }
        }
    }

    fn orbit_transport(&mut self,ui:&mut Ui,id:Id,x:f32,y:f32,w:f32,duration:f32,pos:f32,cinema:bool,color:Color32){
        let left=x-w*0.5;
        if let Some(f)=slider(ui,self.db.look.rail(rect(left+45.,y-11.,w-90.,22.)),pos){
            if duration>0.{self.engine.send(Command::Seek(f*duration))}
        }
        center(ui,pos2(left+16.,y),&clock(self.now.pos as u64),12.,white(202));
        center(ui,pos2(x+w/2.-16.,y),&clock(duration as u64),12.,white(202));
        let cy=y+if cinema{33.}else{43.};
        let pitch=(w*0.19).clamp(43.,62.);
        if btn(ui,x-2.*pitch,cy,ic::SHUFFLE,"Mezclar",if self.connect.ordered.is_some(){color}else{WHITE}){self.mix_queue();}
        if btn(ui,x-pitch,cy,ic::SKIP_BACK,"Anterior",WHITE){self.skip(-1);}
        if play_button(ui,pos2(x,cy),if cinema{37.}else{45.},!self.now.playing,color){self.toggle();}
        if btn(ui,x+pitch,cy,ic::SKIP_FORWARD,"Siguiente",WHITE){self.skip(1);}
        if btn(ui,x+pitch*2.,cy,if self.repeat==Repeat::One{ic::REPEAT_ONCE}else{ic::REPEAT},"Repetir",if self.repeat==Repeat::Off{WHITE}else{color}){
            self.repeat=self.repeat.next();self.engine.send(Command::Repeat(self.repeat));
        }
        let (ox,oy,vw)=if cinema{(ui.max_rect().right()-114.,y+13.,109.)}else{(x,y+92.,(w-88.).min(262.))};
        if btn(ui,ox-vw/2.-24.,oy,if self.muted{ic::SPEAKER_SLASH}else{ic::SPEAKER_HIGH},"Silenciar",white(193)){self.muted=!self.muted;self.adjust();}
        if let Some(v)=slider(ui,rect(ox-vw/2.,oy-11.,vw,22.),if self.muted{0.}else{self.db.volume()}){
            self.db.volumes[0]=v;self.muted=false;self.adjust();
        }
        if cinema&&btn(ui,ox+vw/2.+23.,oy,ic::HEART,"Favoritas",if self.db.likes.contains(&id){PINK}else{WHITE}){self.like(id);}
    }

    pub(in crate::view) fn orbit_lines(&mut self,ui:&mut Ui,id:Id,r:Rect,color:Color32,scene:Option<usize>){
        let cinema=scene.is_some();
        let Some(words)=self.cache.items.get(&id).map(|a|&a.words).filter(|w|!w.lines.is_empty()) else {
            if self.gallery.search.querying(){
                for (i,p) in [0.59,0.75,0.83,0.46].iter().enumerate(){motion::skeleton(ui,rect(r.left()+r.width()*(1.-p)/2.,r.center().y-75.+i as f32*46.,r.width()*p,16.),7);}
            }else{
                let t=&self.db.tracks[id];
                centered(ui,r.translate(vec2(0.,-22.)),if cinema{&t.title}else{"Letra no disponible"},if cinema{(r.width()*0.069).clamp(28.,86.)}else{23.},WHITE);
                centered(ui,r.translate(vec2(0.,28.)),if cinema{&t.artist}else{"Arrastra aquí un archivo LRC, SRT, VTT o TXT"},14.,white(172));
            }
            return;
        };
        let lines=&words.lines;
        let shift=self.db.extras.get(&id).map_or(0.,|e|e.sync_ms as f32/1000.);
        let t=self.now.pos+shift;
        let focus=if words.timed{
            lines.partition_point(|l|l.at<=t).saturating_sub(1)
        }else{
            let delta=if ui.rect_contains_pointer(r){ui.input(|i|i.raw_scroll_delta.y)}else{0.};
            if delta.abs()>0.01{self.gallery.scroll=self.gallery.scroll.saturating_add_signed(-delta.signum() as isize).min(lines.len()-1);}
            self.gallery.scroll.min(lines.len()-1)
        };
        let style=scene.unwrap_or(0);
        let align_center=if cinema{!matches!(style,3|7|10|13)}else{self.db.orbit_stage==1};
        let mut size=if cinema{(r.width()*if align_center{0.078}else{0.099}).min(r.height()*0.215).clamp(32.,104.)}else{(r.width()*0.053).clamp(22.,40.)};
        size*=self.db.player.font.clamp(0.8,1.3);
        let ink=if cinema&&matches!(style,5|8|12){color}else{WHITE};
        let strong=if ink==WHITE{color}else{WHITE};
        let make=|i:usize,sz:f32|{
            let distance=i.abs_diff(focus);
            let alpha=match distance{0=>255,1=>160,2=>112,3=>74,_=>43};
            line_layout(ui,&lines[i],t,sz,r.width()-14.,distance==0,align_center,if distance==0{ink}else{white(alpha)},strong,cinema&&matches!(style,1|5|9|13))
        };
        let pen=ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let paint=|g:Arc<egui::Galley>,y:f32|{
            let x=if align_center{r.center().x}else{r.left()+7.};
            pen.galley(pos2(x,y),g,WHITE);
        };
        if cinema {
            let length=lines[focus].words.chars().count().max(1) as f32;
            size=size.min((r.width()*r.height()/(length*0.91)).sqrt().max(18.));
            let mut g=make(focus,size);
            for _ in 0..6{
                if g.size().y<r.height()-12.{break}
                size*=0.86;g=make(focus,size);
            }
            let y=r.center().y-g.size().y/2.;
            let enter=if words.timed&&!self.db.reduce_motion{(1.-((t-lines[focus].at)/0.4).clamp(0.,1.)).powi(2)}else{0.};
            if style==11 {
                let mut echo=ui.painter().with_clip_rect(r);
                echo.set_opacity(0.12);
                echo.galley(pos2(r.center().x,y-0.76*size),g.clone(),WHITE);
                echo.galley(pos2(r.center().x,y+0.76*size),g.clone(),WHITE);
            }
            paint(g,y+enter*14.);
            return;
        }
        let gap=(size*0.85).max(14.);
        let start=focus.saturating_sub(6);
        let end=(focus+7).min(lines.len());
        let mut rows=vec![];
        for i in start..end {
            rows.push(make(i,size));
        }
        let f=focus-start;
        let mut top=r.center().y-rows[f].size().y/2.-rows[..f].iter().map(|g|g.size().y+gap).sum::<f32>();
        if words.timed&&f>0&&!self.db.reduce_motion{
            let u=((t-lines[focus].at)/0.42).clamp(0.,1.);
            top+=(1.-u*u*(3.-2.*u))*(gap+0.5*(rows[f-1].size().y+rows[f].size().y));
        }
        let mut regions=vec![];
        for (n,g) in rows.into_iter().enumerate(){
            let height=g.size().y;
            let b=rect(r.left(),top-gap*0.35,r.width(),height+gap*0.7).intersect(r);
            if b.is_positive(){
                let edge=(top-r.top()).min(r.bottom()-top-height);
                if self.db.interface=="studio" && n!=f && edge<10. {
                    if edge>0.{
                        let mut fade=pen.clone();
                        fade.set_opacity((edge/10.).clamp(0.,1.));
                        let x=if align_center{r.center().x}else{r.left()+7.};
                        fade.galley(pos2(x,top),g,WHITE);
                    }
                    top+=height+gap;
                    continue;
                }
                if ui.rect_contains_pointer(b)&&words.timed{block(ui,b,10,white(14));}
                paint(g,top);
                regions.push((n+start,b));
            }
            top+=height+gap;
        }
        for (i,b) in regions {
            if hit(ui,b,Sense::click()).clicked() {
                if words.timed{self.engine.send(Command::Seek((lines[i].at-shift).max(0.)));}
                else {self.gallery.scroll=i;}
            }
        }
    }

    fn orbit_cinema(&mut self,ui:&mut Ui,id:Id,r:Rect,img:Option<&TextureHandle>,color:Color32,name:&str,artist:&str,immersive:bool){
        let index=self.db.cinema_style as usize%SCENES.len();
        let w=r.width();
        let body=if immersive {r} else {r.shrink2(vec2(29.,0.)).with_min_y(74.).with_max_y(r.bottom()-89.)};
        let c=body.center();
        let d=body.height().min(w*0.54);
        let mut lines=body.shrink2(vec2(w*0.092,12.));
        let art=|b:Rect,opacity:u8,round:u8|{
            if let Some(t)=img{
                let source=t.size_vec2();
                let f=(b.width()/source.x).max(b.height()/source.y);
                let uv=Rect::from_center_size(pos2(0.5,0.5),b.size()/source/f);
                Image::new(t).uv(uv).corner_radius(round).tint(white(opacity)).paint_at(ui,b);
            }
        };
        match index {
            0=>art(Rect::from_center_size(c,Vec2::splat(d*0.93)),92,17),
            1=>art(Rect::from_center_size(c,vec2(d*0.59,d)),145,10),
            2=>{record(ui,Rect::from_center_size(c,Vec2::splat(d)),img,if self.db.reduce_motion||self.db.player.still{0.}else{self.now.pos*0.41},0.48,self.now.playing);block(ui,body,16,Color32::from_black_alpha(71));}
            3|7=>{
                let side=if index==3{1.}else{-1.};
                let art_width=(w*0.33).min(d*0.84);
                art(Rect::from_center_size(c+vec2(side*w*0.26,0.),vec2(art_width,if index==3{art_width}else{d*0.98})),225,13);
                lines=Rect::from_center_size(c-vec2(side*w*0.19,0.),vec2(w*0.435,d*0.89));
            }
            4=>block(ui,body,16,Color32::from_black_alpha(213)),
            5=>{art(body,53,18);lines=lines.shrink2(vec2(w*0.084,0.));}
            6=>art(Rect::from_center_size(c,vec2(body.width(),d*0.6)),107,5),
            8=>{for n in 0..5{prefs::rim(ui,body.shrink(n as f32*3.),18,color.gamma_multiply(0.45/(n+1) as f32));}}
            9=>{lines=lines.shrink2(vec2(w*0.119,0.));}
            10=>{art(body.with_max_y(c.y),165,14);lines=body.with_min_y(c.y+12.).shrink2(vec2(w*0.04,5.));}
            11=>{}
            12=>{let moon=Rect::from_center_size(c,Vec2::splat(d*0.75));art(moon,92,250);}
            _=>{art(body,76,5);lines=body.shrink2(vec2(48.,12.)).with_min_y(c.y-0.10*d);}
        }
        self.orbit_lines(ui,id,lines,color,Some(index));
        if immersive {return}
        let y=r.bottom()-45.;
        title(ui,27.,y-10.,name,15.,WHITE,w*0.25);
        title(ui,27.,y+11.,artist,13.,white(168),w*0.25);
        for (dir,icon) in [(-1,ic::CARET_LEFT),(1,ic::CARET_RIGHT)]{
            if btn(ui,c.x+dir as f32*122.,body.bottom()-1.,icon,"Cambiar composición",WHITE) {
                self.db.cinema_style=(index as i32+dir).rem_euclid(SCENES.len() as i32) as u8;
                self.changed();
            }
        }
        let pill=rect(c.x-103.,body.bottom()-15.,206.,28.);
        block(ui,pill,14,Color32::from_black_alpha(105));
        center(ui,pill.center(),&format!("{}     {:02} / {}",SCENES[index],index+1,SCENES.len()),13.,WHITE);
    }
}

#[test]
fn every_scene_has_a_label_and_wraps(){
    let names=SCENES.iter().collect::<std::collections::HashSet<_>>();
    assert_eq!(names.len(),14);
    assert_eq!((-1i32).rem_euclid(SCENES.len() as i32),13);
}
