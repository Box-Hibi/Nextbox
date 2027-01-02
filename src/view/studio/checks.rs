use super::*;

fn example_app(ctx:&Context)->App{
    let mut a=App::new(ctx,None,vec![]);
    a.path=Some(std::env::temp_dir().join(format!("nextbox-studio-{}.json",std::process::id())));
    migrate(&mut a.db);
    apply_color(ctx,a.db.accent_rgb);
    a.db.reduce_motion=true;
    motion::reduced(ctx,true);
    a.db.nickname="Josua".into();
    a.page=Page::Online;
    a.online.started=true;
    let titles=["Azul de noche","Vértigo","Dunas","Jardín de luz","Blue Note","Marea","Fuego lento","Costa Sur","Satélites","Domingo","Huellas","Cielo abierto"];
    let artists=["Mar Abierto","Leo Santoro","Río Norte","Bruma","Vera Sur","Índigo"];
    let atlas=image::load_from_memory(include_bytes!("../../../assets/collections.jpg")).unwrap().into_rgb8();
    for (i,name) in titles.into_iter().enumerate(){
        let patch=image::imageops::crop_imm(&atlas,(i%4) as u32*362+2,(i/4) as u32*362+2,358,358).to_image();
        let img=ColorImage::from_rgb([358,358],patch.as_raw());
        let texture=ctx.load_texture(format!("demo{i}"),img.clone(),TextureOptions::LINEAR);
        let artist=artists[i%6].to_owned();
        let key=format!("demo-{i:06}");
        a.online.pics.insert(key.clone(),texture.clone());
        let palette=media::palette(&img);
        a.online.colors.insert(key.clone(),palette);
        a.online.songs.push(catalog::Song{id:key,name:name.into(),artist:artist.clone(),channel:format!("artist-{}",i%6),art:String::new()});
        a.db.tracks.push(Track{title:name.into(),artist,album:"Altamar".into(),seconds:205,path:PathBuf::new()});
        a.db.remote.insert(i,a.online.songs[i].clone());
        if i==0{
            a.cache.haze.insert(i,media::haze(&img));
            a.cache.items.insert(i,media::Art{
                #[cfg(windows)] shell:None,texture:Some(texture),palette,clip:None,
                words:media::lyrics("[00:02]Cuando el día baja\n[00:09]las calles cambian de color\n[00:16]se apaga la ciudad\n[00:23]<00:23>La <00:24>marea <00:25>guarda <00:26>tu <00:27>voz\n[00:31]y la ventana sigue abierta\n[00:39]sobre la arena del sur\n[00:45]bajo el cielo de enero")
            });
        }
    }
    a.now=Status{id:Some(0),duration:205.,pos:25.6,playing:true,..Default::default()};
    a.queue=(0..9).collect();
    a.db.history=vec![0,1,2,3,4,5];
    for (i,name) in ["Noches de verano","Kilómetro cero","En calma"].into_iter().enumerate(){
        let n=a.db.add_list(name).unwrap();
        a.db.lists[n].ids=vec![i+6,i+7,i+8];
    }
    a.db.likes.insert(0);
    a.db.liked_at.push(0);
    a
}

#[test]
fn keeps_user_choices_and_history(){
    let ctx=Context::default();
    let mut a=example_app(&ctx);
    assert!(is_studio(&a));
    a.db.interface="nextbox".into();
    migrate(&mut a.db);
    assert_eq!(a.db.interface,"nextbox");
    let ids=home::daily(&a,0);
    assert!(ids.contains(&0));
    assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(),ids.len());
    assert_eq!(a.db.history,[0,1,2,3,4,5]);
    assert_eq!(a.db.lists.len(),3);
}

#[test]
fn render_studio(){
    let ctx=Context::default();
    let mut a=example_app(&ctx);
    let mut raster=raster::Raster::default();
    for (w,h) in [(1440usize,900usize),(850,545)]{
        for name in ["home","now","queue","lyrics","player","history","settings"] {
            a.desk.studio_ui.side=matches!(name,"now"|"queue"|"lyrics");
            a.desk.studio_ui.tab=match name{"queue"=>1,"lyrics"=>2,_=>0};
            a.set_page(if name=="history"{Page::History}else{Page::Online});
            a.scene.settings=name=="settings";
            a.desk.section=1;
            a.gallery.open=name=="player";
            a.online.portraits.insert("artist-0".into(),a.online.pics["demo-000009"].clone());
            let mut buffer=vec![0u32;w*h];
            for _ in 0..3 {
                let time=ctx.input(|i|i.time)+0.05;
                let input=RawInput{time:Some(time),screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(w as f32,h as f32))),..Default::default()};
                let out=ctx.run(input,|ctx|{finish::apply(ctx,a.db.look);if a.gallery.open{a.player(ctx)}else{a.window(ctx)}});
                raster.paint(&mut buffer,w,&ctx,out);
            }
            assert!(buffer.iter().any(|&v|v>0xe0e0e0));
            assert_eq!(a.now.id,Some(0));
            assert_eq!(a.now.pos,25.6);
            assert_eq!(a.queue,(0..9).collect::<Vec<_>>());
            if let Ok(folder)=std::env::var("NEXTBOX_SHOTS"){
                std::fs::create_dir_all(&folder).unwrap();
                let img=image::RgbImage::from_fn(w as u32,h as u32,|x,y|{
                    let [_,r,g,b]=buffer[y as usize*w+x as usize].to_be_bytes();
                    image::Rgb([r,g,b])
                });
                img.save(format!("{folder}/studio-{w}-{name}.png")).unwrap();
            }
        }
    }
}

#[test]
fn player_and_panel_preserve_playback(){
    let ctx=Context::default();
    let mut a=example_app(&ctx);
    let click=|a:&mut App,x:f32,y:f32|{
        let pos=pos2(x,y);
        for state in [None, None, Some(true), Some(false)]{
            let mut events=vec![egui::Event::PointerMoved(pos)];
            if let Some(pressed)=state{
                events.push(egui::Event::PointerButton{pos,pressed,button:PointerButton::Primary,modifiers:Modifiers::NONE});
            }
            let input=RawInput{screen_rect:Some(rect(0.,0.,1440.,900.)),events,..Default::default()};
            let _=ctx.run(input,|ctx|{
                if a.gallery.open{a.player(ctx)}else{a.window(ctx)}
            });
        }
    };
    click(&mut a,1233.,857.);
    assert!(a.desk.studio_ui.side);
    assert_eq!(a.desk.studio_ui.tab,1);
    click(&mut a,1270.,857.);
    assert!(a.desk.studio_ui.side);
    assert_eq!(a.desk.studio_ui.tab,2);
    click(&mut a,1270.,857.);
    assert!(!a.desk.studio_ui.side);
    click(&mut a,48.,857.);
    assert!(a.gallery.open);
    click(&mut a,36.,34.);
    assert!(!a.gallery.open);
    assert_eq!(a.now.id,Some(0));
    assert_eq!(a.now.pos,25.6);
    assert!(a.now.playing);
    assert_eq!(a.queue,(0..9).collect::<Vec<_>>());
}
