"""Optional browser integration test. Requires Playwright and local Chromium."""
import csv
import secrets
import shutil
import tempfile
import threading
from pathlib import Path

from playwright.sync_api import sync_playwright

from check_explorer import check_explorer
import jobs
import server


def check_batch(page):
    page.click('[data-tab="controls"]')
    page.click("#newbatch")
    page.fill("#batchName", "climate")
    for field, value in dict(label="forest", seeds="42, 43", days=30, width=8, height=8,
                             width_km=128, settler_parties=4, interval=15).items():
        page.fill(f'[name="variant-1-{field}"]', str(value))
    page.select_option('[name="variant-1-biome"]', "forest")
    page.click("#duplicate")
    page.fill('[name="variant-2-label"]', "desert")
    page.select_option('[name="variant-2-biome"]', "desert")
    assert page.input_value('[name="variant-2-seeds"]') == "42, 43"
    assert "4 runs" in page.inner_text("#estimate")
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.click("#queueBatch")
    page.wait_for_selector('#batchProgress:text("4 of 4 completed")')
    assert page.locator("#runs tbody tr").count() == 4
    assert page.locator(".variant-result").count() == 2
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.select_option("#batchMetric", "harvest")
    with page.expect_download() as download:
        page.click("#batchDownload")
    rows = list(csv.DictReader(download.value.path().read_text().splitlines()))
    assert [(r["seed"],r["biome"]) for r in rows] == [
        ("42","forest"), ("43","forest"), ("42","desert"), ("43","desert")]
    assert all(r["checkpoint_day"]=="30" and r["harvest"].isdigit() for r in rows)
    page.set_viewport_size({"width": 1360, "height": 930})
    page.select_option("#batchSelect", "")
    page.select_option("#batchSelect", "climate")
    page.select_option("#batchMetric", "food")
    for i, biome in enumerate(("forest", "desert")):
        meals = [int(r["food"]) for r in rows if r["biome"] == biome]
        assert page.locator("#means progress").nth(i).evaluate("(el) => el.value") == sum(meals) / len(meals)
    page.click('#runs button:text-is("climate-002")')
    page.wait_for_selector('#day:text("30")')
    assert page.input_value("#run") == "climate-002"
    page.set_viewport_size({"width": 390, "height": 930})


def check_review(page):
    page.click('[data-tab="quality"]')
    assert page.locator("#checks strong").count() == 15
    maximum = page.get_by_label("Extinction maximum", exact=True)
    maximum.fill("-1")
    maximum.press("Tab")
    page.check("#flagged")
    assert "Extinction" in page.inner_text("#outliers")
    with page.expect_download() as export:
        page.click("#saveChecks")
    checks = list(csv.DictReader(export.value.path().read_text().splitlines()))
    assert len(checks) == 15 and checks[0]["status"] == "Review"
    page.click("#defaults")
    assert maximum.input_value() == "0"
    page.click('[data-tab="overview"]')
    page.click("#development summary")
    page.locator("#milestones button").last.click()
    page.wait_for_function('document.getElementById("stamp").textContent !== "Day 60"')
    assert not page.is_checked("#follow")
    assert "Births" in page.inner_text("#historyReadout")
    page.check("#follow")
    page.wait_for_selector('#stamp:text-is("Day 60")')
    page.click("#development summary")


def exercise(browser, root, token):
    errors = []
    page = browser.new_page(viewport={"width": 1360, "height": 930})
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.emulate_media(color_scheme="light")
    page.goto(root)
    page.click("#theme")
    page.reload()
    assert page.get_attribute("html", "data-theme") == "dark"
    page.click('[data-tab="controls"]')
    page.click("#newrun")
    page.fill("#token", token)
    for field, value in dict(name="test-run", days=60, width=8, height=8, width_km=128,
                             settler_parties=4, interval=15, keep=1).items():
        page.fill(f'#generator [name="{field}"]', str(value))
    page.click('#generator [type="submit"]')
    page.wait_for_selector('.job span:text-is("Complete")')
    assert page.locator(".telemetry .traces svg").count() == 3
    page.click('.job button:text-is("View results")')
    page.wait_for_selector('#day:text("60")')
    for width in (1360, 390):
        page.set_viewport_size({"width": width, "height": 930})
        for theme in ("light", "dark"):
            page.click("#theme")
            assert page.get_attribute("html", "data-theme") == theme
            for tab in ("population", "economy", "compare", "quality", "events", "controls", "overview"):
                page.click(f'[data-tab="{tab}"]')
                page.wait_for_selector(f"#{tab} :is(h1,h2)")
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), (tab, width)
        check_explorer(page)
        check_review(page)
        page.select_option("#layer", "Wildlife")
        page.select_option("#step", "0")
        page.click("#play")
        page.wait_for_selector('#stamp:text-is("Day 15")')
        page.click("#play")
        page.click("#latest")
        page.wait_for_selector('#stamp:text-is("Day 60")')
        page.select_option("#layer", "Forage")
        with page.expect_download() as export:
            page.click("#csv")
        assert export.value.path().read_text().splitlines()[-1].startswith("60,")
    check_batch(page)
    page.click('[data-tab="controls"]')
    for name in ("highlands", "pine-river", "north-shore"):
        page.click("#newrun")
        page.fill('[name="name"]', name)
        page.fill('[name="days"]', "10000")
        page.fill('[name="interval"]', "365")
        page.click('#generator [type="submit"]')
        page.wait_for_selector("#generator", state="hidden")
    page.wait_for_selector('#capacity:text("1 active · 2 queued")')
    page.fill("#concurrency", "2")
    page.click("#limits button")
    page.wait_for_selector('#capacity:text("2 active · 1 queued")')
    assert "North Shore" in page.inner_text('[data-state="queued"]')
    page.click('button:text-is("Remove from queue")')
    page.wait_for_selector('#capacity:text("2 active · 0 queued")')
    page.click('button:text-is("Requeue")')
    page.wait_for_selector('#capacity:text("2 active · 1 queued")')
    page.reload()
    page.click('[data-tab="controls"]')
    page.wait_for_selector('#capacity:text("2 active · 1 queued")')
    assert page.input_value("#concurrency") == "2"
    assert not errors, errors


def main():
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        base = Path(tmp)
        db = base / "test.sqlite"
        server.initialize(db)
        with server.ThreadingHTTPServer(("127.0.0.1", 0), server.Handler) as http:
            http.database = db
            http.token = secrets.token_hex(32).encode()
            http.manager = jobs.Manager(db, Path("target/release/teros-simulation"), base, server.ingest)
            threading.Thread(target=http.serve_forever, daemon=True).start()
            try:
                browser = pw.chromium.launch(executable_path=shutil.which("chromium"))
                exercise(browser, f"http://127.0.0.1:{http.server_port}", http.token.decode())
                browser.close()
            finally:
                http.shutdown()
                http.manager.close()
    print("Explorer, world checks, settlement history, telemetry, batch submission and CSV, parallel queue, themes, managed run, playback, dashboard tabs and CSV passed at 1360 and 390 pixels")


if __name__ == "__main__":
    main()
