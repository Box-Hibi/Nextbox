//! Only plain, provider-supplied audio URLs. No tokens are stored or transformed.
use super::*;
use serde_json::Value;

fn parse(id: &str, response: &Value, eco: bool) -> Option<Result<MediaLink>> {
    match response.pointer("/playabilityStatus/status")?.as_str()? {
        "OK" => {}
        "RATE_LIMIT" => return Some(Err(RATE)),
        "LOGIN_REQUIRED" => return Some(Err(LOGIN)),
        "CONTENT_CHECK_REQUIRED" | "AGE_CHECK_REQUIRED" | "RESTRICTED" => return Some(Err(RESTRICTED)),
        _ => return None,
    }
    if response.pointer("/videoDetails/videoId")?.as_str()? != id { return None; }
    let formats = response.pointer("/streamingData/adaptiveFormats")?.as_array()?;
    let target = if eco { 64000 } else { 160000 };
    let (_, link) = formats.iter().filter_map(|f| {
        let mime = f["mimeType"].as_str()?;
        if !(mime.starts_with("audio/mp4") || (mime.starts_with("audio/webm") && mime.contains("opus")))
            || f.get("drmFamilies").is_some() || f.get("signatureCipher").is_some()
            || f.get("cipher").is_some() || f.get("licenseInfos").is_some() { return None; }
        let address = f["url"].as_str()?;
        if !permitted(address) { return None; }
        let bytes = f["contentLength"].as_str()?.parse::<u64>().ok()?;
        if !(1..=8_000_000_000).contains(&bytes) { return None; }
        let link = MediaLink::new(address.into(), &Value::Null).with_size(Some(bytes));
        let score = f["bitrate"].as_u64()?.abs_diff(target);
        link.current().then_some((score, link))
    }).min_by_key(|(score,_)| *score)?;
    Some(Ok(link))
}

// Probe on predicted tracks. A cold click takes the established path until a
// direct URL actually works. Back off on misses, unsupported or slow responses.
static STATE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
pub(super) fn resolve(id: &str, mode: &str, until: Option<Instant>) -> Option<Result<MediaLink>> {
    if !matches!(mode,"warm" | "warm_eco" | "eco" | "normal") { return None; }
    let known = *STATE.lock().ok()?;
    if known.is_some_and(|(time, ok)| !ok && time.elapsed() < Duration::from_secs(120)) {
        return None;
    }
    if !mode.starts_with("warm") && !known.is_some_and(|(_,ok)| ok) { return None; }
    let start = Instant::now();
    let mut limit = Duration::from_millis(if mode.starts_with("warm") { 950 } else { 550 });
    if let Some(end) = until { limit = limit.min(end.saturating_duration_since(start)); }
    if limit < Duration::from_millis(100) { return None; }
    let result = catalog::player_metadata(id,limit).and_then(|v| parse(id,&v,mode.ends_with("eco")));
    let direct = matches!(result, Some(Ok(_)));
    if direct { crate::motor::direct(); }
    if let Ok(mut state) = STATE.lock() { *state = Some((Instant::now(),direct)); }
    crate::audio_cache::log("rust_metadata",start,if direct {"ok"} else {"sin_enlace"});
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn direct_formats_respect_track_source_and_access() {
        let mut v = json!({"videoDetails":{"videoId":"example1234"},"playabilityStatus":{"status":"OK"},
            "streamingData":{"adaptiveFormats":[
                {"mimeType":"audio/mp4","url":"https://invalid.example/x","bitrate":160000,"contentLength":"8"},
                {"mimeType":"audio/mp4","url":"https://test.googlevideo.com/x?expire=1","bitrate":160000,"contentLength":"3"},
                {"mimeType":"audio/mp4","url":"https://test.googlevideo.com/eco","bitrate":64000,"contentLength":"10"},
                {"mimeType":"audio/webm; codecs=opus","url":"https://test.googlevideo.com/full","bitrate":155000,"contentLength":"21"}
            ]}});
        assert!(parse("wrong", &v,false).is_none());
        assert_eq!(parse("example1234",&v,true).unwrap().unwrap().exact_bytes,Some(10));
        assert_eq!(parse("example1234",&v,false).unwrap().unwrap().exact_bytes,Some(21));
        v["streamingData"]["adaptiveFormats"][2]["cipher"] = json!("unsupported");
        v["streamingData"]["adaptiveFormats"][3]["drmFamilies"] = json!(["protected"]);
        assert!(parse("example1234",&v,false).is_none());
        for (state,error) in [("LOGIN_REQUIRED",LOGIN),("RATE_LIMIT",RATE),("AGE_CHECK_REQUIRED",RESTRICTED)] {
            v["playabilityStatus"]["status"]=json!(state);
            assert_eq!(parse("example1234",&v,false).unwrap().err(),Some(error));
        }
    }
}
