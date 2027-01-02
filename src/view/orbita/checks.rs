use super::*;

fn example(n:usize)->ColorImage{
    // Original covers rendered only in tests. No media or production profile is needed.
    let (a,b)=COLORS[n%6];
    let a=Color32::from_rgb(a[0],a[1],a[2]);
    let b=Color32::from_rgb(b[0],b[1],b[2]);
    let side=if n==0 {768}else{256};
    let mut noise=123u32;
    let mut pixels=Vec::with_capacity(side*side);
    for y in 0..side {
        for x in 0..side {
            let u=x as f32/side as f32;
            let v=y as f32/side as f32;
            let k=n as f32;
            let sun=((u-0.52-0.24*k.sin()).powi(2)+(v-0.37).powi(2)).sqrt();
            let mut c=mix(a,b,(1.-v*1.4).max(0.).powi(2));
            c=mix(c,WHITE,0.62*(-sun*3.).exp());
            c=mix(c,mix(WHITE,a,v*0.45),((0.216-sun)*side as f32+0.5).clamp(0.,1.));
            for j in 0..6 {
                let f=j as f32;
                let horizon=0.51+0.07*f+0.085*(6.*u+f*0.6+k).cos()+0.033*(18.*u+k+f).sin()+0.009*(50.*u+f*0.5).sin();
                if v>horizon {
                    let shade=mix(b,BG,(0.15+0.14*f)+(v-horizon)*0.86);
                    c=mix(shade,a,(v-horizon).min(0.2)*1.75*(1.-f*0.18));
                }
            }
            noise=noise.wrapping_mul(1664525).wrapping_add(1013904223);
            let grain=(noise>>16) as f32/65536.;
            if v < 0.31 && grain>0.9991 {c=mix(c,WHITE,0.65);}
            pixels.push(mix(c,if grain>0.5{WHITE}else{BG},0.026*grain));
        }
    }
    ColorImage{size:[side,side],pixels}
}

fn example_app(ctx:&Context)->App{
    let mut a=App::new(ctx,None,vec![]);
    a.path=Some(std::env::temp_dir().join(format!("nextbox-preview-{}.json",std::process::id())));
    a.db.interface="orbita".into();
    a.db.reduce_motion=true;
    motion::reduced(ctx,true);
    a.db.nickname="Josua".into();
    a.page=Page::Online;
    a.online.started=true;
    let titles=["Luz de sal","Sierra azul","Mandarina","A la deriva","Media luna","Nubes bajas","Muelle","Enero","Amarillo","En la costa","Páramo","Cielo sur"];
    let artists=["Mar Abierto","Índigo","Río Norte","Bruma","Vera Sur","Piedra Clara"];
    for (i,name) in titles.into_iter().enumerate(){
        let img=example(i);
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
    a.queue=vec![0,1,2];
    a.db.likes.insert(0);
    a.db.liked_at.push(0);
    a
}

#[test]
fn mixing_prefers_history_and_keeps_unique_artists(){
    let ctx=Context::default();
    let mut a=example_app(&ctx);
    a.db.history=vec![4,10,1,4];
    let picks=seeds(&a);
    assert_eq!(picks.len(),6);
    assert_eq!(picks[0].artist,"Vera Sur");
    assert_eq!(picks[1].artist,"Índigo");
}

#[test]
fn render_windows(){
    let ctx=Context::default();
    let mut a=example_app(&ctx);
    let mut raster=raster::Raster::default();
    for (w,h) in [(1240usize,752usize),(850,545)]{
        for i in 0usize..=22 {
            a.db.look.theme=match i{20|22=>1,21=>2,_=>0};
            a.db.hide_panel=i<20;
            a.scene.settings=i==22;
            if i>=20{a.online.input.clear();a.db.accent_rgb=[95,226,215];apply_color(&ctx,a.db.accent_rgb);}
            a.desk.section=1;
            if i>=20 {a.online.portraits.insert("artist-0".into(),a.online.pics["demo-000000"].clone());}
            a.gallery.open=(i>0&&i<17)||i==19;
            a.db.orbit_stage=match i{2=>1,3..=16|19=>2,_=>0};
            a.db.cinema_style=if i==19 {1} else {i.saturating_sub(3) as u8};
            a.online.profile=None;
            a.online.feed=Feed::Home;
            if i==18 {
                a.online.feed=Feed::Search("Mar Abierto".into());
                a.online.input="Mar Abierto".into();
                a.online.portraits.insert("name:mar abierto".into(),a.online.pics["demo-000000"].clone());
            }
            if i==17 {
                a.online.feed=Feed::Artist("artist-0".into(),"Mar Abierto".into());
                a.online.pics.insert("portrait".into(),a.online.pics["demo-000000"].clone());
                a.online.profile=Some(catalog::Profile{name:"Mar Abierto".into(),image:"portrait".into(),channel:"artist-0".into(),monthly:"915 mil".into(),..Default::default()});
            }
            let mut buffer=vec![0u32;w*h];
            for pass in 0..2 {
                let time=ctx.input(|i|i.time)+if i==19 && pass==1 {3.2}else{0.025};
                let input=RawInput{time:Some(time),screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(w as f32,h as f32))),..Default::default()};
                let out=ctx.run(input,|ctx|{finish::apply(ctx,a.db.look);if a.gallery.open{a.player(ctx)}else{a.window(ctx)}});
                raster.paint(&mut buffer,w,&ctx,out);
            }
            assert!(buffer.iter().any(|&v|v>0xe0e0e0));
            assert_eq!(a.now.id,Some(0));
            assert_eq!(a.now.pos,25.6);
            assert_eq!(a.queue,[0,1,2]);
            if let Ok(folder)=std::env::var("NEXTBOX_SHOTS"){
                std::fs::create_dir_all(&folder).unwrap();
                let img=image::RgbImage::from_fn(w as u32,h as u32,|x,y|{
                    let [_,r,g,b]=buffer[y as usize*w+x as usize].to_be_bytes();
                    image::Rgb([r,g,b])
                });
                img.save(format!("{folder}/vista-{w}-{i:02}.png")).unwrap();
            }
        }
    }
}

#[test]
fn switch_tabs_sync_and_cycle_without_restarting() {
    let ctx = Context::default();
    let mut a = example_app(&ctx);
    a.gallery.open = true;
    let click = |a: &mut App, pos: Pos2| {
        for state in [None, Some(true), Some(false)] {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            if let Some(pressed) = state {
                events.push(egui::Event::PointerButton {
                    pos, pressed, button: PointerButton::Primary, modifiers: Modifiers::NONE,
                });
            }
            let input = RawInput {
                screen_rect: Some(rect(0., 0., 850., 545.)), events, ..Default::default()
            };
            let _ = ctx.run(input, |ctx| a.player(ctx));
        }
    };
    click(&mut a, pos2(385., 34.));
    assert_eq!(a.db.orbit_stage, 1);
    click(&mut a, pos2(682., 508.));
    assert_eq!(a.db.extras[&0].sync_ms, 100);
    click(&mut a, pos2(618., 508.));
    assert_eq!(a.db.extras[&0].sync_ms, 0);
    click(&mut a, pos2(465., 34.));
    assert_eq!(a.db.orbit_stage, 2);
    click(&mut a, pos2(303., 455.));
    assert_eq!(a.db.cinema_style, 13);
    click(&mut a, pos2(547., 455.));
    assert_eq!(a.db.cinema_style, 0);
    click(&mut a, pos2(305., 34.));
    assert_eq!(a.db.orbit_stage, 0);
    assert_eq!(a.now.id, Some(0));
    assert_eq!(a.now.pos, 25.6);
    assert!(a.now.playing);
    assert_eq!(a.queue, [0, 1, 2]);
}
