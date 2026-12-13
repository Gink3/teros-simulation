"""Optional Playwright check for matched statistics and synchronized maps."""
import shutil
import tempfile
import threading
from pathlib import Path

from playwright.sync_api import sync_playwright

import jobs
import server
from test_batches import variant


def check(page, root):
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.set_default_timeout(7000)
    page.goto(root)
    page.click('[data-tab="compare"]')
    page.wait_for_selector('#batchSelect option[value="pairs"]', state="attached")
    page.select_option("#batchSelect", "pairs")
    page.wait_for_selector('#pairNote:text("2 completed pairs")')
    page.click("#lab summary")
    page.wait_for_selector('#labDelta canvas')
    assert page.input_value("#labA") == "pairs-001"
    assert page.input_value("#labB") == "pairs-004"
    page.wait_for_selector('#labRead:text("Day 5")')
    for metric in ("births", "orders", "caravans", "escrow", "delivered", "gini"):
        page.select_option("#labMetric", metric)
        assert "Day 5" in page.inner_text("#labRead"), metric
    for field in ("biome", "elevation", "temperature_c", "moisture", "runoff", "discharge"):
        page.select_option("#labLayer", field)
        assert "comparable cells" in page.inner_text("#labMapNote")
        page.click("#labDelta canvas")
        assert "Δ (" in page.inner_text("#labCell") and "—" not in page.inner_text("#labCell")
    page.select_option("#labLayer", "fields")
    page.click("#labIn")
    page.click("#labDelta canvas")
    assert "A (" in page.inner_text("#labCell")
    page.click("#labPlot", position={"x": 49, "y": 50})
    page.wait_for_selector('#labDate:text-is("Day 0")')
    page.click("#labPlay")
    page.wait_for_selector('#labDate:text("Day 3")')
    page.wait_for_selector('#labDate:text("Day 5")')
    for width in (390, 1360):
        page.set_viewport_size({"width": width, "height": 900})
        page.click("#theme")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.select_option("#labB", "pairs-003")
    page.wait_for_selector('#labMapNote:text("differ")')
    assert not page.is_visible("#labDelta")
    page.select_option("#candidate", "long")
    assert "No completed pairs" in page.inner_text("#pairNote")
    page.select_option("#candidate", "other")
    # Isolate statistics from population changes in later simulation releases.
    page.evaluate("""() => {
      const rows = batches.current().runs
      rows.forEach((r,i) => r.result.population=[10,20,16,4,0][i])
      batches.draw()
    }""")
    assert page.locator("#pairRows tr:last-child td").all_text_contents() == [
        "Δ", "-5", "-5", "-5.5 to -4.5", "1.41", "-17.71 to 7.71"]
    assert "Review decline" in page.inner_text("#pairFlag")
    page.select_option("#batchMetric", "food")
    page.click('#declines button:text("Population")')
    assert page.input_value("#batchMetric") == "population"
    page.fill("#dropLimit", "50")
    assert "Review decline" not in page.inner_text("#pairFlag")
    assert not errors, errors


def main():
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        root = Path(tmp)
        db = root / "lab.sqlite"
        server.initialize(db)
        with server.ThreadingHTTPServer(("127.0.0.1", 0), server.Handler) as http:
            http.database = db
            http.token = None
            http.manager = jobs.Manager(db, Path("target/release/teros-simulation"), root, server.ingest)
            threading.Thread(target=http.serve_forever, daemon=True).start()
            try:
                http.manager.command(dict(action="batch", name="pairs", variants=[
                    variant("base", [42, 43]), variant("other", [43, 42], biome="forest"),
                    variant("long", [42], days=6)]))
                assert http.manager.idle.wait(30)
                browser = pw.chromium.launch(executable_path=shutil.which("chromium"))
                check(browser.new_page(), f"http://127.0.0.1:{http.server_port}")
                browser.close()
            finally:
                http.shutdown()
                http.manager.close()
    print("Paired statistics, decline flags and synchronized maps passed")


if __name__ == "__main__":
    main()
