"""Focused Chromium test. Supply a completed checkpoint and a developed site ID."""
import argparse
import json
from pathlib import Path
import shutil
import tempfile
import threading
from urllib.parse import quote

from playwright.sync_api import sync_playwright

import jobs
import server


def check(page, base, site, output):
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.goto(base)
    page.wait_for_selector("#sites button")
    page.locator(f'#sites tr[data-id="{site}"] button').first.click()
    page.click("#localPlan summary")
    page.wait_for_selector("#planCanvas", timeout=125000)
    assert page.locator("#planLots option").count() > 1
    page.select_option("#planLots", "0")
    page.select_option("#planZoom", "200")
    assert "Footprint" in page.inner_text("#planDetails")
    if output:
        page.locator("#localPlan").screenshot(path=str(output.with_suffix(".png")))
    for width in (390, 1360):
        page.set_viewport_size(dict(width=width, height=950))
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        page.select_option("#planZoom", "100")
        page.click("#planCanvas")
        assert "Tile" in page.inner_text("#planTile")
    with page.expect_download() as download:
        page.click("#planSave")
    bundle = json.loads(download.value.path().read_bytes())
    order = bundle.get("civic", {}).get("commission") or {}
    if order.get("delivered"):
        page.click("#dyerOrders summary")
        details = page.inner_text("#dyerOrders").lower()
        assert order["primary"] in details and order["trim"] in details
        page.click("#dyerOrders summary")
    if bundle.get("industry", {}).get("produced"):
        page.click("#industry > summary")
        assert page.locator("#industry meter").count()
        if "Magic and local resources" in page.inner_text("#industry"):
            page.select_option("#layer", "Magic")
            page.wait_for_function('document.querySelector("#atlasKey").textContent.includes("casts")')
        page.fill("#industry input", "missing product")
        assert not page.locator("#industry meter").count()
        page.fill("#industry input", "")
        page.click("#industry > summary")
    assert bundle["window"]["site"] == site
    side = len(bundle["physical"]["rows"])
    assert bundle["dimensions"] == [side, side]
    assert page.locator("#planCanvas").get_attribute("width") == str(8 * side)
    if craft := bundle.get("craftsmanship"):
        page.select_option("#planLots", "")
        assert craft["material"]["name"] in page.inner_text("#planDetails")
        page.click("#planDetails summary")
        assert "Durability" in page.inner_text("#planDetails")
        page.select_option("#planLots", "0")
    if bundle["physical"].get("persistent"):
        assert bundle["artifacts"][0]["name"] in page.inner_text("#planDetails")
        if bundle["ruins"] and not bundle["buildings"]:
            assert "Ruined" in page.inner_text("#planDetails")
    if output:
        download.value.save_as(output)
    url = f"{base}/api/runs/world/plan/{quote(site, safe='')}/{bundle['day']}"
    assert page.request.get(url).json() == bundle
    assert page.request.get(url.replace("/plan/", "/plan/not-a-site")).status == 409
    if keeper := bundle.get("civic", {}).get("inn"):
        assert keeper["name"] in page.inner_text("#planDetails")
    if "infestations" in bundle:
        assert page.locator("#parameters select[name=resident_races]").input_value() == "human"
        assert page.locator("#parameters input[name=pack_limit]").input_value() == "96"
        page.select_option("#layer", "Infestations")
        page.wait_for_function("document.querySelector('#atlasKey').textContent.includes('living packs')")
        assert "pack records" in page.inner_text("#atlasKey")
    assert not errors, errors


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    parser.add_argument("site")
    parser.add_argument("--exe", type=Path, default=Path("target/release/teros-simulation"))
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        with server.ThreadingHTTPServer(("127.0.0.1", 0), server.Handler) as http:
            http.database = Path(tmp) / "test.db"
            server.initialize(http.database)
            server.ingest(http.database, args.exe, "world", args.source)
            http.manager = jobs.Manager(http.database, args.exe, None, server.ingest)
            threading.Thread(target=http.serve_forever, daemon=True).start()
            browser = pw.chromium.launch(executable_path=shutil.which("chromium"))
            try:
                check(browser.new_page(viewport=dict(width=1360, height=950)),
                      f"http://127.0.0.1:{http.server_port}", args.site, args.output)
            finally:
                browser.close()
                http.shutdown()
                http.manager.close()
    print("Passed plan inspection, desktop and mobile zoom, download and route checks")


if __name__ == "__main__":
    main()
