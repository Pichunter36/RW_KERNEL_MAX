"""S124 UI layout and interactions, real DOM/CSS, mock native receipt; no GPU claims."""
from pathlib import Path
from playwright.sync_api import sync_playwright
import functools,http.server,os,shutil,threading
root=Path(__file__).resolve().parents[1]
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self,*args): pass
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),functools.partial(Quiet,directory=str(root)))
threading.Thread(target=server.serve_forever,daemon=True).start()
try:
    with sync_playwright() as p:
        browser=p.chromium.launch(executable_path=os.environ.get('CHROMIUM') or shutil.which('chromium'),args=['--no-sandbox','--disable-dev-shm-usage'])
        page=browser.new_page(viewport={'width':566,'height':900});page.set_default_timeout(6000)
        errors=[];page.on('pageerror',lambda e: errors.append(str(e)))
        page.goto(f'http://127.0.0.1:{server.server_port}/tests/surface_inspector_browser_harness.html')
        page.wait_for_function('window.ready');page.locator('[data-semantic=base_color]').wait_for()
        def button(name):return page.get_by_role('button',name=name,exact=True)
        def row(id):return page.locator(f'[data-semantic={id}]')
        def visible_count():return page.locator('.rw-surface-field:visible').count()
        assert visible_count()==4;assert not page.locator('.rw-surface-status').is_visible();assert not button('Apply Surface').count()
        for width in (280,420,566):
            page.set_viewport_size({'width':width,'height':900})
            assert page.locator('#panel').evaluate('el=>el.scrollWidth<=el.clientWidth+1'),width
            assert row('base_metalness').locator('input[type=number]').evaluate('el=>getComputedStyle(el).backgroundColor') not in ('rgb(255, 255, 255)','rgba(0, 0, 0, 0)')
            assert row('base_metalness').locator('input[type=number]').bounding_box()['height']>=22
        if os.environ.get('RW_SURFACE_SCREENSHOT'):page.screenshot(path=os.environ['RW_SURFACE_SCREENSHOT'])
        button('Base Color details').click();assert row('base_color').locator('input[type=number]').count()==3
        button('Advanced base').click();assert row('base_weight').is_visible()
        assert row('base_weight').locator('input[type=number]').is_disabled()
        button('Base Weight: ON').click();page.wait_for_function("commits.at(-1)?.surface.groupModes['property:base_weight']==='ON'")
        assert row('base_weight').locator('input[type=number]').is_enabled()
        assert page.evaluate("!Object.hasOwn(commits.at(-1).surface.properties,'base_weight')")
        button('Base Weight: AUTO').click();page.wait_for_function("commits.at(-1)?.surface.groupModes['property:base_weight']==='AUTO'")
        assert row('base_weight').locator('input[type=number]').is_disabled()

        n=row('base_metalness').locator('input[type=number]');n.fill('0.42');n.press('Enter');page.wait_for_function('calls.at(-1).properties.base_metalness===0.42');assert not button('Apply Surface').count();assert row('base_weight').is_visible();assert row('base_color').locator('input[type=number]').count()==3
        page.wait_for_function('commits.at(-1).surface.properties.base_metalness===0.42');assert row('base_weight').is_visible()
        button('Base Metalness: use receiver default').click();page.wait_for_function("!Object.hasOwn(calls.at(-1).properties,'base_metalness')");page.wait_for_function("!Object.hasOwn(commits.at(-1).surface.properties,'base_metalness')")
        assert button('Discard uncommitted changes').is_disabled()
        button('Transmission: ON').click();page.wait_for_function("calls.at(-1).groupModes.Transmission==='ON'");assert row('transmission_weight').is_visible();assert row('transmission_weight').locator('input[type=number]').input_value()=='0'
        button('Transmission: OFF').click();page.wait_for_function("calls.at(-1).groupModes.Transmission==='OFF'");assert button('Transmission: OFF').get_attribute('aria-pressed')=='true'
        search=page.get_by_role('searchbox',name='Filter properties');search.fill('abbe');assert visible_count()==1;assert row('transmission_dispersion_abbe_number').is_visible();search.fill('');assert row('base_color').is_visible()
        button('Collapse all groups').click();assert visible_count()==0;button('Expand all groups').click();assert visible_count()==41
        for width in (280,420,566):
            page.set_viewport_size({'width':width,'height':900});assert page.locator('#panel').evaluate('el=>el.scrollWidth<=el.clientWidth+1'),width
        button('Collapse all groups').click();page.evaluate('reveal()');assert page.locator('.rw-surface-binding-row[data-input=base_color]').is_visible();assert page.locator('.rw-surface-binding-row[data-input=base_color] input').count()==0
        button('Surface diagnostics').click();assert page.locator('.rw-surface-status').is_visible()
        page.evaluate('readOnly()');page.locator('[data-semantic=base_color]').wait_for();assert not page.get_by_role('button',name='Apply Surface',exact=True).count();assert row('base_color').locator('input[type=color]').is_disabled();assert button('Transmission: ON').is_disabled()
        assert not errors,errors;print('PASS compact defaults, dark controls, 280/420/566 widths, RGB disclosure, retained group state, live sparse commit/reset, AUTO/ON/OFF, filter, all 41, bindings reveal, read-only')
        browser.close()
finally:server.shutdown()
