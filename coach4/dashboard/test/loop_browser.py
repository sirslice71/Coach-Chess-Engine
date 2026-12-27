"""Use the runner's Chrome against a disposable file-mode dashboard."""
import json
import shutil
import sys
from pathlib import Path
from playwright.sync_api import sync_playwright

out = Path(sys.argv[1])
shutil.copy(Path(__file__).parents[1] / "dashboard.html", out)
with sync_playwright() as driver:
    browser = driver.chromium.launch(channel="chrome")
    page = browser.new_page(viewport={"width":1620,"height":940})
    errors = []
    page.on("pageerror",lambda e:errors.append(str(e)))
    page.on("console",lambda m:errors.append(m.text) if m.type=="error" else None)
    page.goto((out/"dashboard.html").as_uri())
    panel = page.locator("#cycle")
    page.wait_for_selector("#cycle progress",state="attached")
    assert "RELEASE DUE" in panel.inner_text()
    assert "3,590,000" in panel.inner_text() and "3%" in panel.inner_text()
    page.screenshot(path="dashboard-sample.png")
    page.evaluate("window.samePage=true")
    # Replace only data.js and wait for the actual page timer to refresh the cards.
    data = page.evaluate("window.COACH_DASH")
    s = data["cycleLoop"]["status"]
    s["cycle"] = 7
    s["lastResults"]["measure"]["elo"] = 29.9
    data["bestNet"]["name"] = "net-refresh-check.bin"
    data["git"]["branch"] = "refresh-check"
    (out/"data.js").write_text("window.COACH_DASH = "+json.dumps(data)+";")
    page.wait_for_function("document.querySelector('#cycle').textContent.includes('Cycle 7')",timeout=12000)
    assert page.evaluate("window.samePage")
    assert "refresh-check" in page.locator("#gitline").inner_text()
    assert "refresh-check" in page.locator("#best").inner_text()
    assert "RELEASE DUE" not in panel.inner_text()
    page.evaluate("""() => {
      const D=window.COACH_DASH, s=D.cycleLoop.status, box=document.querySelector('#cycle');
      function check(ok){if(!ok) throw Error(box.innerText)}
      const measured=s.lastResults.measure;
      measured.elo=30; measured.releaseSha256="a".repeat(64);
      renderAll(); check(box.innerText.includes("RELEASE DUE"));
      s.releaseSha256="A".repeat(64); renderAll(); check(box.innerText.includes("RELEASE DUE"));
      s.releaseSha256="b".repeat(64); renderAll(); check(!box.innerText.includes("RELEASE DUE"));
      delete measured.releaseSha256; renderAll(); check(box.innerText.includes("RELEASE DUE"));
      for (const [i,key] of Object.keys(cycleStages).entries()) {
        s.stage=key; renderAll();
        check(box.querySelectorAll('.done').length===i);
        check(box.querySelectorAll('.waiting').length===6-i);
        check(box.querySelector('.active').textContent.includes(cycleStages[key]));
      }
      s.stage='train'; s.skippedStages=['selfplay','check','label'];
      s.updatedUtc=new Date(Date.now()-300000).toISOString(); renderAll();
      check(box.querySelectorAll('.skipped').length===3 && box.innerText.includes('STALE'));
      s.phase='failed'; s.errors=['bad checkpoint']; renderAll();
      check(box.querySelector('.failed') && box.innerText.includes('bad checkpoint'));
      s.stage='done'; s.phase='complete'; renderAll();
      check(!box.innerText.includes('STALE') && box.querySelectorAll('.done').length===4);
      D.cycleLoop=null; renderAll(); check(box.innerText.includes('not started'));
    }""")
    assert not errors, errors
    browser.close()
