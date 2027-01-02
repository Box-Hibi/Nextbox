// Studio is an alternative shell. Navigation, transfers and playback stay in App.
use super::*;
mod home;
mod player;
#[cfg(test)]
mod checks;

const PAPER:Color32=Color32::from_rgb(249,247,244);
const MUTED:Color32=Color32::from_rgb(165,166,173);
const LINE:Color32=Color32::from_gray(43);
const BLACK:Color32=Color32::from_rgb(15,15,17);
pub(super) const CORAL:[u8;3]=[255,107,69];

#[derive(Default)]
pub(super) struct Studio{
    banner:Option<TextureHandle>,
    sleeves:Option<TextureHandle>,
    start:usize,
    mixes:usize,
    pub(super) side:bool,
    tab:usize,
}

pub(super) fn is_studio(app:&App)->bool {app.db.interface=="studio"}

pub(super) fn brand(ui:&Ui,left:f32,small:bool){
    let mid=if small {left/2.}else{35.};
    for (i,h) in [10.,20.,29.,16.,23.].iter().enumerate(){
        let x=mid+(i as f32-2.)*5.5;
        ui.painter().rect_filled(rect(x-2.,31.-h/2.,4.,*h),2,accent());
    }
    if !small{title(ui,57.,30.,"Nextbox",22.,PAPER,left-61.);}
}
pub(super) fn avatar(app:&mut App,ui:&mut Ui,x:f32){
    let face=Rect::from_center_size(pos2(x,30.),Vec2::splat(32.));
    let res=hit(ui,face,Sense::click()).on_hover_text("Perfil de Discord");
    if let Some(tex)=app.presence.avatar.as_ref(){
        Image::new(tex).corner_radius(16).paint_at(ui,face);
    }else{
        ui.painter().circle_filled(face.center(),16.,Color32::from_rgb(54,46,45));
        let c=app.db.nickname.trim().chars().next().unwrap_or('N').to_uppercase().to_string();
        title_center(ui,face.center(),&c,14.,Color32::from_rgb(255,189,162));
    }
    if res.clicked(){app.scene.settings=true;app.desk.section=6;}
}

fn title_center(ui:&Ui,p:Pos2,s:&str,size:f32,c:Color32){
    ui.painter().text(p,Align2::CENTER_CENTER,s,FontId::new(size,FontFamily::Name("heading".into())),c);
}
fn caption(ui:&Ui,p:Pos2,s:&str){
    ui.painter().text(p,Align2::LEFT_CENTER,s,FontId::new(11.,FontFamily::Name("heading".into())),MUTED);
}

pub(super) fn shell(app:&mut App,ui:&mut Ui,screen:Rect){
    let w=screen.width();
    let y=screen.bottom()-86.;
    let left=if app.db.compact {72.}else{(w*0.166).clamp(194.,242.)};
    let right=if app.desk.studio_ui.side && app.now.id.is_some() && w>=1080.{
        (w*0.235*app.db.look.pane as f32/100.).clamp(265.,(w-left-544.).min(420.))
    }else{0.};
    let body=rect(left,62.,w-left-right,y-62.);
    let home=app.page==Page::Online && app.online.feed==Feed::Home && !app.desk.all;
    app.desk.thumbs.clear();
    let bg=if finish::oled(){Color32::BLACK}else{BLACK};
    ui.painter().rect_filled(screen,0,bg);
    if finish::liquid(){orbita::backdrop(app,ui,screen);}
    let rail=rect(0.,0.,left,y);
    block(ui,rail,0,if finish::oled(){Color32::BLACK}else{Color32::from_rgb(21,21,24)});
    ui.painter().vline(left,0.0..=y,Stroke::new(1_f32,LINE));
    app.header(ui,w-right,left);
    sidebar(app,ui,rail);
    let mut body_ui=panel(ui,body);
    if home {
        home::show(app,&mut body_ui,body);
    }else{
        let inset=vec2(if body.width()>700.{21.}else{12.},10.);
        interfaces::classic(app,&mut body_ui,body.shrink2(inset));
    }
    if right>0.{
        player::details(app,ui,rect(w-right,0.,right,y));
    }
    if app.now.live.is_some(){app.transport(ui,w,y);}else{player::dock(app,ui,w,y);}
}

fn sidebar(app:&mut App,ui:&mut Ui,r:Rect){
    let small=r.width()<160.;
    let x=12.;
    let w=r.width()-24.;
    let end=x+w;
    let bottom=r.bottom()-47.;
    let mut pane=panel(ui,rect(0.,62.,r.width(),bottom-62.));
    ScrollArea::vertical().id_salt("studio-nav").auto_shrink([false,false]).drag_to_scroll(false)
        .show(&mut pane,|ui|{
        let start=ui.cursor().top();
        let mut y=start+9.;
        let step=(if r.height()<580.{30.}else{33.})+app.db.look.gap()*0.7;
        for (i,(label,icon,page)) in [
            ("Inicio",ic::HOUSE,Page::Online),
            ("Explorar",ic::COMPASS,Page::Online),
            ("Radio",ic::BROADCAST,Page::Online),
            ("Favoritas",ic::HEART,Page::Likes),
            ("Artistas",ic::MICROPHONE_STAGE,Page::Artists),
            ("Historial",ic::CLOCK_COUNTER_CLOCKWISE,Page::History),
            ("Descargas",ic::DOWNLOAD_SIMPLE,Page::Downloads),
            ("Archivos locales",ic::MUSIC_NOTES,Page::Library)
        ].into_iter().enumerate(){
            if i==3{
                y+=17.;
                if small{ui.painter().hline(x..=end,y-7.,Stroke::new(1_f32,LINE));}
                else{caption(ui,pos2(x+12.,y+8.),"TU BIBLIOTECA");y+=27.;}
            }
            let row=rect(x,y,w,step-3.);
            let res=hit(ui,row,Sense::click());
            let active=app.page==page && match i{
                0=>app.online.feed==Feed::Home && !app.desk.all,
                1=>matches!(&app.online.feed,Feed::Charts(_)) || app.desk.all,
                2=>app.desk.radio.open,
                _=>true
            };
            if active||res.hovered(){
                block(ui,row,9,if active{accent().gamma_multiply(0.135)}else{glass::white(16)});
            }
            let color=if active {accent()}else if res.hovered(){PAPER}else{Color32::from_gray(195)};
            let p=pos2(x+24.,row.center().y);
            if active{glyph(ui,p,icon,19.,color)}else{center(ui,p,icon,19.,color)}
            if !small{
                if active{title(ui,x+47.,p.y,label,15.,color,w-50.);}
                else{text(ui,x+47.,p.y,label,15.,color);}
            }
            if res.on_hover_text(label).clicked(){
                match i{
                    0=>app.feed(Feed::Home),
                    1=>app.feed(Feed::Charts(app.db.region.clone())),
                    2=>app.desk.radio.open=true,
                    _=>app.go(page),
                }
            }
            y+=step;
        }
        y+=13.;
        if !small{caption(ui,pos2(x+12.,y+13.),"PLAYLISTS");}
        if btn(ui,if small{x+24.}else{end-53.},y+13.,ic::LINK,"Importar playlist",MUTED){
            app.desk.importer.open=true;app.desk.filter.clear();
        }
        if small{y+=35.;}
        if btn(ui,if small{x+24.}else{end-17.},y+13.,ic::PLUS,"Crear playlist",PAPER){
            app.new_list=Some(String::new());
        }
        y+=35.;
        if app.db.lists.is_empty() && !small{
            let row=rect(x+5.,y,w-10.,39.);
            let add=hit(ui,row,Sense::click());
            if add.hovered(){block(ui,row,8,glass::white(14));}
            prefs::rim(ui,row,8,glass::white(29));
            center(ui,row.center(),"Crear playlist",14.,MUTED);
            if add.clicked(){app.new_list=Some(String::new());}
            y+=47.;
        }else{
            y=app.list_links(ui,x+4.,w-8.,y,small,true);
        }
        ui.allocate_space(vec2(w,(y-start+10.).max(1.)));
    });
    ui.painter().hline(x..=end,bottom,Stroke::new(1_f32,LINE));
    let row=rect(x,bottom+4.,w,39.);
    let res=hit(ui,row,Sense::click());
    let color=if res.hovered(){WHITE}else{MUTED};
    center(ui,pos2(x+24.,row.center().y),if small{ic::CARET_RIGHT}else{ic::CARET_LEFT},17.,color);
    if !small{text(ui,x+47.,row.center().y,"Contraer",13.,color);}
    if res.on_hover_text("Cambiar ancho del menú").clicked(){app.db.compact=!small;app.changed();}
}

pub(crate) fn migrate(db:&mut Library){
    if db.studio_seen {return}
    db.studio_seen=true;
    db.orbit_seen=true;
    db.interface="studio".into();
    if db.accent_rgb==[183,169,255] {db.accent_rgb=CORAL;}
    db.orbit_stage=0;
    db.mode=gallery::Mode::Normal;
}

// Keep the same table, selection and drag/drop logic for every playlist.
pub(super) fn collection_header(app:&mut App,ui:&mut Ui,r:Rect,name:&str){
    let (label,cover)=match app.page{
        Page::Likes=>("TU SELECCIÓN",6),
        Page::Library=>("EN ESTE EQUIPO",2),
        Page::History=>("ÚLTIMAS ESCUCHAS",3),
        Page::Downloads=>("SIN CONEXIÓN",5),
        _=>("PLAYLIST",8),
    };
    block(ui,r,17,Color32::from_rgb(28,28,32));
    if let Page::List(i)=app.page{
        if let Some(img)=app.playlist_pic(ui,i,1,false){
            let aspect=r.aspect_ratio()/img.aspect_ratio();
            let uv=Rect::from_center_size(pos2(0.5,0.5),vec2(aspect.min(1.),aspect.recip().min(1.)));
            Image::new(&img).uv(uv).corner_radius(17).paint_at(ui,r);
            ui.painter().rect_filled(r,17,Color32::from_black_alpha(155));
        }
        if hit(ui,r,Sense::click()).on_hover_text("Editar playlist").clicked(){
            app.desk.rename=Some(i);
            app.new_list=Some(name.to_owned());
        }
    }
    prefs::rim(ui,r,17,glass::white(21));
    let art=rect(r.left()+16.,r.top()+16.,r.height()-32.,r.height()-32.);
    if matches!(app.page,Page::List(_)){
        app.emblem(ui,app.page,art);
    }else{
        home::atlas(app,ui,art,cover);
    }
    let x=art.right()+24.;
    let y=r.center().y;
    let w=r.right()-x-18.;
    let h=art.height();
    caption(ui,pos2(x,y-h*0.35),label);
    title(ui,x,y-2.,name,(h*0.36).min(w/8.).clamp(25.,51.),PAPER,w);
    let user=app.db.nickname.trim();
    let count=quantity(app.visible.len());
    let info=if user.is_empty(){count}else{format!("{user}   ·   {count}")};
    title(ui,x,y+h*0.35,&info,13.,Color32::from_gray(206),w);
}
