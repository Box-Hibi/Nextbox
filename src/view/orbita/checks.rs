use super::*;

fn example(n:usize)->ColorImage{
    // Original covers rendered only in tests. No media or production profile is needed.
    let [(a,b)]=[COLORS[n%6]];
    let a=Color32::from_rgb(a[0],a[1],a[2]);
    let b=Color32::from_rgb(b[0],b[1],b[2]);
    let mut pixels=Vec::with_capacity(256*256);
    for y in 0..256 {
        for x in 0..256 {
            let u=x as f32/256.;
            let v=y as f32/256.;
            let k=n as f32;
            let sun=((u-0.52-0.24*k.sin()).powi(2)+(v-0.37).powi(2)).sqrt();
            let mut c=mix(a,b,(1.-v)*0.95);
            if sun<0.216 {c=mix(WHITE,a,v*0.85);}
            for j in 0..6 {
                let f=j as f32;
                let horizon=0.51+0.07*f+0.085*(6.*u+f*0.6+k).cos()+0.033*(18.*u+k+f).sin()+0.009*(50.*u+f*0.5).sin();
                if v>horizon {c=mix(b,BG,(0.24+0.12*f)+(v-horizon)*0.4);}
            }
            let grain=((x*719+y*133+x*y*73)%37) as f32/37.;
            pixels.push(mix(c,if grain>0.5{WHITE}else{BG},0.052*grain));
        }
    }
    ColorImage{size:[256,256],pixels}
}

fn example_app(ctx:&Context)->App{
    let mut a=App::new(ctx,None,vec![]);
    a.path=Some(std::env::temp_dir().join(format!("nextbox-preview-{}.json",std::process::id())));
    a.db.interface="orbita".into();
    a.db.reduce_motion=true;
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
        for i in 0usize..=17 {
            a.gallery.open=i>0&&i<17;
            a.db.orbit_stage=match i{2=>1,3..=16=>2,_=>0};
            a.db.cinema_style=i.saturating_sub(3) as u8;
            a.online.profile=None;
            a.online.feed=Feed::Home;
            if i==17 {
                a.online.feed=Feed::Artist("artist-0".into(),"Mar Abierto".into());
                a.online.pics.insert("portrait".into(),a.online.pics["demo-000000"].clone());
                a.online.profile=Some(catalog::Profile{name:"Mar Abierto".into(),image:"portrait".into(),channel:"artist-0".into(),monthly:"915 mil".into(),..Default::default()});
            }
            let mut buffer=vec![0u32;w*h];
            for _ in 0..2 {
                let input=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(w as f32,h as f32))),..Default::default()};
                let out=ctx.run(input,|ctx|if a.gallery.open{a.player(ctx)}else{a.window(ctx)});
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
