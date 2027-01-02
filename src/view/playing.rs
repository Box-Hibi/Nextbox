use super::*;

impl App {
    pub(super) fn now_panel(&mut self, parent:&mut Ui, area:Rect, id:Id){
        let mut body=panel(parent,area);
        let artist=self.db.tracks[id].artist.clone();
        let remote=self.db.remote.get(&id).cloned();
        let source=remote.as_ref().map(|s|s.channel.clone()).unwrap_or_default();
        let busy=!cfg!(test) && self.desk.card.load(parent.ctx(),&source,&artist,self.online.profile.as_ref());
        let key=self.desk.card.info.as_ref().map(|p|p.channel.clone()).filter(|k|!k.is_empty()).unwrap_or(source);
        let face=if cfg!(test){key.clone()}else{self.online.request_face(&key,&artist)};
        ScrollArea::vertical().id_salt(("now-playing",id)).auto_shrink([false,false])
            .drag_to_scroll(false).show(&mut body,|ui|{
            let gap=self.db.look.gap();
            let w=ui.available_width();
            let x=ui.cursor().left();
            let end=x+w;
            ui.spacing_mut().item_spacing.y=0.;
            let art=band(ui,w);
            self.cover(ui,art,id);
            if hit(ui,art,Sense::click()).on_hover_text("Ampliar reproductor").clicked(){self.gallery.open=true;}
            let info=band(ui,82.);
            let y=info.top()+33.;
            title(ui,x,y,&self.db.tracks[id].title,21.,WHITE,w-76.);
            self.save_button(ui,pos2(end-14.,y),id);
            if let Some(s)=&remote {
                if catalog::valid_id(&s.id) && btn(ui,end-49.,y,ic::LINK,"Compartir · copiar enlace",DIM){
                    ui.ctx().copy_text(format!("https://music.youtube.com/watch?v={}",s.id));
                    self.note("Enlace copiado");
                }
            }
            let link=hit(ui,rect(x,y+13.,w-8.,25.),Sense::click()).on_hover_text("Ver artista");
            title(ui,x,y+25.,&artist,14.,if link.hovered(){accent()}else{DIM},w-8.);
            if link.clicked(){self.open_artist(id);return}
            if self.now.loading{motion::skeleton(ui,info.with_min_y(info.bottom()-3.),2);}
            let actions=band(ui,31.);
            if chip(ui,actions.with_max_x(actions.center().x-3.),"Letra",false){
                if matches!(self.db.interface.as_str(),"orbita"|"studio"){self.db.orbit_stage=0;}
                self.custom_mode(gallery::Mode::Lyrics);
                self.gallery.open=true;
            }
            if chip(ui,actions.with_min_x(actions.center().x+3.),"Video",false){
                self.custom_mode(gallery::Mode::Video);
                self.gallery.open=true;
            }
            ui.add_space(gap);
            let words=band(ui,138.);
            if ui.is_rect_visible(words){self.preview_lines(ui,words,id,false);}
            ui.add_space(gap*2.);
            ui.strong("Acerca del artista");
            ui.add_space(gap);
            if let Some(tex)=self.online.portraits.get(&face){
                let photo=band(ui,w*0.65);
                let aspect=tex.size_vec2().x/tex.size_vec2().y;
                let scale=aspect*photo.height()/photo.width();
                let uv=Rect::from_center_size(pos2(0.5,0.5),vec2((1./scale).min(1.),scale.min(1.)));
                Image::new(tex).uv(uv).corner_radius(12).paint_at(ui,photo);
            }
            let row=band(ui,47.);
            let display=if self.desk.card.info.as_ref().is_some_and(|p|p.verified){format!("{artist}  ✓")}else{artist.clone()};
            title(ui,x,row.center().y,&display,16.,WHITE,w-100.);
            let followed=self.db.follows.iter().any(|(k,n)|if key.is_empty()||k.is_empty(){n.eq_ignore_ascii_case(&artist)}else{*k==key});
            if !artist.is_empty() && chip(ui,rect(end-94.,row.center().y-14.,94.,28.),if followed{"Siguiendo"}else{"+ Seguir"},followed){
                self.follow(key.clone(),artist.clone());
            }
            if busy{
                let sk=band(ui,12.);
                motion::skeleton(ui,sk,5);
            }else if let Some(p)=&self.desk.card.info{
                let n=explore::counter(&p.monthly);
                if !n.is_empty(){ui.colored_label(accent(),format!("{n} oyentes mensuales"));}
                if !p.bio.is_empty(){
                    ui.add_space(gap);
                    let mut text=p.bio.chars().take(164).collect::<String>();
                    if text.len()<p.bio.len(){text.push('…');}
                    ui.label(RichText::new(text).color(DIM));
                }
            }else if !artist.is_empty() && ui.small_button("Reintentar perfil").clicked(){
                self.desk.card=Default::default();
            }
            ui.add_space(gap);
            if ui.button("Ver perfil y discografía").clicked(){self.open_artist(id);}
            ui.add_space(gap);
            ui.collapsing("Créditos",|ui|{
                ui.label(format!("Artista · {artist}"));
                let album=&self.db.tracks[id].album;
                if !album.is_empty(){ui.label(format!("Álbum · {album}"));}
            });
            ui.add_space(gap);
            let row=band(ui,35.);
            title(ui,x,row.center().y,"A continuación",16.,WHITE,w-40.);
            if btn(ui,end-16.,row.center().y,ic::QUEUE,"Abrir cola",DIM){self.show_queue();}
            let at=if self.queue.get(self.now.index)==Some(&id){self.now.index+1}
                else{self.queue.iter().position(|&i|i==id).map_or(self.queue.len(),|i|i+1)};
            if at>=self.queue.len(){ui.weak("Fin de la lista");}
            for j in at..self.queue.len().min(at+3) {
                let next=self.queue[j];
                let row=band(ui,46.+gap);
                if !ui.is_rect_visible(row){continue}
                let y=row.center().y;
                let res=hit(ui,row.with_max_x(end-36.),Sense::click());
                if res.hovered(){block(ui,row,10,glass::white(22));}
                self.cover(ui,rect(x+3.,y-20.,40.,40.),next);
                let track=&self.db.tracks[next];
                title(ui,x+51.,y-9.,&track.title,14.,WHITE,w-88.);
                title(ui,x+51.,y+10.,&track.artist,12.,DIM,w-88.);
                if res.clicked(){self.engine.send(Command::Jump(j));}
                if let Some(a)=dots(ui,pos2(end-15.,y),self.db.remote.contains_key(&next),self.db.likes.contains(&next)){
                    if a==Action::Play{self.engine.send(Command::Jump(j))}else{self.perform(next,a)}
                    return;
                }
            }
            if let Some(song)=remote{
                ui.add_space(gap);
                if ui.button("Música similar").clicked(){self.feed(Feed::Radio(song.id,artist.clone()));}
            }
            let mut navigate=None;
            if let Some(profile)=&self.desk.card.info{
                for (channel,name) in profile.related.iter().take(4){
                    ui.add_space(gap);
                    if ui.link(name).clicked(){navigate=Some(Feed::Artist(channel.clone(),name.clone()));}
                }
            }
            if let Some(feed)=navigate{self.feed(feed);}
            ui.add_space(gap);
        });
    }
}
