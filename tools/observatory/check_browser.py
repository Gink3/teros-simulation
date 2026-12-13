"""Optional browser integration test. Requires Playwright and local Chromium."""
import secrets
import shutil
import tempfile
import threading
from pathlib import Path

from playwright.sync_api import sync_playwright

import jobs
import server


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
    page.click('.job button:text-is("View results")')
    page.wait_for_selector('#day:text("60")')
    for width in (1360, 390):
        page.set_viewport_size({"width": width, "height": 930})
        for theme in ("light", "dark"):
            page.click("#theme")
            assert page.get_attribute("html", "data-theme") == theme
            for tab in ("population", "economy", "compare", "events", "controls", "overview"):
                page.click(f'[data-tab="{tab}"]')
                page.wait_for_selector(f"#{tab} :is(h1,h2)")
                assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), (tab, width)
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
    print("Parallel queue, themes, managed run, playback, dashboard tabs and CSV passed at 1360 and 390 pixels")


if __name__ == "__main__":
    main()
