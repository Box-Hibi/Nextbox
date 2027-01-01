use super::*;

// Keep strict matches first. A secondary upload needs a title AND artist match,
// even if the publisher is a label or a fan channel.
fn score(song:&Song, title:&str, owner:&str, same:bool, official:bool)->Option<u8>{
    let raw=clip_text(title);
    if clip_text(owner).ends_with("topic") || ["officialaudio","audiooficial","karaoke","reaction","tutorial","fullalbum","1hour"]
        .iter().any(|v|raw.contains(v)) || raw.ends_with("audio"){return None}
    if same_video(song,title,owner,same){return Some(if official||same||raw.contains("officialvideo")||raw.contains("videooficial")||raw.contains("officialmusicvideo"){1}else{2})}
    let artist=video_artist(&song.artist);
    let first=primary_artist(&song.artist);
    let owner=video_artist(owner);
    let name=video_title(&song.name);
    if artist.is_empty() || first.is_empty() || first=="youtubemusic" || name.is_empty(){return None}
    let mut key=video_title(title);
    for _ in 0..3 {
        let Some(short)=["officialvisualizer","visualizeroficial","visualizer","visualiser","lyricsvideo","officiallyrics","lyrics","conletra","letras","subespanol","fanmade","unofficialvideo","officialvideos","liveperformance","live","envivo","video","official","oficial","4k","hd"]
            .iter().find_map(|s|key.strip_suffix(s).filter(|x|!x.is_empty() && key!=name)) else {break};
        key=short.to_owned();
    }
    let credit=[&artist,&first].into_iter().any(|a|key==format!("{a}{name}") || key==format!("{name}{a}") || (name==key && title.split_once(['-', '–', '—', '|']).is_some_and(|(part,_)|video_artist(part)==*a)));
    let artist_owned=same || owner==first || owner==artist;
    if !credit && !(artist_owned && key==name){
        // Additional credits, album names or concert dates may follow the title.
        // Match complete tokens to avoid matching "Sol" in "Soledad".
        let words=|s:&str|format!(" {} ",s.split(|c:char|!c.is_alphanumeric()).map(clip_text).filter(|v|!v.is_empty()).collect::<Vec<_>>().join(" "));
        let line=words(title);
        let title_words=words(song.name.split(['(','[']).next().unwrap_or(""));
        let performer=words(song.artist.split(['&',',']).next().unwrap_or("").trim_end_matches(" - Topic"));
        if title_words.trim().chars().count()<3 || !line.contains(&title_words)
            || !(artist_owned || (performer.trim().chars().count()>=3 && line.contains(&performer))) {return None}
        if ["cover","remix","slowed","spedup","nightcore","mixcompleto","popurri","medley","instrumental","reaccion"].iter().any(|v|raw.contains(v)&&!name.contains(v)){return None}
        return Some(7)
    }
    if ["remix","cover","slowed","spedup","nightcore"].iter().any(|v|raw.contains(v)&&!name.contains(v)){return None}
    let rank=if raw.ends_with("live")||raw.contains("envivo")||raw.contains("liveperformance"){6}
        else if raw.contains("lyric")||raw.contains("letra"){5}
        else if raw.contains("visualiz")||raw.contains("visualis"){4}
        else if official || raw.contains("officialvideo") || raw.contains("videooficial"){2}else{3};
    Some(rank)
}
fn duration_ok(text:&str,seconds:u32)->bool{
    if text.is_empty(){return true}
    let Some(t)=text.split(':').try_fold(0u32,|n,x|n.checked_mul(60)?.checked_add(x.parse().ok()?)) else{return false};
    (30..=1800).contains(&t) && (seconds==0 || t.abs_diff(seconds)<= (seconds/3).clamp(40,135))
}
fn candidate(node:&Value,song:&Song,seconds:u32)->Option<Clip>{
    if let Some(row)=node.get("videoRenderer"){
        let id=row["videoId"].as_str().filter(|s|valid_id(s))?;
        if !duration_ok(label(&row["lengthText"]),seconds) || row["lengthText"].is_null() && find(row,"thumbnailOverlayTimeStatusRenderer").is_none(){return None}
        let by=["ownerText","longBylineText","shortBylineText"].iter().find_map(|&k|(!label(&row[k]).is_empty()).then_some(&row[k]))?;
        let owner=label(by);
        let title=row["title"]["runs"].as_array().map(|r|r.iter().filter_map(|v|v["text"].as_str()).collect::<String>()).unwrap_or_else(||label(&row["title"]).into());
        let same=!song.channel.is_empty() && channel(&by["runs"][0])==song.channel;
        return Some((score(song,&title,owner,same,false)?,id.to_owned(),title,owner.to_owned()))
    }
    let row=node.get("musicResponsiveListItemRenderer").or_else(||node.get("musicTwoRowItemRenderer"))?;
    let kind=find(row,"musicVideoType")?.as_str()?;
    if !matches!(kind,"MUSIC_VIDEO_TYPE_OMV"|"MUSIC_VIDEO_TYPE_UGC"){return None}
    let other=parse_song(row)?;
    let duration=label(&row["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]);
    if !duration_ok(duration,seconds){return None}
    let same=!song.channel.is_empty() && song.channel==other.channel;
    Some((score(song,&other.name,&other.artist,same,kind=="MUSIC_VIDEO_TYPE_OMV")?,other.id,other.name,other.artist))
}
pub(super) fn ranked(root:&Value,song:&Song,seconds:u32)->Vec<Clip>{
    fn walk(v:&Value,song:&Song,seconds:u32,out:&mut Vec<Clip>){
        match v {
            Value::Object(m) if m.contains_key("videoRenderer")||m.contains_key("musicResponsiveListItemRenderer")||m.contains_key("musicTwoRowItemRenderer")=>{
                if let Some(c)=candidate(v,song,seconds){out.push(c)}
            }
            Value::Object(m)=>for x in m.values(){walk(x,song,seconds,out)},
            Value::Array(a)=>for x in a{walk(x,song,seconds,out)},
            _=>{}
        }
    }
    let mut out=Vec::new();
    walk(root,song,seconds,&mut out);
    out.sort_by_key(|x|x.0);
    let mut seen=HashSet::new();
    out.retain(|x|seen.insert(x.1.clone()));
    out.truncate(6);
    out
}
#[test]
fn ranks_related_clips_without_switching_recordings(){
    let song=Song{id:"abcdefghijk".into(),artist:"Cielo".into(),name:"Azul".into(),channel:"UC1".into(),art:String::new()};
    let row=|id:&str,t:&str,owner:&str,dur:&str|json!({"videoRenderer":{"title":{"simpleText":t},"videoId":id,"ownerText":{"runs":[{"text":owner}]},"lengthText":{"simpleText":dur}}});
    let list=json!([row("12345678901","Cielo - Azul (Letra)","Fans","3:44"),row("12345678902","Azul (Visualizer)","Cielo","3:46"),
         row("12345678903","Cielo - Azul (Official Video)","Sello","3:45"),row("12345678904","Azul","Otro","3:44"),
         row("12345678905","Cielo - Azul Remix","Fans","3:40"), row("12345678906","Azul","Cielo","12:23"),
         row("12345678907","Azul (Official Video)","CieloVEVO","3:55"),row("12345678907","Azul","Cielo","3:55")]);
    assert!(candidate(&row("12345678908","Cielo - Azul | Festival 2024","Productora","4:50"),&song,224).is_some());
    assert!(candidate(&row("12345678909","Cielo - Azules | Festival","Productora","4:50"),&song,224).is_none());
    let ids=ranked(&list,&song,224);
    assert_eq!(ids.iter().map(|v|v.1.as_str()).collect::<Vec<_>>(),["12345678907","12345678903","12345678902","12345678901"]);
}
