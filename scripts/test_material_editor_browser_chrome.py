"""RC337 DOM/CSS integration; mocked native IPC. Requires Playwright/Chromium.
Run from a normal environment with localhost access; no GPU or Windows claim.
"""
from pathlib import Path
from playwright.sync_api import sync_playwright
import functools, http.server, os, shutil, threading
root=Path(__file__).resolve().parents[1]
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self,*args): pass
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(Quiet,directory=str(root)))
threading.Thread(target=server.serve_forever,daemon=True).start()
try:
    with sync_playwright() as p:
        b=p.chromium.launch(executable_path=os.environ.get('CHROMIUM') or shutil.which('chromium'),args=['--no-sandbox','--disable-dev-shm-usage'])
        page=b.new_page(viewport={'width':1500,'height':900});page.set_default_timeout(10000)
        errors=[];page.on('pageerror',lambda e: errors.append(str(e)))
        page.goto(f'http://127.0.0.1:{server.server_port}/tests/material_graph_browser_harness.html');page.wait_for_function('window.ready')
        def btn(name,loc=page): return loc.get_by_role('button',name=name,exact=True)
        def layout(loc,selectors):
         coords=[loc.locator(s).first.bounding_box() for s in selectors];assert all(coords),selectors
         assert all(a['y']+a['height']<=c['y']+1 for a,c in zip(coords,coords[1:])),(selectors,coords)
        def search(loc):
         r=loc.locator('.rw-browser-search-row:visible');assert r.count()==1
         rb=r.bounding_box();ib=r.locator('input').bounding_box();assert ib['width']>0
         for x in r.locator('button').all():
          bb=x.bounding_box();assert bb['x']>=ib['x']+ib['width']-1 and bb['x']+bb['width']<=rb['x']+rb['width']+1,(ib,bb,rb)
        mat=page.locator('[data-workspace=parameters] .rw-material-library');layout(mat,['.rw-material-categories','.rw-browser-search-row','.rw-material-catalog-toolbar','.rw-material-folder-tree','.rw-material-cards']);search(mat)
        assert mat.locator('header').count()==0
        assert btn('Apply material to selection',mat).is_visible() and btn('APPLY TO SELECTION',mat).is_visible()
        btn('SYSTEM',mat).click();btn('PROFESSIONAL MATERIALS',mat).click();assert btn('Apply material to selection',mat).is_disabled();btn('SCENE',mat).click();assert btn('New folder',mat).is_visible();btn('Compact list',mat).click();assert mat.locator('.rw-material-cards').get_attribute('data-mode')=='compact'
        btn('Apply material to selection',mat).click();page.wait_for_function("calls.some(c=>c.name==='assign')");print('PASS Material scope, folder controls, view modes and dual Apply',flush=True)
        btn('TEXTURES').click();tex=page.locator('[data-workspace=textures] [data-pane=library]');tex.locator('.rw-me-folder-host').wait_for();layout(tex,['.rw-resource-scopes','.rw-browser-search-row','.rw-me-fixed-actions','.rw-me-folder-host','.rw-me-browser-content']);search(tex);btn('Compact list',tex).click();assert tex.locator('.mp-asset-grid').evaluate("el=>el.classList.contains('compact')");btn('Sort A–Z (click for Z–A)',tex).click();assert btn('Sort Z–A (click for A–Z)',tex).is_visible();print('PASS Texture toolbar, modes and sort toggle',flush=True)
        btn('GENERATOR').click();gen=page.locator('[data-workspace=procedural] [data-pane=library]');layout(gen,['.rw-resource-scopes','.rw-browser-search-row','.rw-generator-library-toolbar','.rw-pt-recipe-list','.rw-generator-library-selection','.rw-generator-cache-status']);search(gen);btn('Large thumbnails and names',gen).click();assert gen.locator('.rw-pt-recipe-list').get_attribute('data-mode')=='visual';print('PASS Generator shared row, tools, view mode',flush=True)
        btn('MATERIAL GRAPH').click();graph=page.locator('[data-workspace=graph] [data-pane=library]');layout(graph,['.rw-mg-browser-tabs','.rw-browser-search-row','.rw-browser-command-row','.rw-mg-list']);search(graph);assert btn('Material Library',graph).bounding_box()['x']>btn('Remove Unused Generators',graph).bounding_box()['x'];btn('Preview cards',graph).click();assert graph.locator(':scope > .rw-mg-list').get_attribute('data-mode')=='visual';print('PASS Graph row, right library actions, view mode',flush=True)
        btn('Material Library',graph).click();lib=page.locator('.rw-project-library-slot-0');lib.locator('.rw-browser-search-row').wait_for();layout(lib,['.rw-resource-scopes','.rw-browser-search-row','.rw-project-library-toolbar','.rw-library-folders','.rw-project-library-cards']);search(lib);btn('Material Library',lib).click();btn('GENERATOR').click();gen=page.locator('[data-workspace=procedural] [data-pane=library]');btn('Generator Library',gen).click();lib=page.locator('.rw-project-library-slot-0');lib.locator('.rw-browser-search-row').wait_for();layout(lib,['.rw-resource-scopes','.rw-browser-search-row','.rw-project-library-toolbar','.rw-library-folders','.rw-project-library-cards']);search(lib);btn('Generator Library',lib).click();print('PASS both typed project library layouts',flush=True);btn('MATERIAL GRAPH').click();page.set_viewport_size({'width':900,'height':650});search(graph);assert not errors,errors;print('PASS narrow graph, no page errors',flush=True);b.close()
finally:
    server.shutdown()
