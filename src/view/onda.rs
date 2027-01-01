use super::*;

pub(super) const MINT: Color32 = Color32::from_rgb(191, 248, 200);

// One static mesh in the visible banner. No animation timer or extra textures.
fn wave(ui: &Ui, hero: Rect) {
    glass::field(ui,hero,[Color32::from_rgb(49,110,79),Color32::from_rgb(13,50,48)],2.1,true);
    let p=ui.painter().with_clip_rect(hero);
    let mut dots=Mesh::default();
    let size=hero.height();
    let center=hero.center()+vec2(hero.width()*0.195,0.);
    for i in 0..76 {
        let a=i as f32*std::f32::consts::TAU/76.;
        let (sin,cos)=a.sin_cos();
        for j in 0..32 {
            let t=j as f32/31.;
            let radius=0.4+0.78*t;
            let x=cos*radius;
            let y=sin*(radius*0.42)+0.12*(x*3.+t*4.2).sin()-0.27*x;
            let pos=center+size*vec2(x,y);
            let weight=(std::f32::consts::PI*t).sin()*(0.63+0.37*(a*2.-3.*t).cos());
            let d=size*(0.004+0.014*weight);
            dots.add_colored_rect(Rect::from_center_size(pos,Vec2::splat(d)),MINT.gamma_multiply(weight*0.92));
        }
    }
    p.add(Shape::mesh(dots));
}
impl App {
    pub(super) fn onda_home(&mut self,ui:&mut Ui,r:Rect) {
        let mut pane=panel(ui,r);
        let mut action=None;
        let mut radio=None;
        let mut refresh=false;
        let mut more=false;
        let count=self.online.songs.len();
        let w=r.width()-58.;
        let x=r.left()+25.;
        let compact=r.height()<500.;
        let target=if compact {139.}else{163.};
        let cols=((w/target).round() as usize).clamp(4,9);
        let gap=16.;
        let pitch=(w+gap)/cols as f32;
        let side=pitch-gap;
        let mut seeds=Vec::new();
        for (i,s) in self.online.songs.iter().enumerate() {
            if !seeds.iter().any(|&k:&usize|self.online.songs[k].artist==s.artist) {seeds.push(i);}
            if seeds.len()==cols {break;}
        }
        ScrollArea::vertical().auto_shrink([false,true]).id_salt("onda-home").drag_to_scroll(false).show(&mut pane,|ui|{
            let start=ui.cursor().top();
            let h=if compact {(r.height()*0.39).clamp(148.,194.)}else{(w*0.235).clamp(196.,310.)};
            let hero=rect(r.left(),start,r.width()-8.,h);
            if ui.is_rect_visible(hero) {
                wave(ui,hero);
                title(ui,x+10.,start+h*0.23,"Mi",h*0.214,WHITE,w*0.45);
                title(ui,x+8.,start+h*0.48,"Onda",h*0.32,MINT,w*0.48);
                let play=rect(x+10.,start+h*0.79-19.,141.,38.);
                let res=hit(ui,play,Sense::click());
                block(ui,play,19,if res.hovered(){WHITE}else{MINT});
                glyph(ui,play.center()-vec2(47.,0.),ic::PLAY,17.,BG);
                title(ui,play.left()+42.,play.center().y,"Reproducir",15.,BG,97.);
                if res.clicked(){action=Some((0,Action::Play));}
                if btn(ui,play.right()+28.,play.center().y,ic::SHUFFLE,"Empezar con otra canción",WHITE){
                    action=Some((fastrand::usize(..count),Action::Play));
                }
            }
            let mut y=hero.bottom()+if compact{26.}else{36.};
            title(ui,x,y,"Tus mezclas",22.,WHITE,w-208.);
            if button(ui,rect(x+w-198.,y-16.,152.,33.),ic::CHART_LINE_UP,&format!("Top {}",catalog::region_name(&self.db.region)),false) {
                radio=Some(Feed::Charts(self.db.region.clone()));
            }
            if self.online.loading {
                motion::skeleton(ui,rect(x+w-25.,y-7.,18.,14.),5);
            }else{
                refresh=btn(ui,x+w-16.,y,ic::ARROW_CLOCKWISE,"Actualizar recomendaciones",DIM);
            }
            y+=if compact{24.}else{27.};
            for (slot,&i) in seeds.iter().enumerate() {
                let song=&self.online.songs[i];
                let left=x+slot as f32*pitch;
                let tile=rect(left,y,side,side);
                let card=tile.with_max_y(tile.bottom()+50.);
                if !ui.is_rect_visible(card) {continue;}
                let res=hit(ui,card,Sense::click());
                picture(ui,tile,self.online.pics.get(&song.id),8);
                let tint=[MINT,Color32::from_rgb(178,154,255),Color32::from_rgb(246,153,149),Color32::from_rgb(144,201,255),Color32::from_rgb(249,201,111),Color32::from_rgb(255,161,213)][slot%6];
                block(ui,tile,8,tint.gamma_multiply(0.24));
                block(ui,tile,8,Color32::from_black_alpha(if res.hovered(){26}else{84}));
                let mut mesh=Mesh::default();
                for j in 0..22 {
                    for k in 0..9 {
                        let d=(9-k) as f32/9.*side/43.;
                        let p=tile.left_top()+vec2((j as f32+0.5)*side/22.,6.+k as f32*side/23.);
                        mesh.add_colored_rect(Rect::from_center_size(p,Vec2::splat(d)),tint);
                    }
                }
                ui.painter().add(Shape::mesh(mesh));
                title(ui,left+11.,tile.bottom()-side*0.16,&format!("MIX {:02}",slot+1),side*0.168,WHITE,side-14.);
                title(ui,left,tile.bottom()+16.,&song.artist,15.,WHITE,side);
                title(ui,left,tile.bottom()+35.,&song.name,13.,DIM,side);
                if res.on_hover_text(format!("Abrir radio de {}",song.artist)).clicked(){radio=Some(Feed::Radio(song.id.clone(),song.artist.clone()));}
            }
            y+=side+79.;
            title(ui,x,y,"Para escuchar ahora",22.,WHITE,w-120.);
            let link=rect(x+w-96.,y-17.,96.,34.);
            let res=hit(ui,link,Sense::click());
            center(ui,link.center(),"Ver todo",14.,if res.hovered(){WHITE}else{MINT});
            more=res.clicked();
            y+=23.;
            let n=if w>=1020.{3}else{2};
            let width=w/n as f32;
            let total=count.min(n*6);
            for i in 0..total {
                let row=rect(x+(i%n) as f32*width,y+(i/n) as f32*57.,width-7.,54.);
                if ui.is_rect_visible(row) {
                    action=action.or(self.song_line(ui,row,i));
                }
            }
            ui.allocate_space(vec2(w,y-start+total.div_ceil(n) as f32*57.+20.));
        });
        if let Some(feed)=radio {self.feed(feed)}
        else if refresh {self.online.request(Feed::Home);}
        else if more {let here=self.location(); self.desk.back.push(here); self.desk.forward.clear();self.desk.all=true;}
        else if let Some((i,a))=action {self.song_action(i,a)}
    }
}
