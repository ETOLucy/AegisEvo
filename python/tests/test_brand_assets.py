import shutil
import xml.etree.ElementTree as ET
from pathlib import Path

from scripts.build_brand_assets import (
    BRIGHT_GREEN,
    CARBON,
    GREEN,
    Canvas,
    build,
    render_mark,
    render_social_preview,
)
from scripts.validate_logo_assets import validate

ROOT = Path(__file__).parents[2]


def exact_color_bounds(
    canvas: Canvas, colors: set[tuple[int, int, int, int]]
) -> tuple[int, int, int, int]:
    coordinates = []
    for y in range(canvas.height):
        for x in range(canvas.width):
            offset = (y * canvas.width + x) * 4
            if tuple(canvas.pixels[offset : offset + 4]) in colors:
                coordinates.append((x, y))
    assert coordinates
    xs, ys = zip(*coordinates, strict=True)
    return min(xs), min(ys), max(xs), max(ys)


def test_committed_brand_asset_set_is_complete_and_safe() -> None:
    assert validate(ROOT / "docs") == []


def test_builder_generates_rasters_without_an_external_renderer(tmp_path: Path) -> None:
    source = ROOT / "docs"
    brand = tmp_path / "brand"
    brand.mkdir()
    for path in source.glob("*.svg"):
        shutil.copyfile(path, brand / path.name)

    build(brand)

    assert validate(brand) == []


def test_dark_social_preview_keeps_aegis_name_and_seed_visible() -> None:
    preview = render_social_preview()

    def has_non_background_pixel(left: int, top: int, right: int, bottom: int) -> bool:
        for y in range(top, bottom):
            for x in range(left, right):
                offset = (y * preview.width + x) * 4
                if tuple(preview.pixels[offset : offset + 4]) != CARBON:
                    return True
        return False

    assert has_non_background_pixel(470, 195, 970, 315)
    assert has_non_background_pixel(250, 320, 390, 455)


def test_validator_rejects_external_svg_reference(tmp_path: Path) -> None:
    brand = tmp_path / "brand"
    shutil.copytree(ROOT / "docs", brand)
    (brand / "aegisevo-mark.svg").write_text(
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1">'
        '<title>bad</title><image href="https://example.invalid/a.png"/></svg>',
        encoding="utf-8",
    )

    errors = validate(brand)

    assert any("forbidden SVG element" in error for error in errors)
    assert any("external or embedded reference" in error for error in errors)


def test_seed_is_closed_round_and_visibly_separate_from_wings() -> None:
    root = ET.parse(ROOT / "docs" / "aegisevo-mark.svg").getroot()
    paths = [element for element in root if element.tag.endswith("path")]
    assert paths
    assert all(path.attrib["d"].rstrip().endswith("Z") for path in paths)

    for small in (False, True):
        mark = render_mark(240, small=small)
        seed_left, seed_top, seed_right, seed_bottom = exact_color_bounds(mark, {CARBON})
        _, _, _, wing_bottom = exact_color_bounds(mark, {GREEN, BRIGHT_GREEN})
        seed_width = seed_right - seed_left + 1
        seed_height = seed_bottom - seed_top + 1

        assert seed_top >= wing_bottom + 2
        assert abs(seed_width - seed_height) <= 1


def test_seed_stays_separate_after_small_size_downsampling() -> None:
    for size, small in ((16, True), (32, False)):
        mark = render_mark(size, small=small)
        wing_rows: list[int] = []
        seed_rows: list[int] = []
        for y in range(mark.height):
            for x in range(mark.width):
                offset = (y * mark.width + x) * 4
                red, green, blue, alpha = mark.pixels[offset : offset + 4]
                if alpha < 32:
                    continue
                seed_distance = sum(
                    (channel - target) ** 2
                    for channel, target in zip((red, green, blue), CARBON[:3], strict=True)
                )
                wing_distance = min(
                    sum(
                        (channel - target) ** 2
                        for channel, target in zip(
                            (red, green, blue), color[:3], strict=True
                        )
                    )
                    for color in (GREEN, BRIGHT_GREEN)
                )
                (seed_rows if seed_distance < wing_distance else wing_rows).append(y)

        assert seed_rows and wing_rows
        assert min(seed_rows) >= max(wing_rows) + 2
