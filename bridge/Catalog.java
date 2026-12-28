// SPDX-License-Identifier: GPL-3.0-or-later
// Desktop adapter from Box-Hibi/NyxBox, nextbox-beta, Catalog.java.
// Only the selected public ID is passed in. Results are transient and go to
// the parent process via a private pipe. Never print provider data on stderr.
import org.schabi.newpipe.extractor.*;
import org.schabi.newpipe.extractor.downloader.*;
import org.schabi.newpipe.extractor.stream.*;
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
            InputStream in=status>=400?c.getErrorStream():c.getInputStream();
            if(in!=null && "gzip".equalsIgnoreCase(c.getContentEncoding())) in=new GZIPInputStream(in);
            Map<String,List<String>> headers=new HashMap<>(c.getHeaderFields());
            headers.remove(null);
            return new Response(status,c.getResponseMessage(),headers,in==null?"":text(in,16000000),c.getURL().toString());
        } finally {c.disconnect();}
    }

    // The PC decoder supports progressive AAC in MP4. Do not select WebM/Opus.
    static List<String> streams(String id, String mode) throws Exception {
        if (!id.matches("[a-zA-Z0-9_-]{11}")) throw new IOException();
        String link = "https://www.youtube.com/watch?v=" + id;
        var extractor = NewPipe.getServiceByUrl(link).getStreamExtractor(link);
        extractor.fetchPage();
        boolean low=mode.equals("eco");
        if (mode.equals("video")) {
            // Independent of the audio clock. Media Foundation selects only video.
            var clips = new ArrayList<VideoStream>();
            clips.addAll(extractor.getVideoStreams());
            clips.addAll(extractor.getVideoOnlyStreams());
            return clips.stream().filter(v -> v.isUrl()
                && v.getDeliveryMethod()==DeliveryMethod.PROGRESSIVE_HTTP
                && v.getFormat()==MediaFormat.MPEG_4 && v.getContent().startsWith("https://")
                && v.getHeight()<=720)
                .sorted(Comparator.comparingInt(v -> Math.abs(480-v.getHeight())))
                .map(VideoStream::getContent).distinct().limit(2).toList();
        }
        var choices = new ArrayList<AudioStream>();
        for (var a : extractor.getAudioStreams()) {
            if (a.isUrl() && a.getDeliveryMethod()==DeliveryMethod.PROGRESSIVE_HTTP
                    && a.getFormat()==MediaFormat.M4A && a.getContent().startsWith("https://"))
                choices.add(a);
        }
        choices.sort(Comparator.comparingInt(a -> {
            int rate = Math.max(a.getAverageBitrate(), a.getBitrate()/1000);
            return rate<=0 ? Integer.MAX_VALUE : low ? rate : -rate;
        }));
        return choices.stream().map(AudioStream::getContent).distinct().limit(3).toList();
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

