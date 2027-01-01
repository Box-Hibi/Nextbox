import base64, hashlib, json, subprocess, time, zipfile, os
from urllib.request import build_opener, HTTPRedirectHandler, Request
from urllib.parse import urlsplit
from html.parser import HTMLParser
from pathlib import Path
from tempfile import TemporaryDirectory

raw='https://raw.githubusercontent.com/Box-Hibi/Nextbox/signed-windows/'
site='https://box-hibi.github.io/Nextbox/'
release='https://github.com/Box-Hibi/Nextbox/releases/download/'
api='https://api.github.com/repos/Box-Hibi/Nextbox/releases/assets/'
link=release+'windows-0.21.3/Nextbox-Setup.exe'
previous={"windows.sig":{"version":"0.21.2","asset":981346578,"bytes":90137080,"sha256":"7d8fb7ab0983d626015bc99ac9f567c9e3bff9c147e077350d42df2b6bd8149c"},"setup.sig":{"version":"0.21.2","asset":981346581,"bytes":78085183,"sha256":"097d2dba3b16791ce756ac0dc383bb0ca5b9d81e32bec1a6f5a9296c016227dd"},"portable.sig":{"version":"0.21.2","asset":981346577,"bytes":99281408,"sha256":"1975598b2cb49d0ea5361f5fc5f42a08e84515be159dc2f020dd885bcf1035dc"}}
expected={"portable.sig":{"version":"0.21.3","asset":981713127,"bytes":99820032,"sha256":"76c9ebc7b02eba0f41cfb9c472df71c79633dcbf0ad2ced194eac5d697c4246f"},"setup.sig":{"version":"0.21.3","asset":981713135,"bytes":78231671,"sha256":"ea829191e6efa08759c229ba99c3a51cd90c0184ac07de10468e21dbbffaea2d"},"windows.sig":{"version":"0.21.3","asset":981713149,"bytes":90324570,"sha256":"85c7f2981b082b73f9d21e52cb302763b066f7e79fc27598e32140883bc5e5a8"}}
key=bytes.fromhex("302a300506032b6570032100")+base64.b64decode(Path('assets/actualizaciones.pub').read_text().strip(),validate=True)
class Redirects(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if req.full_url.startswith(api):
            assert code==302 and urlsplit(newurl).hostname in ['release-assets.githubusercontent.com','objects.githubusercontent.com']
        else:
            assert req.full_url.startswith(release)
        assert newurl.startswith('https://')
        return super().redirect_request(req, fp, code, msg, headers, newurl)
def get(url):
    req=Request(url,headers={'User-Agent':'Nextbox-Windows','Cache-Control':'no-cache','Accept':'application/octet-stream' if url.startswith(api) else '*/*'})
    with build_opener(Redirects).open(req,timeout=120) as r:
        assert r.status==200
        return r.read()
def signed(name,data=None):
    if data is None:
        data=get(raw+name)
    assert len(data)<=4096
    sig,msg=data.strip().split(b'\n',1)
    with TemporaryDirectory() as d:
        pub,s,m=[Path(d)/x for x in ['key','sig','msg']]
        pub.write_bytes(key)
        s.write_bytes(base64.b64decode(sig.strip(),validate=True))
        m.write_bytes(msg)
        subprocess.run(['openssl','pkeyutl','-verify','-pubin','-keyform','DER','-inkey',pub,'-rawin','-in',m,'-sigfile',s],check=True)
    assert json.loads(msg)==expected[name]
    assert list(map(int,expected[name]['version'].split('.')))>[0,21,2]
def asset(url,m):
    data=get(url)
    assert len(data)==m['bytes'] and hashlib.sha256(data).hexdigest()==m['sha256']
    return data
class Downloads(HTMLParser):
    def __init__(self):
        super().__init__()
        self.links=[]
    def handle_starttag(self, tag, attrs):
        d=dict(attrs)
        if tag=='a' and 'direct' in d.get('class','').split():
            self.links.append((d['href'],d.get('download')))
def wait_for(f):
    for n in range(26):
        try:
            return f()
        except Exception as ex:
            if n==25: raise
            print('Waiting for public response',type(ex).__name__,flush=True)
            time.sleep(10)
if os.getenv('VERIFY_PENDING'):
    pending={"portable.sig":"XxVZops5FcZfYj3r490EbMqz4iRNNsPa9mYEZvzuEpJdhT80AsDl+GWyHJRlieHGSO6XFHLcxoxj56JhJhIRCg==\n{\"version\":\"0.21.3\",\"asset\":981713127,\"bytes\":99820032,\"sha256\":\"76c9ebc7b02eba0f41cfb9c472df71c79633dcbf0ad2ced194eac5d697c4246f\"}","setup.sig":"jCyX/pb0lkdFU6ip+8+hc6ve6MTe6ZU+RodxKDsqR0Ey9NEOd00776zF8N7swoCT1jmtQ5BLfIuArYknQ1+VCA==\n{\"version\":\"0.21.3\",\"asset\":981713135,\"bytes\":78231671,\"sha256\":\"ea829191e6efa08759c229ba99c3a51cd90c0184ac07de10468e21dbbffaea2d\"}","windows.sig":"vnBqDEuAyOwzZBdNuHLj4pkrJbauNUcNGlFduDTtx5kWzuUDSi6CCDpF/Fvd/G4/uJEDf/0LXig1QVn7dtyHCA==\n{\"version\":\"0.21.3\",\"asset\":981713149,\"bytes\":90324570,\"sha256\":\"85c7f2981b082b73f9d21e52cb302763b066f7e79fc27598e32140883bc5e5a8\"}"}
    for name in expected:
        signed(name,pending[name].encode())
        print('PASS signed candidate',name)
    raise SystemExit(0)

for name,m in expected.items():
    wait_for(lambda:signed(name))
    data=wait_for(lambda:asset(api+str(m['asset']),m))
    if name=='windows.sig':
        Path('next.zip').write_bytes(data)
        Path('next2.zip').write_bytes(data)
    if name=='portable.sig':
        Path('new-portable.exe').write_bytes(data)
    print('PASS anonymous signed update API',name,len(data),flush=True)
def notice():
    assert any(n['id']=='nextbox-windows-0.21.3' for n in json.loads(get(raw+'avisos.json')))
wait_for(notice)
old=wait_for(lambda:asset(release+'windows-0.20.0-28.1/Nextbox-Windows-x64.zip',{'sha256':'469fcd9d1c3ddebe9b558c82a980c5ecd6296652fb32182150f7242c8fb44f7d','bytes':59470548}))
Path('old.zip').write_bytes(old)
with zipfile.ZipFile('old.zip') as z:
    z.extractall('test 020')
with zipfile.ZipFile('next.zip') as z:
    Path('next.hash').write_text(hashlib.sha256(z.read('Nextbox.exe')).hexdigest())
def page():
    p=Downloads()
    html=get(site).decode()
    assert release+'windows-0.21.3/Nextbox-Portable.exe' in html
    p.feed(html)
    assert p.links==[(link,'Nextbox-Setup.exe')]*5
wait_for(page)
assert wait_for(lambda:asset(link,expected['setup.sig']))[:2]==b'MZ'
assert wait_for(lambda:asset(release+'windows-0.21.3/Nextbox-Portable.exe',expected['portable.sig']))[:2]==b'MZ'
print('PASS GitHub Pages, installer and portable')

import io
with zipfile.ZipFile(io.BytesIO(wait_for(lambda:asset(release+'windows-0.21.2/Nextbox-Windows-x64.zip',previous['windows.sig'])))) as z:
    z.extractall('test 021')
Path('portable 021').mkdir()
Path('portable 021/Mi Nextbox.exe').write_bytes(wait_for(lambda:asset(release+'windows-0.21.2/Nextbox-Portable.exe',previous['portable.sig'])))
