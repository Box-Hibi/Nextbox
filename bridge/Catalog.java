// SPDX-License-Identifier: GPL-3.0-or-later
// Desktop adapter from Box-Hibi/NyxBox, nextbox-beta, Catalog.java.
// Only the selected public ID is passed in. Results are transient and go to
// the parent process via a private pipe. Never print provider data on stderr.
import org.schabi.newpipe.extractor.*;
import org.schabi.newpipe.extractor.downloader.*;
import org.schabi.newpipe.extractor.stream.*;
import org.schabi.newpipe.extractor.exceptions.*;
import com.grack.nanojson.JsonWriter;
import java.io.*;
import java.net.*;
import java.util.*;
import java.util.zip.GZIPInputStream;

public final class Catalog extends Downloader {
    static final String UA="Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/134.0.0.0 Safari/537.36";
    static { NewPipe.init(new Catalog()); }
    static HttpURLConnection open(String url) throws IOException {
        if(!url.startsWith("https://")) throw new IOException("Se requiere HTTPS");
        HttpURLConnection c=(HttpURLConnection)new URL(url).openConnection();
        c.setConnectTimeout(6500); c.setReadTimeout(9500);
        c.setRequestProperty("User-Agent",UA);
        return c;
    }
    static String text(InputStream in,int limit) throws IOException {
        try(in; ByteArrayOutputStream out=new ByteArrayOutputStream()){
            byte[] buf=new byte[16384]; int n;
            while((n=in.read(buf))!=-1){
                if(out.size()+n>limit) throw new IOException("Respuesta demasiado grande");
                out.write(buf,0,n);
            }
            return out.toString("UTF-8");
        }
    }
    @Override public Response execute(Request req) throws IOException {
        HttpURLConnection c=open(req.url());
        try{
            c.setRequestMethod(req.httpMethod());
            req.headers().forEach((k,v)->{if(!k.equalsIgnoreCase("Accept-Encoding")) c.setRequestProperty(k,String.join(", ",v));});
            if(req.dataToSend()!=null){
                c.setDoOutput(true);
                try(OutputStream out=c.getOutputStream()){out.write(req.dataToSend());}
            }
            int status=c.getResponseCode();
            if (status==429) throw new RateLimited();
            if (status==401) throw new Restricted();
            InputStream in=status>=400?c.getErrorStream():c.getInputStream();
            if(in!=null && "gzip".equalsIgnoreCase(c.getContentEncoding())) in=new GZIPInputStream(in);
            Map<String,List<String>> headers=new HashMap<>(c.getHeaderFields());
            headers.remove(null);
            return new Response(status,c.getResponseMessage(),headers,in==null?"":text(in,16000000),c.getURL().toString());
        } finally {c.disconnect();}
    }

    // Only public, direct tracks that our native decoder can consume.
    static final class Restricted extends IOException {}
    static final class RateLimited extends IOException {}
    static List<String> streams(String id, String mode) throws Exception {
        if (!id.matches("[a-zA-Z0-9_-]{11}")) throw new IOException();
        String link = "https://www.youtube.com/watch?v=" + id;
        var extractor = NewPipe.getServiceByUrl(link).getStreamExtractor(link);
        extractor.fetchPage();
        if (!id.equals(extractor.getId())) throw new IOException();
        var privacy = extractor.getPrivacy();
        if ((privacy != StreamExtractor.Privacy.PUBLIC && privacy != StreamExtractor.Privacy.UNLISTED)
                || extractor.getAgeLimit() != StreamExtractor.NO_AGE_LIMIT)
            throw new Restricted();
        var type = extractor.getStreamType();
        if (type != StreamType.VIDEO_STREAM && type != StreamType.AUDIO_STREAM)
            throw new IOException();
        boolean low=mode.equals("eco");
        if (mode.startsWith("video")) {
            int limit = switch (mode) {
                case "video480" -> 480;
                case "video1080" -> 1080;
                case "video", "video720" -> 720;
                default -> throw new IOException();
            };
            // Independent of the audio clock. Media Foundation selects only video.
            var clips = new ArrayList<VideoStream>();
            clips.addAll(extractor.getVideoStreams());
            clips.addAll(extractor.getVideoOnlyStreams());
            return clips.stream().filter(v -> v.isUrl()
                && v.getDeliveryMethod()==DeliveryMethod.PROGRESSIVE_HTTP
                && v.getFormat()==MediaFormat.MPEG_4 && v.getContent().startsWith("https://")
                && v.getCodec()!=null && v.getCodec().startsWith("avc")
                && v.getHeight()>0 && v.getHeight()<=limit)
                .sorted(Comparator.comparingInt(VideoStream::getHeight).reversed())
                .map(VideoStream::getContent).distinct().limit(2).toList();
        }
        var choices = new ArrayList<AudioStream>();
        for (var a : extractor.getAudioStreams()) {
            if (a.isUrl() && a.getDeliveryMethod()==DeliveryMethod.PROGRESSIVE_HTTP
                    && (a.getAudioTrackType()==null || a.getAudioTrackType()==AudioTrackType.ORIGINAL)
                    && (a.getFormat()==MediaFormat.WEBMA_OPUS || a.getFormat()==MediaFormat.M4A) && a.getContent().startsWith("https://"))
                choices.add(a);
        }
        choices.sort(Comparator.comparingInt(a -> {
            int rate = Math.max(a.getAverageBitrate(), a.getBitrate()/1000);
            return rate<=0 ? Integer.MAX_VALUE : low ? rate : -rate;
        }));
        // Prefer the same Opus path as the PC player when available.
        if (!low) choices.sort(Comparator.comparingInt(a -> a.getFormat()==MediaFormat.WEBMA_OPUS ? 0 : 1));
        return choices.stream().map(AudioStream::getContent).distinct().limit(3).toList();
    }
    static String reply(String query) {
        int split = query.indexOf(' ');
        String id = split < 0 ? query : query.substring(0, split);
        String mode = split < 0 ? "audio" : query.substring(split+1);
        try {
            if (!id.matches("[a-zA-Z0-9_-]{11}")) throw new IOException();
            if (!Set.of("audio","video","video480","video720","video1080").contains(mode))
                throw new IOException();
            var urls = streams(id, mode);
            if (urls.isEmpty()) throw new IOException();
            return JsonWriter.string(Map.of("ok", true, "data", Map.of(
                "id", id, "url", urls.get(0), "headers", Map.of("user-agent", UA))));
        } catch (Exception | LinkageError problem) {
            String reason = "unavailable";
            for (Throwable e=problem; e!=null; e=e.getCause()) {
                if (e instanceof Restricted || e instanceof PrivateContentException
                        || e instanceof GeographicRestrictionException || e instanceof AgeRestrictedContentException)
                    reason = "restricted";
                if (e instanceof RateLimited || e instanceof ReCaptchaException) reason = "rate";
            }
            return JsonWriter.string(Map.of("ok", false, "reason", reason));
        }
    }

    public static void main(String[] args) {
        try {
            if (args.length==1 && args[0].equals("--check")) {
                // Instantiate the extractor without making any network request.
                String url = "https://www.youtube.com/watch?v=abcdefghijk";
                var ex = NewPipe.getServiceByUrl(url).getStreamExtractor(url);
                if (ex == null) throw new IOException();
                System.out.println("OK");
                return;
            }
            if (args.length==1 && args[0].equals("--worker")) {
                // Initialize classes and the trust store without issuing any HTTP request.
                try {
                    var sample = "https://www.youtube.com/watch?v=abcdefghijk";
                    NewPipe.getServiceByUrl(sample).getStreamExtractor(sample);
                    javax.net.ssl.SSLContext.getDefault();
                } catch (Exception ignored) { }
                var input = new BufferedReader(new InputStreamReader(System.in, java.nio.charset.StandardCharsets.UTF_8));
                String id;
                while ((id = input.readLine()) != null) {
                    System.out.println(reply(id));
                    System.out.flush();
                }
                return;
            }
            if (args.length!=2) throw new IOException();
            var urls = streams(args[0],args[1]);
            if (urls.isEmpty()) System.exit(3);
            for (String url:urls) System.out.println(url);
        } catch (IOException e) { System.exit(4);
        } catch (Exception | LinkageError e) {
            System.exit(2);
        }
    }
}

