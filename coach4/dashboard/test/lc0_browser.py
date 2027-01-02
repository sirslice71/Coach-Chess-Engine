"""Windows Chrome, synthetic telemetry, actual data.js refresh and renderer."""
import json
import shutil
import sys
from pathlib import Path
from playwright.sync_api import sync_playwright

out = Path(sys.argv[1])
shutil.copy(Path(__file__).parents[1]/"dashboard.html",out)
def snapshot(name):
    return json.loads((out/(name+".json")).read_text())

with sync_playwright() as driver:
    browser = driver.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width":1260,"height":990})
    errors=[]
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.on("console",lambda m:errors.append(m.text) if m.type=="error" else None)
    page.goto((out/"dashboard.html").as_uri())
    page.wait_for_selector("#lcTrial .lc-arm")
    def text(name):
        return page.locator("#"+name).inner_text()
    assert "waiting for labels" in text("lcTrial")
    assert not page.locator("#lcSpeed").is_visible()
    page.evaluate("window.sameDashboard=true")
    data=page.evaluate("window.COACH_DASH")
    data["leela"]=snapshot("active")
    (out/"data.js").write_text("window.COACH_DASH = "+json.dumps(data)+";")
    page.wait_for_function("document.querySelector('#lcLabels').innerText.includes('12,800')",timeout=14000)
    assert page.evaluate("window.sameDashboard")
    assert "20.48" in text("lcLabels") and "labeling" in text("lcLabels")
    page.evaluate("window.COACH_DASH.leela.labels.stalled=true;renderAll()")
    assert "stalled" in text("lcLabels")
    def display(x):
        page.evaluate("""x=>{const d=window.COACH_DASH; d.leela=x;
          Object.assign(d.cycleLoop.status,{cycle:20,phase:"failed",stage:"selfplay"});
          renderAll()}""",x)
    x=snapshot("playing")
    display(x)
    assert "paused" in text("cycle") and "failed" not in text("cycle")
    assert all(k in text("lcTrial") for k in ["qualified","declined","Combined","playing match 2","2,312","8,000 games","5.44","LLR 2.290"])
    speed=text("lcSpeed")
    assert speed.index("48.13") < speed.index("20.89") < speed.index("failed")
    page.locator("#leela").screenshot(path="lc0-dashboard.png")
    for stage in ("train","match"):
        for obj in (x["state"],x["status"]):
            obj.update(stage=stage,matchNumber=1,progress=dict(superbatch=5,games=424),lastResults={})
        display(x)
        assert ("superbatch 5 / 8" if stage=="train" else "playing match 1") in text("lcTrial")
    x["records"].append(dict(recipe=dict(name="sf-control"),decision="decline",lastResults={}))
    for winner in (None,"lc0"):
        x["state"].update(stage="done",winner=winner)
        display(x)
        assert ("Winner lc0" if winner else "no net kept") in text("lcTrial")
        assert data["bestNet"]["name"] in text("lcTrial")
    assert not errors,errors
    browser.close()
