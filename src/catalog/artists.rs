use super::*;

pub(super) fn compatible(name:&str, credit:&str)->bool{
    let a=video_artist(name);
    !a.is_empty() && a!="youtubemusic" &&
        (a==video_artist(credit) || primary_artist(name)==primary_artist(credit) && !primary_artist(name).is_empty())
}

fn artist_card(v:&Value,name:&str)->Option<Profile>{
    if let Some(item)=v.get("musicTwoRowItemRenderer").or_else(||v.get("musicResponsiveListItemRenderer")).or_else(||v.get("musicCardShelfRenderer")){
        let t=&item["flexColumns"][0]["musicResponsiveListItemFlexColumnRenderer"]["text"];
        let title=if label(t).is_empty(){label(&item["title"])}else{label(t)};
        let id=[item,&item["title"]["runs"][0],&t["runs"][0]].into_iter().map(channel).find(|id|crate::storage::channel(id));
        if let Some(id)=id.filter(|_|compatible(name,title)){
            let image=find(item,"thumbnails").and_then(Value::as_array).and_then(|a|a.last())
                .and_then(|v|v["url"].as_str()).unwrap_or_default().to_owned();
            return Some(Profile{channel:id.to_owned(),name:title.into(),image,..Default::default()})
        }
    }
    match v{
        Value::Object(m)=>m.values().find_map(|x|artist_card(x,name)),
        Value::Array(a)=>a.iter().find_map(|x|artist_card(x,name)),
        _=>None
    }
}
fn from_search(root:&Value,name:&str)->Option<PageData>{
    let mut songs=vec![];
    collect(root,&mut HashSet::new(),&mut songs);
    let card=artist_card(root,name);
    songs.retain(|s|compatible(name,&s.artist) || card.as_ref().is_some_and(|c|s.channel==c.channel));
    let profile=card.or_else(||{
        let best=songs.iter().max_by_key(|s|(crate::storage::channel(&s.channel),video_artist(&s.artist)==video_artist(name)))?;
        Some(Profile{channel:best.channel.clone(),name:best.artist.trim_end_matches(" - Topic").to_owned(),..Default::default()})
    })?;
    Some((songs,Some(profile)))
}

pub(super) fn resolve(a:&ureq::Agent,id:&str,name:&str,version:&mut String)->Fallible<PageData>{
    let direct=if crate::storage::channel(id){
        load_page(a,&Feed::Artist(id.into(),name.into()),version).ok()
    }else{None};
    if name.trim().is_empty() || direct.as_ref().is_some_and(|(s,p)|!s.is_empty()&&p.as_ref().is_some_and(|i|compatible(name,&i.name))){
        return direct.ok_or_else(||"Artista no disponible".into())
    }
    let lookup=||->Fallible<PageData>{
        let query=json!({"query":name.trim().trim_end_matches(" - Topic"),"context":{"client":{"clientName":"WEB_REMIX","clientVersion":version,"hl":"es","gl":"EC"}}});
        let response=a.post(&format!("{BASE}/youtubei/v1/search?prettyPrint=false")).set("Origin",BASE).send_json(query)?;
        let root:Value=serde_json::from_slice(&read(response,10_000_000)?)?;
        from_search(&root["contents"],name).ok_or_else(||"No se encontró el artista".into())
    };
    let Ok((fallback,Some(card)))=lookup() else{
        return direct.filter(|(_,p)|p.as_ref().is_some_and(|i|compatible(name,&i.name)&&(!i.image.is_empty()||!i.albums.is_empty()||!i.bio.is_empty())))
            .ok_or_else(||"No se encontró el artista".into())
    };
    let page=if card.channel!=id&&crate::storage::channel(&card.channel){
        load_page(a,&Feed::Artist(card.channel.clone(),card.name.clone()),version).ok()
    }else{direct};
    if let Some((songs,Some(mut profile)))=page.filter(|(_,p)|p.as_ref().is_some_and(|p|compatible(name,&p.name))){
        if profile.image.is_empty(){profile.image=card.image}
        return Ok((if songs.is_empty(){fallback}else{songs},Some(profile)))
    }
    Ok((fallback,Some(card)))
}
#[test]
fn artist_results_handle_collaborations_and_cards_without_songs(){
    let card=json!({"musicResponsiveListItemRenderer":{"navigationEndpoint":{"browseEndpoint":{"browseId":"UC0123456789012345678901"}},"flexColumns":[{"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Cíelo"}]}}}],"thumbnail":{"thumbnails":[{"url":"portrait"}]}}});
    assert_eq!(from_search(&card,"Cielo - Topic").unwrap().1.unwrap().image,"portrait");
    assert!(from_search(&card,"Ciel").is_none());
    assert!(compatible("Cíelo & Mar","CieloVEVO"));
    let row=|a:&str|json!({"musicTwoRowItemRenderer":{"videoId":"abcdefghijk","title":{"simpleText":"Luz"},"subtitle":{"runs":[{"text":a}]}}});
    assert_eq!(from_search(&row("Cielo"),"Cíelo").unwrap().0.len(),1);
    assert!(from_search(&row("Otro"),"Cielo").is_none());
}

pub(super) fn lookup_photo(a:&ureq::Agent,name:&str,version:&str)->Option<String>{
    let name=name.trim().trim_end_matches(" - Topic");
    let query=json!({"query":name,"params":"EgWKAQIgAWoKEAkQBRAKEAMQBA%3D%3D","context":{"client":{"clientName":"WEB_REMIX","clientVersion":version,"hl":"es","gl":"EC"}}});
    let reply=a.post(&format!("{BASE}/youtubei/v1/search?prettyPrint=false")).set("Origin",BASE).send_json(query).ok()?;
    let root:Value=serde_json::from_slice(&read(reply,6_000_000).ok()?).ok()?;
    let image=artist_card(&root["contents"],name)?.image;
    (!image.is_empty()).then_some(image)
}
