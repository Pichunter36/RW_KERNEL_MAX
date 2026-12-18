"""Optional QA: real headless Chromium input dispatch against mocked Preview IPC. Requires Playwright.
Run from checkout: python scripts/test_sc6_browser.py (uses CHROMIUM or chromium on PATH).
Does not execute native Rust/Pilot or generate actual textures.
"""
from pathlib import Path
import base64, os, shutil, struct, zlib, functools, http.server, threading
import atexit
from playwright.sync_api import sync_playwright

def png(rgb):
    def chunk(tag, b):
        return struct.pack('>I', len(b)) + tag + b + struct.pack('>I', zlib.crc32(tag+b)&0xffffffff)
    width=height=512; channels=3 if rgb else 1
    row=b'\0'+bytes([128]*channels)*width
    return base64.b64encode(b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',width,height,8,2 if rgb else 0,0,0,0))+chunk(b'IDAT',zlib.compress(row*height))+chunk(b'IEND',b'')).decode()

root=Path(__file__).resolve().parents[1]
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self,*args):pass
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(Quiet,directory=str(root)))
threading.Thread(target=server.serve_forever,daemon=True).start()
atexit.register(server.shutdown)
with sync_playwright() as p:
    browser=p.chromium.launch(executable_path=os.environ.get('CHROMIUM') or shutil.which('chromium'),args=['--no-sandbox','--allow-file-access-from-files'])
    page=browser.new_page(viewport={'width':1500,'height':900});page.set_default_timeout(8000);errors=[];page.on('pageerror',lambda e: (errors.append(str(e)),print('PAGE ERROR',e,flush=True)))
    page.add_init_script(script=f'window.fixturePng={{gray:"{png(False)}",rgb:"{png(True)}"}}')
    page.goto(f'http://127.0.0.1:{server.server_port}/tests/sc6_browser_harness.html');page.wait_for_function('window.ready && document.querySelectorAll(".rw-tg-node").length > 3')
    def btn(name,scope=None):
        return (scope or page).get_by_role('button',name=name,exact=True)
    def select_node(id):
        btn('Graph',page.locator('[data-pane=center]')).click();btn('Frame all',page.locator('[data-pane=center]')).click();page.locator(f'.rw-tg-node[data-node="{id}"] .rw-tg-node-head').click()
    def edit2d(id):
        select_node(id);btn('Edit in 2D').click();page.wait_for_selector('.rw-sc-gizmo-marker',state='visible')
    def calls():return page.evaluate('previewCalls.length')
    def wait_calls(n):page.wait_for_function(f'previewCalls.length === {n}');page.wait_for_selector('.rw-sc-gizmo-marker',state='visible')
    def drag(id,dx,dy,cancel=False):
        loc=page.locator(f'[data-gizmo="{id}"] .rw-sc-gizmo-hit');loc.wait_for(state='visible');b=loc.bounding_box();x=b['x']+b['width']/2;y=b['y']+b['height']/2
        before=calls();page.mouse.move(x,y);page.mouse.down();page.mouse.move(x+dx,y+dy,steps=8);page.wait_for_timeout(250);assert calls()==before,'Native IPC during gesture'
        if cancel:page.keyboard.press('Escape')
        page.mouse.up();return before
    def value(label):return float(page.get_by_label(label,exact=True).input_value())
    edit2d('shape');old=value('sizeMm 0');assert old==74
    n=drag('sizeMm0',30,0,True);page.wait_for_timeout(350);assert calls()==n and value('sizeMm 0')==old;assert not page.evaluate('ws.historyState().undo')
    n=drag('sizeMm0',30,0);wait_calls(n+1);changed=value('sizeMm 0');assert changed>old
    btn('Undo',page.locator('.rw-sal-document-bar')).click();wait_calls(n+2);assert value('sizeMm 0')==old and not page.evaluate('ws.historyState().undo')
    btn('Redo',page.locator('.rw-sal-document-bar')).click();wait_calls(n+3);assert value('sizeMm 0')==changed
    print('PASS shape drag / held Preview / Escape / Undo / Redo')
    edit2d('path');n=drag('pathCornerMm',15,-15);wait_calls(n+1);assert value('pathCornerMm 0')>0 and value('pathCornerMm 1')<15
    print('PASS path point metric commit')
    edit2d('profile');assert page.locator('[data-gizmo="heightMm"]').get_attribute('class').endswith('locked')
    btn('Make local').first.click();page.wait_for_selector('[data-gizmo="heightMm"]:not(.locked)',state='visible');n=drag('heightMm',0,-20);wait_calls(n+1);assert value('heightMm')>2
    print('PASS profile linked marker / Make local / height drag')
    edit2d('custom');before=value('knot2 Height');n=drag('knot2',5,-20);wait_calls(n+1);assert value('knot2 Height')>before
    print('PASS Custom Profile point drag')
    # Texture Output inspector used to reference undefined sig before the operator branch.
    btn('Graph',page.locator('[data-pane=center]')).click();btn('Frame all',page.locator('[data-pane=center]')).click();page.locator('.rw-tg-node[data-node="height"] .rw-tg-node-head').click();assert btn('Preview',page.locator('[data-pane=properties]')).is_visible()
    assert not errors,errors;assert not page.evaluate('reported.length'),page.evaluate('reported');print('PASS output inspector / no uncaught errors')
    page.evaluate('ws.dispose()');browser.close()
