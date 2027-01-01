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
link=release+'windows-0.21.1/Nextbox-Setup.exe'
previous={"windows.sig":{"version":"0.21.0","asset":979757182,"bytes":59884147,"sha256":"ba3c9b7eebcaec4f4d7bf75043406a39c81bf0a8c17896a37a51c3aa772d711e"},"portable.sig":{"version":"0.21.0","asset":979757184,"bytes":69522944,"sha256":"91686ceb455e593676ac2bd4b0340e6e5cff002838e57abc5db5c80b49da358f"},"setup.sig":{"version":"0.21.0","asset":979757186,"bytes":52098178,"sha256":"8b4f49674f6c40e8f2d8499a1024e22d5f72ae544e2714da8f44a9e96ee081b0"}}
expected={"windows.sig":{"version":"0.21.1","asset":980954511,"bytes":90126718,"sha256":"8feb0e88c0da2b31eaec60fd20da2eeeaef9eff31e6ebd26f52c39206e62e4b3"},"setup.sig":{"version":"0.21.1","asset":980954506,"bytes":78078129,"sha256":"b0ab83b9d71a42ba1ef13c1bc20b04af4a492c01c7c37706b50f39a8ea040b73"},"portable.sig":{"version":"0.21.1","asset":980954508,"bytes":99330560,"sha256":"ff8c88e45bcd2e0d25477b03e2ea435063352b7a51ba71bf822381f4cf05a0ac"}}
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
def signed(name):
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
    assert list(map(int,expected[name]['version'].split('.')))>[0,21,0]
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
    assert any(n['id']=='nextbox-windows-0.21.1' for n in json.loads(get(raw+'avisos.json')))
wait_for(notice)
old=wait_for(lambda:asset(release+'windows-0.20.0-28.1/Nextbox-Windows-x64.zip',{'sha256':'469fcd9d1c3ddebe9b558c82a980c5ecd6296652fb32182150f7242c8fb44f7d','bytes':59470548}))
Path('old.zip').write_bytes(old)
with zipfile.ZipFile('old.zip') as z:
    z.extractall('test 020')
with zipfile.ZipFile('next.zip') as z:
    Path('next.hash').write_text(hashlib.sha256(z.read('Nextbox.exe')).hexdigest())
def page():
    p=Downloads()
    p.feed(get(site).decode())
    assert p.links==[(link,'Nextbox-Setup.exe')]*5
wait_for(page)
assert wait_for(lambda:asset(link,expected['setup.sig']))[:2]==b'MZ'
print('PASS GitHub Pages and direct EXE')

import io
with zipfile.ZipFile(io.BytesIO(wait_for(lambda:asset(release+'windows-0.21.0/Nextbox-Windows-x64.zip',previous['windows.sig'])))) as z:
    z.extractall('test 021')
Path('portable 021').mkdir()
Path('portable 021/Mi Nextbox.exe').write_bytes(wait_for(lambda:asset(release+'windows-0.21.0/Nextbox-Portable.exe',previous['portable.sig'])))
