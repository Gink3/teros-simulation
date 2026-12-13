"""Exercise the overview inspector on the browser test's managed day 60 save."""


def check_explorer(page):
    for layer in ("temperature_c", "moisture", "runoff", "discharge"):
        page.select_option("#layer", layer)
        assert page.is_visible("#atlasKey")
    page.locator("#map canvas").click(position={"x": 155, "y": 148})
    assert "Discharge" in page.inner_text("#atlasCell")
    page.click('#atlasCell button:text-is("Zoom to cell")')
    page.click("#reset")
    for layer in ("Groups", "Control", "Trade", "Resources", "Food capacity"):
        page.select_option("#layer", layer)
        assert page.is_visible("#atlasKey"), layer
    ledger = page.locator("#siteLedger details").first
    if not ledger.evaluate("(element) => element.open"):
        ledger.locator("summary").click()
    resident = ledger.locator("button").first
    name = resident.inner_text().split(" · ")[0]
    resident.click()
    assert page.inner_text(".pop-self h3") == name
    page.click('[data-tab="overview"]')
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
