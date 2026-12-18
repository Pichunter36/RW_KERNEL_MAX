"""Optional Chromium DOM qualification with mocked IPC; no GPU/Windows claims.
Requires Playwright and Chromium (CHROMIUM env or PATH)."""
from pathlib import Path
import functools, http.server, os, shutil, threading
from playwright.sync_api import sync_playwright
root=Path(__file__).resolve().parents[1]
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self,*args):pass
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(Quiet,directory=str(root)))
threading.Thread(target=server.serve_forever,daemon=True).start()
try:
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=os.environ.get('CHROMIUM') or shutil.which('chromium'),args=['--no-sandbox','--allow-file-access-from-files'])
        page=browser.new_page(viewport={'width':1500,'height':900});page.set_default_timeout(10000);errors=[];page.on('pageerror',lambda e: errors.append(str(e)))
        page.goto(f'http://127.0.0.1:{server.server_port}/tests/material_graph_browser_harness.html');page.wait_for_function('window.ready')
        def btn(name):return page.get_by_role('button',name=name,exact=True)
        btn('MATERIAL GRAPH').click();graph=page.locator('[data-workspace=graph]');sid=page.evaluate('ids.surface');node=graph.locator(f'.rw-tg-node[data-node="generator/{sid}"]');node.wait_for();page.wait_for_function(f'document.querySelectorAll(\'.rw-tg-node[data-node="generator/{sid}"] [data-port]\').length>=4')
        def pos():return node.evaluate('(n)=>[n.style.left,n.style.top]')
        def drag(dx,dy,cancel=False):
            b=node.locator('.rw-tg-node-head').bounding_box();x=b['x']+b['width']/2;y=b['y']+b['height']/2
            page.mouse.move(x,y);page.mouse.down();page.mouse.move(x+dx,y+dy,steps=8);moved=pos()
            if cancel:page.keyboard.press('Escape')
            page.mouse.up();return moved
        old=pos();moved=drag(60,40);assert moved!=old
        page.wait_for_function('pending');assert pos()==moved,(old,moved,pos());page.wait_for_timeout(150);assert pos()==moved;page.wait_for_function('!pending');page.wait_for_timeout(100);assert pos()==moved
        page.evaluate('rejectNext=true');rejected=drag(50,20);page.wait_for_function('pending');assert pos()==rejected;page.wait_for_function('!pending');page.wait_for_timeout(100);assert pos()==moved
        drag(40,20,True);assert pos()==moved;print('PASS delayed acknowledgement / rollback / Escape',flush=True)
        btn('List with previews').click();assert graph.locator('.rw-mg-browser > .rw-mg-list').get_attribute('data-mode')=='detailed';page.wait_for_selector('.rw-mg-browser-thumb img');btn('Preview cards').click();assert graph.locator('.rw-mg-browser > .rw-mg-list').get_attribute('data-mode')=='visual';assert page.evaluate("localStorage.getItem('rw.materialGraph.browserMode.v1')")=='visual';graph.locator('.rw-mg-browser > .rw-browser-search-row').get_by_role('button',name='Compact list',exact=True).click();assert graph.locator('.rw-mg-browser > .rw-mg-list').get_attribute('data-mode')=='compact';print('PASS three browser modes / thumbnail / preference',flush=True)
        before=page.evaluate('store.generatorSources()');btn('Add Generator').click();btn('Back to Material Graph').wait_for();btn('Back to Material Graph').click();assert page.evaluate('store.generatorSources()')==before
        btn('Add Generator').click();btn('Back to Material Graph').wait_for();add=page.get_by_role('button',name='Add selected Generator to Material Graph without assigning it.',exact=True);add.click();page.wait_for_function('store.generatorSources().instances.length===2');page.wait_for_function('document.querySelector("[data-workspace=graph]:not(.hidden)")');after=page.evaluate('store.generatorSources()');assert after['connections']==before['connections'];print('PASS full library picker / Back / Add unconnected',flush=True)
        # RC348 palette must not reset selection, camera/canvas or scene history.
        graph.locator('.rw-mg-browser-row[data-graph-key^="material/"]').first.click();page.wait_for_timeout(200)
        page.evaluate('window.qaBefore=JSON.stringify(store.exportProjectState());window.qaCanvas=document.querySelector("[data-workspace=graph] .rw-tg-canvas");window.qaInspector=document.querySelector("[data-workspace=graph] .rw-mg-inspector").firstChild')
        tabs=graph.locator('.rw-mg-browser-tabs');tabs.get_by_role('button',name='NODES',exact=True).click();palette=graph.locator('.rw-node-browser');assert palette.is_visible()
        assert palette.locator('[data-node-id]').count()==1
        assert page.evaluate('qaBefore===JSON.stringify(store.exportProjectState())&&qaCanvas===document.querySelector("[data-workspace=graph] .rw-tg-canvas")&&qaInspector===document.querySelector("[data-workspace=graph] .rw-mg-inspector").firstChild')
        palette.get_by_role('button',name='Show roadmap (reference only)',exact=True).click();assert palette.locator('[data-node-id]').count()==59
        palette.get_by_role('searchbox').fill('normal combine');palette.locator('[data-node-id="normal.combine@1"]').click();assert palette.locator('[data-node-id="normal.combine@1"]').get_attribute('class').find('rw-node-unavailable')>=0
        palette.get_by_role('button',name='Show roadmap (reference only)',exact=True).click();palette.get_by_role('searchbox').fill('create material');palette.locator('[data-node-id="action.material@1"]').click();palette.get_by_role('button',name='Favorite selected',exact=True).click();palette.get_by_role('button',name='Favorites',exact=True).click();assert palette.locator('[data-node-id]').count()==1
        palette.get_by_role('button',name='Favorites',exact=True).click();palette.get_by_role('button',name='Visual cards',exact=True).click();assert palette.locator('.rw-node-list').get_attribute('data-mode')=='visual'
        tabs.get_by_role('button',name='SCENE',exact=True).click();tabs.get_by_role('button',name='NODES',exact=True).click();assert palette.get_by_role('searchbox').input_value()=='create material';assert page.evaluate('qaBefore===JSON.stringify(store.exportProjectState())')
        assert palette.get_by_role('button',name='Open action',exact=True).count()==0
        palette.get_by_role('searchbox').fill('create material');card=palette.locator('[data-node-id="action.material@1"]');card.dblclick();page.wait_for_function('store.resolve("user:qa-material-1")')
        assert graph.locator('.rw-tg-node[data-node="material/user:qa-material-1"]').is_visible();assert graph.get_by_label('Material name').is_visible()
        before=page.evaluate('store.exportProjectState()');canvas_box=graph.locator('.rw-tg-canvas').bounding_box();b=card.bounding_box();x=b['x']+b['width']/2;y=b['y']+b['height']/2;tx=canvas_box['x']+canvas_box['width']*.65;ty=canvas_box['y']+canvas_box['height']*.35
        page.mouse.move(x,y);page.mouse.down();page.mouse.move(tx,ty,steps=12);page.keyboard.press('Escape');page.mouse.up();assert page.evaluate('store.exportProjectState()')==before
        b=card.bounding_box();page.mouse.move(b['x']+b['width']/2,b['y']+b['height']/2);page.mouse.down();page.mouse.move(tx,ty,steps=12);page.mouse.up();page.wait_for_function('store.resolve("user:qa-material-2")');assert page.evaluate('store.graphPresentation().positions.some(p=>p.key==="material/user:qa-material-2")')
        assert graph.locator('.rw-me-dialog[open]').count()==0
        assert page.evaluate('calls.filter(c=>c.name==="graphMaterial"&&c.action?.kind==="createMaterial").length')==2
        print('PASS SCENE / NODES, roadmap gating, direct create, pointer drop and cancel, right Inspector',flush=True)
        page.set_viewport_size({'width':900,'height':650});page.wait_for_timeout(200);assert graph.is_visible();assert not errors,errors;print('PASS narrow Chromium smoke / no page errors',flush=True)
        page.evaluate('editor.dispose()');browser.close()
finally:server.shutdown()
