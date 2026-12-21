// Loads dashboard.html with a data.js in jsdom, runs its script and checks
// that every section rendered without errors. Prints the visible text.
//   node render_check.cjs <dashboard.html> <data.js>
// Needs the jsdom package (npm install jsdom).
const fs = require("fs");
const { JSDOM, VirtualConsole } = require("jsdom");

const [htmlPath, dataPath] = process.argv.slice(2);
const html = fs.readFileSync(htmlPath, "utf8");
const dataJs = fs.readFileSync(dataPath, "utf8");
const errors = [];
const vc = new VirtualConsole();
vc.on("jsdomError", e => errors.push(String(e.message || e)));
vc.on("error", (...a) => errors.push(a.join(" ")));
// Run data.js first, then the page script, as the browser would.
// HTTP_MODE=1: as served by the control helper (token in the page), so the
// Update and self-play buttons show.
const httpMode = process.env.HTTP_MODE === "1";
let page = html.replace("<script>", "<script>" + dataJs + "\n");
if (httpMode) page = page.replace(/(<meta name="coach-control" content=")[^"]*(")/, "$1test-token$2");
const dom = new JSDOM(page, {
  runScripts: "dangerously", virtualConsole: vc, pretendToBeVisual: true, url: httpMode ? "http://127.0.0.1:8765/" : "file:///dash/dashboard.html"
});
const { window } = dom;
window.addEventListener("error", e => errors.push(e.message));
// The page loads data.js itself with a script tag; jsdom loads no files, so
// render straight from the data that ran above.
window.renderAll();
setTimeout(() => {
  const d = window.document;
  const text = id => (d.getElementById(id) ? d.getElementById(id).textContent.replace(/\s+/g, " ").trim() : "(missing)");
  const out = {};
  for (const id of ["updated", "gitline", "stale", "overlap", "updatebar", "updhead", "best", "elo", "now", "loop", "loopnote", "live", "selfplay", "spcontrols", "tune", "train", "totals", "pc", "pcwarn", "pcprocs", "ais", "aisource", "steps", "legend1", "legend2", "histsource", "notes"]) out[id] = text(id);
  out.chart1Svg = !!d.querySelector("#chart1 svg");
  out.chart2Svg = !!d.querySelector("#chart2 svg");
  out.chart1Points = d.querySelectorAll("#chart1 circle[fill='transparent']").length;
  out.chart2Points = d.querySelectorAll("#chart2 circle[fill='transparent']").length;
  out.historyRows = d.querySelectorAll("#hist tr").length - 1;
  out.recentRows = d.querySelectorAll("#recent tr").length - 1;
  out.activeStage = text("loop") && (d.querySelector(".stage.on") || {}).textContent;
  for (const k in out) console.log(k + ": " + String(out[k]).slice(0, 400));
  console.log("ERRORS: " + JSON.stringify(errors));
  const must = [out.chart1Svg, out.chart2Svg, out.historyRows > 0, !/^\(missing\)/.test(out.best),
    !/Stopped/.test(out.live),  // only running matches sit under "Matches running"
    !process.env.EXPECT_ELO || out.elo.startsWith(process.env.EXPECT_ELO),
    // The engine built here is Coach 4.0 (Sir, Dec 20); 3.0.0 shows only as an old release.
    new RegExp("^" + (process.env.EXPECT_ENGINE || "Coach 4.0").replace(/\./g, "\\.") + " live dashboard$").test(d.querySelector("h1").textContent) && d.title === d.querySelector("h1").textContent,
    !["live", "now", "best", "elo"].some(id => /Coach 3\.0\.0/.test(text(id))),
    !/Coach 3\.0\.0(?! \(old release\))/.test(text("hist")),
    // The best net card carries its training numbers.
    /Positions trained on: 8,000,634,880 \(training steps, 80 superbatches\)Unique positions: ~987,654,321 \(estimate \u00B10\.4%\)/.test(text("best")),
    // A tune that was checked shows its checks, not "still needs a check".
    /Checked .*: -2\.1 \+\/- 12\.9 Elo, dropped\./.test(text("tune")) && !/still needs/.test(text("tune")),
    // The Update button is always there when the helper serves the page.
    httpMode ? /^Update dashboard/.test(text("updhead")) : text("updhead") === ""];
  out.coach300 = (d.body.innerHTML.match(/Coach 3\.0\.0[^<]{0,16}/g) || []).join(" | ");
  console.log("coach300: " + out.coach300);
  if (errors.length || must.includes(false)) { console.log("FAIL"); process.exit(1); }
  console.log("PASS");
  window.close();
  process.exit(0);
}, 500);
