"""Browser regressions. Run with with_server.py as documented in README.md."""
import argparse
from pathlib import Path
from playwright.sync_api import sync_playwright

parser = argparse.ArgumentParser()
parser.add_argument('--url', default='http://127.0.0.1:18076')
parser.add_argument('--browser', choices=['chrome', 'edge', 'chromium'], default='chromium')
parser.add_argument('--screenshots', default='/tmp/onekey-picker-screenshots')
args = parser.parse_args()
shots = Path(args.screenshots)
shots.mkdir(parents=True, exist_ok=True)
labels = dict(title='OneKey · Choose username', locating='OneKey · Configured field', hint='Click a highlighted input. Press Esc to cancel.', count='{count} eligible fields', cancel='Cancel')
with sync_playwright() as p:
    browser = p.chromium.launch(headless=True, **({'channel': 'msedge' if args.browser == 'edge' else args.browser} if args.browser != 'chromium' else {}))
    try:
        page = browser.new_page(viewport={'width': 1280, 'height': 1000})
        def fixture(body=None):
            page.goto(args.url + '/tests/fixture.html')
            page.wait_for_load_state('networkidle')
            if body is not None:
                page.evaluate('(html) => document.body.innerHTML = html', body)
            page.evaluate('''async () => {
              window.pick = (await import('/field-picker.js')).pickLoginField;
              window.submissions = 0; window.fieldClicks = 0;
              document.addEventListener('submit', e => {e.preventDefault(); submissions++;});
              document.querySelectorAll('input').forEach(input => {
                Object.defineProperty(input, 'value', { get() { throw Error('field value was read'); }, set() { throw Error('field value was written'); } });
                input.addEventListener('click', () => fieldClicks++);
              });
            }''')
        def start(kind='username', selector=None):
            page.evaluate('''([kind, selector, labels]) => {
              window.result = null;
              window.pick(location.origin, kind, selector, labels).then(r => window.result = r);
            }''', [kind, selector, labels])
        def result():
            page.wait_for_function('window.result !== null')
            return page.evaluate('window.result')
        fixture(); start()
        page.screenshot(path=str(shots / f'{args.browser}-picker.png'))
        page.locator('[id="email:address"]').click()
        picked = result()
        assert picked['status'] == 'picked' and not picked['structural'], picked
        assert page.evaluate('(s) => document.querySelector(s).id', picked['selector']) == 'email:address'
        assert page.evaluate('submissions === 0 && fieldClicks === 0')
        assert page.locator('[data-onekey-picker]').count() == 0
        print('PASS unique escaped selector; no values read/written, click handlers or submissions')
        fixture(); start('password')
        page.locator('#password').click()
        assert result()['selector'] == '#password'
        fixture(); start()
        page.evaluate('document.querySelector("#other").click()')
        assert page.evaluate('window.result') is None
        page.keyboard.press('Escape')
        assert result()['status'] == 'pickerCanceled'
        assert page.locator('[data-onekey-picker]').count() == 0
        print('PASS password picking; synthetic clicks refused; Esc cleanup')
        fixture()
        for selector, status in [('input[name="identity"]', 'pickerAmbiguous'), ('input[=', 'pickerInvalidSelector'), ('#missing', 'pickerNoMatch'), ('#password', 'pickerNoMatch')]:
            start(selector=selector); actual = result(); assert actual['status'] == status, (selector, actual, status)
        start(selector='[id="email:address"]')
        assert result()['status'] == 'pickerLocated'
        assert page.evaluate('submissions === 0 && fieldClicks === 0')
        print('PASS locate, invalid, missing, ambiguous and wrong-type selectors')
        fixture('<form><input type="text"><input type="text"></form>'); start()
        page.locator('input').nth(1).click()
        picked = result()
        assert picked['status'] == 'picked' and picked['structural']
        assert page.evaluate('(s) => document.querySelector(s) === document.querySelectorAll("input")[1]', picked['selector'])
        fixture('<input type="hidden"><input disabled><input readonly><input style="opacity:0"><input style="display:none"><input type="password">'); start()
        assert result()['status'] == 'pickerNoFields'
        fixture(); start()
        page.evaluate('document.querySelector("#other").remove(); const input=document.createElement("input"); input.id="replacement"; document.querySelector("form").append(input)')
        page.locator('#replacement').click(); assert result()['selector'] == '#replacement'
        fixture()
        assert page.evaluate('pick("https://wrong.example", "username", null, {})')['status'] == 'pageChanged'
        page.evaluate('window.realTimeout = window.setTimeout; window.setTimeout=(fn,ms,...args)=>realTimeout(fn,ms===90000?30:ms,...args)')
        start(); assert result()['status'] == 'pickerTimeout'
        print('PASS structural selectors, hidden/disabled fields, dynamic inputs, origin checks, timeout')
        fixture('<div id="shadow"></div><iframe srcdoc="<input>"></iframe>')
        source = page.evaluate('pick.toString()')
        frame = page.frames[1]
        assert frame.evaluate('(' + source + ')(location.origin, "username", null, {})')['status'] == 'pageChanged'
        page.evaluate('document.querySelector("#shadow").attachShadow({mode:"open"}).innerHTML="<input>"')
        start(); assert result()['status'] == 'pickerNoFields'
        fixture()
        page.evaluate("""() => {
          const original = Element.prototype.attachShadow;
          Element.prototype.attachShadow = function(options) { window.testShadow = original.call(this,options); return testShadow; };
          const meta = document.createElement('meta'); meta.httpEquiv = 'Content-Security-Policy';
          meta.content = "style-src 'none'"; document.head.append(meta);
        }""")
        start()
        assert page.evaluate('getComputedStyle(testShadow.querySelector(".panel")).position') == 'fixed'
        page.keyboard.press('Escape'); assert result()['status'] == 'pickerCanceled'
        print('PASS iframe/shadow exclusions and highlighting with restrictive page styles')


        # Exercise the actual options module with a metadata-only Chrome API mock.
        ui = browser.new_page(viewport={'width': 1300, 'height': 1500})
        ui.add_init_script('''
          window.calls = []; window.mockResult = {status:'picked', selector:'#chosen-field', structural:false};
          window.mockOrigin = location.origin; window.mockAllowed = true; window.mockPending = false;
          window.chrome = {
            storage: {local:{get:async()=>({}),set:async()=>{}},onChanged:{addListener(){}}},
            permissions:{contains:async()=>true,request:async(r)=>{calls.push(['permission',r]);return mockAllowed;},onAdded:{addListener(){}},onRemoved:{addListener(){}}},
            tabs:{query:async()=>[{id:7,windowId:1,url:location.origin+'/login',title:'Fixture login'}],
              getCurrent:async()=>({id:8,windowId:1}),get:async(id)=>({id,windowId:1,url:mockOrigin+'/login',active:true}),update:async(id,opts)=>calls.push(['activate',id])},
            windows:{update:async()=>{}},
            scripting:{executeScript:async(options)=>{calls.push(['script',options.target,options.func.name,options.args]); if(mockPending) await new Promise(r=>window.releasePicker=r); return [{frameId:0,result:mockResult}];}},
            runtime:{sendMessage:async(m)=>{calls.push(['native',m.action]); if(m.action==='list') return {ok:true,bindings:[]}; if(m.action==='catalog') return m.project?{ok:true,keys:['USER','PASSWORD']}:{ok:true,projects:[{id:'p1',name:'Fixture'}]}; throw Error('unexpected native action');}}
          };
        ''')
        ui.goto(args.url + '/options.html'); ui.wait_for_load_state('networkidle')
        assert ui.locator('html').get_attribute('lang') == 'en'
        ui.locator('#website').fill(args.url)
        ui.locator('#refreshTabs').click()
        ui.wait_for_function('document.querySelector("#pickerTab").value === "7"')
        ui.locator('#pickUsername').click()
        ui.wait_for_function('document.querySelector("#usernameSelector").value === "#chosen-field"')
        assert ui.locator('#usernameMode').inner_text() == 'Customized'
        assert ui.evaluate('calls.filter(x=>x[0]==="native").every(x=>["list","catalog"].includes(x[1]))')
        assert ui.evaluate('calls.find(x=>x[0]==="script")[1].frameIds[0] === 0')
        ui.locator('#language').select_option('zh')
        ui.wait_for_function('document.documentElement.lang === "zh-CN"')
        assert ui.locator('#usernameMode').inner_text() == '已自定义'
        assert ui.locator('#usernameSelector').input_value() == '#chosen-field'
        ui.screenshot(path=str(shots / f'{args.browser}-options-zh.png'), full_page=True)
        ui.locator('#resetUsername').click()
        assert ui.locator('#usernameSelector').input_value() == ''
        assert ui.locator('#usernameMode').inner_text() == '自动识别'
        # Cross-origin navigation refuses injection, even with broad permission.
        before = ui.evaluate('calls.filter(x=>x[0]==="script").length')
        ui.evaluate('mockOrigin="https://other.example"')
        ui.locator('#pickPassword').click()
        ui.wait_for_function('!document.querySelector("#pickPassword").disabled')
        assert ui.evaluate('calls.filter(x=>x[0]==="script").length') == before
        # A pending pick must not overwrite a selector edited by the user.
        ui.evaluate('mockOrigin=location.origin; mockPending=true')
        ui.locator('#pickUsername').click()
        ui.wait_for_function('typeof releasePicker === "function"')
        ui.locator('#usernameSelector').fill('#manual-edit')
        ui.evaluate('releasePicker()')
        ui.wait_for_function('!document.querySelector("#pickUsername").disabled')
        assert ui.locator('#usernameSelector').input_value() == '#manual-edit'
        ui.evaluate('mockAllowed=false')
        ui.locator('#refreshTabs').click()
        ui.wait_for_function('!document.querySelector("#refreshTabs").disabled')
        assert '未授予' in ui.locator('#pickerStatus').inner_text()
        print('PASS options flow, default English/Chinese, unsaved draft, reset, permission/origin refusal and stale-result protection')
    finally:
        browser.close()
